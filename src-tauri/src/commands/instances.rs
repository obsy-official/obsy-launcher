use crate::{minecraft, validate_safe_id, AppState};
use serde::Serialize;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use tauri::State;

#[tauri::command]
pub fn open_version_folder(version_id: String, app: tauri::AppHandle) -> Result<(), String> {
    validate_safe_id(&version_id)?;

    let mut mc_dir = crate::minecraft::versions::get_minecraft_dir();

    mc_dir.push("instances");
    mc_dir.push(&version_id);

    if !mc_dir.exists() {
        std::fs::create_dir_all(&mc_dir).map_err(|e| e.to_string())?;
    }

    crate::open_path_or_url(&app, &mc_dir.to_string_lossy(), false)?;

    Ok(())
}

#[tauri::command]
pub fn delete_instance(
    version_id: String,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    validate_safe_id(&version_id)?;
    ensure_game_is_closed(&state)?;
    let root = minecraft::versions::get_minecraft_dir();

    if version_id == "." || version_id.contains(':') {
        return Err("Invalid instance ID".into());
    }
    let instance = root.join("instances").join(&version_id);
    if minecraft::instances::has_legacy_metadata(&root, &version_id) {
        remove_instance_dir(&root.join("versions").join(&version_id))?;
    }
    remove_instance_dir(&instance)?;

    let mut current_state = state.launcher_state.lock().map_err(|e| e.to_string())?;
    if current_state.selected_version_id.as_ref() == Some(&version_id) {
        current_state.selected_version_id = None;
        current_state.save(&app)?;
    }

    Ok(())
}

fn remove_instance_dir(path: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

pub fn collect_instances(
    playtime: &minecraft::playtime::PlaytimeStore,
) -> Result<Vec<minecraft::instances::Instance>, String> {
    let root = minecraft::versions::get_minecraft_dir();
    let list = minecraft::versions::get_local_versions()?
        .into_iter()
        .filter(|version| {
            validate_safe_id(&version.id).is_ok()
                && minecraft::instances::is_library_entry(&root, &version.id)
        })
        .map(|version| {
            let last_played = playtime.last_played.get(&version.id).copied();
            let mut instance = minecraft::instances::read_instance(&root, &version.id)
                .unwrap_or_else(|_| minecraft::instances::Instance {
                    name: version.id.clone(),
                    minecraft_version: version.id.clone(),
                    id: version.id.clone(),
                    loader: None,
                    loader_version: None,
                    last_played: None,
                    playtime_seconds: 0,
                });
            instance.last_played = last_played;
            instance.playtime_seconds = playtime.versions.get(&version.id).copied().unwrap_or(0);
            instance
        })
        .collect();
    Ok(list)
}

#[tauri::command]
pub async fn list_instances(
    state: State<'_, AppState>,
) -> Result<Vec<minecraft::instances::Instance>, String> {
    let playtime = state
        .playtime_store
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    tokio::task::spawn_blocking(move || collect_instances(&playtime))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn create_instance(
    id: String,
    name: Option<String>,
    base_version: String,
    loader: Option<String>,
    loader_version: Option<String>,
    files: Option<Vec<(String, Vec<u8>)>>,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<String, String> {
    validate_safe_id(&id)?;
    if !id
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        || id == "."
        || id.ends_with('.')
    {
        return Err("Invalid instance ID".into());
    }
    validate_safe_id(&base_version)?;
    if base_version == "."
        || !base_version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    {
        return Err("Invalid Minecraft version".into());
    }
    let loader = loader.as_deref().unwrap_or("fabric");
    if !matches!(
        loader,
        "vanilla" | "fabric" | "forge" | "neoforge" | "quilt"
    ) {
        return Err("Unknown mod loader".into());
    }

    if let Some(files) = &files {
        for (filename, _) in files {
            validate_mod_filename(filename)?;
        }
    }

    let loader_version = minecraft::instances::resolve_loader_version(
        (loader != "vanilla").then_some(loader),
        loader_version.as_deref(),
        &base_version,
    )
    .await?;

    let root = minecraft::versions::get_minecraft_dir();
    let instances_dir = root.join("instances");
    std::fs::create_dir_all(&instances_dir).map_err(|error| error.to_string())?;
    let mut final_id = id.clone();
    let mut counter = 2;
    let instance_dir = loop {
        let path = instances_dir.join(&final_id);
        if !root.join("versions").join(&final_id).exists() {
            match std::fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        final_id = format!("{id}-{counter}");
        counter += 1;
    };

    let metadata = serde_json::json!({
        "id": final_id,
        "type": "custom",
        "name": name.as_deref().filter(|name| !name.trim().is_empty()).unwrap_or(&id),
        "inheritsFrom": base_version,
        "loader": loader,
        "loaderVersion": loader_version,
    });
    let create = || -> Result<(), String> {
        let mods_dir = instance_dir.join("mods");
        std::fs::create_dir(&mods_dir).map_err(|error| error.to_string())?;
        if let Some(files) = files {
            for (filename, bytes) in files {
                std::fs::write(mods_dir.join(filename), bytes)
                    .map_err(|error| error.to_string())?;
            }
        }
        std::fs::write(instance_dir.join("instance.json"), metadata.to_string())
            .map_err(|error| error.to_string())
    };
    if let Err(error) = create() {
        let _ = std::fs::remove_dir_all(&instance_dir);
        return Err(error);
    }

    let mut current_state = state.launcher_state.lock().map_err(|e| e.to_string())?;
    let mut next_state = current_state.clone();
    next_state.selected_version_id = Some(final_id.clone());
    if let Err(error) = next_state.save(&app) {
        let _ = std::fs::remove_dir_all(&instance_dir);
        return Err(error);
    }
    *current_state = next_state;
    Ok(final_id)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceMod {
    filename: String,
    enabled: bool,
    icon_png: Option<String>,
}

fn ensure_game_is_closed(state: &AppState) -> Result<(), String> {
    if state
        .is_game_running
        .load(std::sync::atomic::Ordering::SeqCst)
    {
        return Err("Close the game before changing instances".into());
    }
    Ok(())
}

fn validate_mod_filename(filename: &str) -> Result<(), String> {
    validate_safe_id(filename)?;
    if !filename.to_ascii_lowercase().ends_with(".jar")
        || filename.contains([':', '<', '>', '"', '|', '?', '*'])
    {
        return Err("Invalid mod filename".into());
    }
    Ok(())
}

fn instance_mods_dir(instance_id: &str) -> Result<PathBuf, String> {
    validate_safe_id(instance_id)?;
    if instance_id == "." || instance_id.contains(':') {
        return Err("Invalid instance ID".into());
    }
    let root = minecraft::versions::get_minecraft_dir();
    let instance = root.join("instances").join(instance_id);
    if !minecraft::instances::is_library_entry(&root, instance_id) {
        return Err("Instance was not found".into());
    }
    for path in [
        root.join("instances"),
        instance.clone(),
        instance.join("mods"),
    ] {
        match std::fs::symlink_metadata(path) {
            Ok(metadata) if !metadata.is_dir() => {
                return Err("Invalid instance directory".into());
            }
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(instance.join("mods"))
}

fn list_mods(directory: &Path) -> Result<Vec<InstanceMod>, String> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let mut raw_mods: Vec<(String, bool, PathBuf)> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        if !entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_file()
        {
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let (filename, enabled) = match name.strip_suffix(".disabled") {
            Some(filename) => (filename, false),
            None => (name.as_str(), true),
        };
        if validate_mod_filename(filename).is_ok() {
            raw_mods.push((filename.into(), enabled, entry.path()));
        }
    }

    let mut mods: Vec<InstanceMod> = if raw_mods.len() > 4 {
        let workers = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .min(raw_mods.len());
        let next_idx = std::sync::atomic::AtomicUsize::new(0);
        let raw_ref = &raw_mods;
        let idx_ref = &next_idx;
        let mut results: Vec<Option<InstanceMod>> = (0..raw_mods.len()).map(|_| None).collect();
        let results_mutex = std::sync::Mutex::new(&mut results);

        std::thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| loop {
                    let idx = idx_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if idx >= raw_ref.len() {
                        break;
                    }
                    let (filename, enabled, path) = &raw_ref[idx];
                    let item = InstanceMod {
                        filename: filename.clone(),
                        enabled: *enabled,
                        icon_png: minecraft::mod_icons::read_mod_icon(path),
                    };
                    if let Ok(mut guard) = results_mutex.lock() {
                        guard[idx] = Some(item);
                    }
                });
            }
        });

        results.into_iter().flatten().collect()
    } else {
        raw_mods
            .into_iter()
            .map(|(filename, enabled, path)| InstanceMod {
                filename,
                enabled,
                icon_png: minecraft::mod_icons::read_mod_icon(&path),
            })
            .collect()
    };

    mods.sort_by(|a, b| a.filename.cmp(&b.filename).then(b.enabled.cmp(&a.enabled)));
    Ok(mods)
}

#[tauri::command]
pub async fn list_instance_mods(instance_id: String) -> Result<Vec<InstanceMod>, String> {
    let directory = instance_mods_dir(&instance_id)?;
    tokio::task::spawn_blocking(move || list_mods(&directory))
        .await
        .map_err(|error| error.to_string())?
}

fn set_mod_enabled(directory: &Path, filename: &str, enabled: bool) -> Result<(), String> {
    validate_mod_filename(filename)?;
    let active = directory.join(filename);
    let inactive = directory.join(format!("{filename}.disabled"));
    let (source, destination) = if enabled {
        (inactive, active)
    } else {
        (active, inactive)
    };
    if !std::fs::symlink_metadata(&source)
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("Mod file was not found".into());
    }

    // Publish without overwriting an existing file in either state.
    std::fs::hard_link(&source, &destination).map_err(|error| error.to_string())?;
    if let Err(error) = std::fs::remove_file(source) {
        let _ = std::fs::remove_file(destination);
        return Err(error.to_string());
    }
    Ok(())
}

#[tauri::command]
pub fn set_instance_mod_enabled(
    instance_id: String,
    filename: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    ensure_game_is_closed(&state)?;
    set_mod_enabled(&instance_mods_dir(&instance_id)?, &filename, enabled)
}

fn delete_mod(directory: &Path, filename: &str, enabled: bool) -> Result<(), String> {
    validate_mod_filename(filename)?;
    let path = if enabled {
        directory.join(filename)
    } else {
        directory.join(format!("{filename}.disabled"))
    };
    match std::fs::symlink_metadata(&path) {
        Ok(metadata) if !metadata.is_file() => return Err("Invalid mod file".into()),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.to_string()),
    }
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
pub fn delete_instance_mod(
    instance_id: String,
    filename: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    ensure_game_is_closed(&state)?;
    delete_mod(&instance_mods_dir(&instance_id)?, &filename, enabled)
}

#[tauri::command]
pub async fn install_instance_mod(
    instance_id: String,
    filename: String,
    url: String,
    sha512: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    use sha2::{Digest, Sha512};

    validate_mod_filename(&filename)?;
    ensure_game_is_closed(&state)?;
    let directory = instance_mods_dir(&instance_id)?;
    let parsed = reqwest::Url::parse(&url).map_err(|error| error.to_string())?;
    if parsed.scheme() != "https" || parsed.host_str() != Some("cdn.modrinth.com") {
        return Err("Invalid Modrinth download URL".into());
    }
    const MAX_MOD_BYTES: u64 = 128 * 1024 * 1024;
    let mut response = crate::open_launcher::utils::get_http_client()
        .get(parsed)
        .timeout(std::time::Duration::from_secs(120))
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?;
    if response.url().host_str() != Some("cdn.modrinth.com")
        || response
            .content_length()
            .is_some_and(|length| length > MAX_MOD_BYTES)
    {
        return Err("Invalid Modrinth download response".into());
    }

    if let Some(length) = response.content_length() {
        crate::minecraft::disk::ensure_disk_space(&directory, length + 16 * 1024 * 1024)
            .map_err(|e| e.to_string())?;
    }

    let mut package = Vec::with_capacity(response.content_length().unwrap_or(0) as usize);
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        crate::open_launcher::throttle::consume(chunk.len()).await;
        if (package.len() + chunk.len()) as u64 > MAX_MOD_BYTES {
            return Err("Mod file is too large".into());
        }
        package.extend_from_slice(&chunk);
    }
    if format!("{:x}", Sha512::digest(&package)) != sha512.to_ascii_lowercase() {
        return Err("Mod file checksum did not match".into());
    }
    ensure_game_is_closed(&state)?;
    if instance_mods_dir(&instance_id)? != directory {
        return Err("Instance was changed during download".into());
    }
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let dest = directory.join(&filename);
    if directory.join(format!("{filename}.disabled")).exists() {
        return Err("This mod file is already installed and disabled".into());
    }
    if std::fs::symlink_metadata(&dest).is_ok_and(|metadata| metadata.is_file())
        && std::fs::read(&dest).is_ok_and(|bytes| Sha512::digest(bytes) == Sha512::digest(&package))
    {
        return Ok(());
    }

    let temp = directory.join(format!(".{}.tmp", uuid::Uuid::new_v4()));
    let result = std::fs::write(&temp, package).and_then(|_| std::fs::hard_link(&temp, &dest));
    let _ = std::fs::remove_file(&temp);
    result.map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_and_toggle_mod_without_overwriting_an_existing_file() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("example.jar"), b"original").unwrap();
        std::fs::write(path.join("readme.txt"), b"ignored").unwrap();
        set_mod_enabled(&path, "example.jar", false).unwrap();
        let mods = list_mods(&path).unwrap();
        assert_eq!(mods.len(), 1);
        assert!(!mods[0].enabled);
        assert!(mods[0].icon_png.is_none());
        std::fs::write(path.join("example.jar"), b"other").unwrap();
        assert!(set_mod_enabled(&path, "example.jar", true).is_err());
        assert_eq!(std::fs::read(path.join("example.jar")).unwrap(), b"other");
        assert_eq!(
            std::fs::read(path.join("example.jar.disabled")).unwrap(),
            b"original"
        );
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn delete_mod_only_removes_the_selected_file() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("example.jar"), b"enabled").unwrap();
        std::fs::write(path.join("example.jar.disabled"), b"disabled").unwrap();
        std::fs::create_dir(path.join("directory.jar")).unwrap();

        assert!(delete_mod(&path, "../example.jar", true).is_err());
        assert!(delete_mod(&path, "directory.jar", true).is_err());
        delete_mod(&path, "example.jar", false).unwrap();
        assert!(!path.join("example.jar.disabled").exists());
        assert!(path.join("example.jar").is_file());
        delete_mod(&path, "example.jar", true).unwrap();
        delete_mod(&path, "example.jar", true).unwrap();
        assert!(!path.join("example.jar").exists());

        std::fs::remove_dir_all(path).unwrap();
    }
}

#[tauri::command]
pub async fn download_instance_file(
    instance_id: String,
    subpath: String,
    url: String,
) -> Result<String, String> {
    validate_safe_id(&instance_id)?;
    if subpath.contains("..") || subpath.starts_with('/') || subpath.starts_with('\\') {
        return Err("Invalid subpath (directory traversal forbidden)".to_string());
    }

    let mc_dir = crate::minecraft::versions::get_minecraft_dir();
    let instance_dir = mc_dir.join("instances").join(&instance_id);
    let dest_path = instance_dir.join(&subpath);

    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    // 1. Check central deduplication CAS cache in obsy_objects by URL hash
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    let url_hash = format!("{:x}", hasher.finalize());

    let cache_dir = mc_dir.join("obsy_objects").join(&url_hash[0..2]);
    let cache_file = cache_dir.join(&url_hash);

    if cache_file.exists() {
        if crate::minecraft::dedup::link_or_copy(&cache_file, &dest_path).is_ok() {
            println!(
                "[DEDUP] Reused cached instance file from obsy_objects for: {}",
                subpath
            );
            return Ok(subpath);
        }
    }

    // 2. Download from network if not in cache
    let client = crate::open_launcher::utils::get_http_client();
    let resp = client
        .get(&url)
        .header(
            "User-Agent",
            concat!("ObsyLauncher/", env!("CARGO_PKG_VERSION")),
        )
        .send()
        .await
        .map_err(|e| format!("Failed to download file: {}", e))?;

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Failed to read bytes: {}", e))?;

    // 3. Save to central CAS cache and hardlink to destination
    let _ = std::fs::create_dir_all(&cache_dir);
    let _ = std::fs::write(&cache_file, &bytes);
    let _ = crate::minecraft::dedup::link_or_copy(&cache_file, &dest_path);

    Ok(subpath)
}

#[tauri::command]
pub async fn read_instance_zip_entry(
    instance_id: String,
    zip_subpath: String,
    entry_path: String,
) -> Result<String, String> {
    validate_safe_id(&instance_id)?;
    if zip_subpath.contains("..") {
        return Err("Invalid zip_subpath".to_string());
    }
    tokio::task::spawn_blocking(move || {
        let mc_dir = crate::minecraft::versions::get_minecraft_dir();
        let zip_full_path = mc_dir
            .join("instances")
            .join(&instance_id)
            .join(&zip_subpath);

        let file = std::fs::File::open(&zip_full_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        let mut entry = archive.by_name(&entry_path).map_err(|e| e.to_string())?;

        use std::io::Read;
        let mut content = String::new();
        entry
            .read_to_string(&mut content)
            .map_err(|e| e.to_string())?;
        Ok(content)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn extract_instance_zip_folder(
    instance_id: String,
    zip_subpath: String,
    folder_prefix: String,
    dest_subpath: String,
) -> Result<(), String> {
    validate_safe_id(&instance_id)?;
    if zip_subpath.contains("..") || dest_subpath.contains("..") {
        return Err("Invalid subpath".to_string());
    }
    tokio::task::spawn_blocking(move || {
        let mc_dir = crate::minecraft::versions::get_minecraft_dir();
        let instance_dir = mc_dir.join("instances").join(&instance_id);
        let zip_full_path = instance_dir.join(&zip_subpath);

        let file = std::fs::File::open(&zip_full_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;

        let prefix = if folder_prefix.ends_with('/') || folder_prefix.is_empty() {
            folder_prefix
        } else {
            format!("{}/", folder_prefix)
        };

        let target_base = if dest_subpath.is_empty() {
            instance_dir.clone()
        } else {
            crate::addons::sanitize_path(&instance_dir, std::path::Path::new(&dest_subpath))?
        };

        for i in 0..archive.len() {
            if let Ok(mut entry) = archive.by_index(i) {
                let name = entry.name().to_string();
                if name.starts_with(&prefix) && !name.ends_with('/') {
                    let rel = name.strip_prefix(&prefix).unwrap_or(&name);
                    if let Ok(target) = crate::addons::safe_zip_extract_path(&target_base, rel) {
                        if let Some(parent) = target.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        if let Ok(mut out) = std::fs::File::create(&target) {
                            use std::io::copy;
                            let _ = copy(&mut entry, &mut out);
                        }
                    }
                }
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn delete_instance_file(instance_id: String, subpath: String) -> Result<(), String> {
    validate_safe_id(&instance_id)?;
    if subpath.contains("..") {
        return Err("Invalid subpath".to_string());
    }
    tokio::task::spawn_blocking(move || {
        let mc_dir = crate::minecraft::versions::get_minecraft_dir();
        let file_path = mc_dir.join("instances").join(&instance_id).join(&subpath);
        if file_path.is_file() {
            let _ = std::fs::remove_file(file_path);
        } else if file_path.is_dir() {
            let _ = std::fs::remove_dir_all(file_path);
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}
