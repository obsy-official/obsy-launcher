use super::models::{MinecraftVersion, MojangManifest};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static VERSION_CACHE: OnceLock<Mutex<Option<(Instant, Vec<MinecraftVersion>)>>> = OnceLock::new();
static BG_REFRESH_RUNNING: AtomicBool = AtomicBool::new(false);
const VERSION_CACHE_TTL: Duration = Duration::from_secs(300);

fn manifest_to_versions(manifest: MojangManifest) -> Vec<MinecraftVersion> {
    manifest
        .versions
        .into_iter()
        .map(|v| MinecraftVersion {
            id: v.id,
            r#type: v.r#type,
            is_local: false,
            release_time: Some(v.release_time),
        })
        .collect()
}

pub async fn get_mojang_versions() -> Result<Vec<MinecraftVersion>, String> {
    if let Ok(guard) = VERSION_CACHE.get_or_init(|| Mutex::new(None)).lock() {
        if let Some((fetched_at, cached)) = guard.as_ref() {
            if fetched_at.elapsed() < VERSION_CACHE_TTL {
                return Ok(cached.clone());
            }
        }
    }

    let cache_path = get_minecraft_dir().join("version_manifest.json");

    if let Ok(data) = tokio::fs::read(&cache_path).await {
        if let Ok(m) = serde_json::from_slice::<MojangManifest>(&data) {
            let versions = manifest_to_versions(m);
            if let Ok(mut guard) = VERSION_CACHE.get_or_init(|| Mutex::new(None)).lock() {
                *guard = Some((Instant::now(), versions.clone()));
            }

            if BG_REFRESH_RUNNING
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                let bg_cache_path = cache_path.clone();
                tokio::spawn(async move {
                    let client = crate::open_launcher::utils::get_http_client();
                    if let Ok(response) = client
                        .get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
                        .timeout(Duration::from_secs(5))
                        .send()
                        .await
                    {
                        if let Ok(manifest_bytes) = response.bytes().await {
                            if let Ok(fresh) =
                                serde_json::from_slice::<MojangManifest>(&manifest_bytes)
                            {
                                let _ = tokio::fs::write(&bg_cache_path, &manifest_bytes).await;
                                let fresh_versions = manifest_to_versions(fresh);
                                if let Ok(mut guard) =
                                    VERSION_CACHE.get_or_init(|| Mutex::new(None)).lock()
                                {
                                    *guard = Some((Instant::now(), fresh_versions));
                                }
                            }
                        }
                    }
                    BG_REFRESH_RUNNING.store(false, Ordering::Release);
                });
            }

            return Ok(versions);
        }
    }

    let client = crate::open_launcher::utils::get_http_client();
    let response = client
        .get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .timeout(Duration::from_secs(4))
        .send()
        .await
        .map_err(|e| e.to_string())?;

    let manifest_bytes = response.bytes().await.map_err(|e| e.to_string())?;
    let manifest: MojangManifest =
        serde_json::from_slice(&manifest_bytes).map_err(|e| e.to_string())?;

    let _ = tokio::fs::write(&cache_path, &manifest_bytes).await;

    let versions = manifest_to_versions(manifest);
    if let Ok(mut guard) = VERSION_CACHE.get_or_init(|| Mutex::new(None)).lock() {
        *guard = Some((Instant::now(), versions.clone()));
    }

    Ok(versions)
}

pub fn get_minecraft_dir() -> PathBuf {
    #[cfg(debug_assertions)]
    {
        if let Ok(cwd) = std::env::current_dir() {
            return cwd.join(".obsy");
        }
    }

    #[cfg(target_os = "linux")]
    {
        return dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("obsy");
    }

    #[cfg(not(target_os = "linux"))]
    {
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(exe_dir) = exe_path.parent() {
                #[cfg(target_os = "macos")]
                {
                    let path_str = exe_dir.to_string_lossy();
                    if path_str.contains(".app/Contents/MacOS") {
                        return dirs::data_dir()
                            .unwrap_or_else(|| PathBuf::from("."))
                            .join("obsy");
                    }
                }
                #[cfg(target_os = "windows")]
                {
                    let path_lower = exe_dir.to_string_lossy().to_lowercase();
                    if path_lower.contains("program files") {
                        return dirs::data_dir()
                            .unwrap_or_else(|| PathBuf::from("."))
                            .join("obsy");
                    }
                }
                return exe_dir.join(".obsy");
            }
        }

        if let Ok(cwd) = std::env::current_dir() {
            return cwd.join(".obsy");
        }

        PathBuf::from(".obsy")
    }
}

pub fn get_local_versions() -> Result<Vec<MinecraftVersion>, String> {
    let mut versions = Vec::new();
    let mut seen_ids = HashSet::new();
    let mc_dir = get_minecraft_dir();

    // Scan versions directory
    let versions_dir = mc_dir.join("versions");
    if let Ok(entries) = std::fs::read_dir(versions_dir) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                let id = entry.file_name().to_string_lossy().to_string();
                let json_path = entry.path().join(format!("{}.json", id));
                if json_path.exists() {
                    seen_ids.insert(id.clone());
                    versions.push(MinecraftVersion {
                        id,
                        r#type: "local".to_string(),
                        is_local: true,
                        release_time: None,
                    });
                }
            }
        }
    }

    // Scan instances directory
    let instances_dir = mc_dir.join("instances");
    if let Ok(entries) = std::fs::read_dir(instances_dir) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                let id = entry.file_name().to_string_lossy().to_string();
                if seen_ids.insert(id.clone()) {
                    versions.push(MinecraftVersion {
                        id,
                        r#type: "instance".to_string(),
                        is_local: true,
                        release_time: None,
                    });
                }
            }
        }
    }

    Ok(versions)
}
