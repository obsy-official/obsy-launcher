use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use std::path::Path;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstanceMetadata {
    #[serde(rename = "type")]
    kind: Option<String>,
    name: Option<String>,
    inherits_from: Option<String>,
    loader: Option<String>,
    loader_version: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub minecraft_version: String,
    pub loader: Option<String>,
    pub loader_version: Option<String>,
    pub last_played: Option<u64>,
    pub playtime_seconds: u64,
}

pub fn is_library_entry(root: &Path, id: &str) -> bool {
    if root.join("instances").join(id).is_dir() {
        return true;
    }

    has_legacy_metadata(root, id)
}

pub fn has_legacy_metadata(root: &Path, id: &str) -> bool {
    // Shared Mojang/loader downloads under versions/ are not standalone instances.
    let path = root.join("versions").join(id).join(format!("{id}.json"));
    std::fs::read_to_string(path)
        .ok()
        .and_then(|json| serde_json::from_str::<InstanceMetadata>(&json).ok())
        .is_some_and(|metadata| {
            metadata.kind.as_deref() == Some("custom") || metadata.loader.is_some()
        })
}

pub fn read_instance(root: &Path, id: &str) -> Result<Instance, String> {
    let paths = [
        root.join("instances").join(id).join("instance.json"),
        root.join("versions").join(id).join(format!("{id}.json")),
    ];
    let mut metadata_error = None;
    for path in paths {
        match std::fs::read_to_string(path) {
            Ok(json) => match serde_json::from_str::<InstanceMetadata>(&json) {
                Ok(metadata) => return Ok(resolve_instance(id, Some(metadata))),
                Err(error) => metadata_error = Some(error.to_string()),
            },
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => metadata_error = Some(error.to_string()),
        }
    }

    if let Some(error) = metadata_error {
        return Err(format!("Could not read instance {id}: {error}"));
    }

    Ok(resolve_instance(id, None))
}

fn resolve_instance(id: &str, metadata: Option<InstanceMetadata>) -> Instance {
    let mut instance = Instance {
        id: id.into(),
        name: id.into(),
        minecraft_version: id.into(),
        loader: None,
        loader_version: None,
        last_played: None,
        playtime_seconds: 0,
    };
    if let Some(metadata) = metadata {
        instance.name = metadata.name.unwrap_or_else(|| id.into());
        instance.minecraft_version = metadata.inherits_from.unwrap_or_else(|| id.into());
        instance.loader = metadata.loader.filter(|loader| loader != "vanilla");
        instance.loader_version = metadata.loader_version;
        // Old Obsy instances persisted an explicit type and omitted the loader for Vanilla.
        if instance.loader.is_some() || metadata.kind.is_some() || instance.minecraft_version != id
        {
            return instance;
        }
    }

    // Only recover naming conventions from legacy directories without explicit metadata.
    let legacy_parts: Vec<_> = id.split('-').collect();
    if legacy_parts.len() > 1 {
        if let Some(version) = legacy_parts.iter().skip(1).rev().find(|part| {
            part.starts_with("1.") || part.starts_with("26.") || part.starts_with("25.")
        }) {
            instance.minecraft_version = (*version).into();
            instance.loader = Some("fabric".into());
            instance.loader_version = Some("0.19.3".into());
        }
    }
    instance
}

pub async fn resolve_loader_version(
    loader: Option<&str>,
    requested_version: Option<&str>,
    game_version: &str,
) -> Result<Option<String>, String> {
    let Some(loader) = loader else {
        return Ok(None);
    };
    if let Some(version) = requested_version {
        if !version.is_empty() && version != "latest" {
            return Ok(Some(version.to_owned()));
        }
    }

    crate::validate_safe_id(game_version)?;
    let url = match loader {
        "fabric" => format!("https://meta.fabricmc.net/v2/versions/loader/{game_version}"),
        "quilt" => format!("https://meta.quiltmc.org/v3/versions/loader/{game_version}"),
        "forge" => {
            "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json".into()
        }
        "neoforge" => {
            "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge".into()
        }
        _ => return Err(format!("Unsupported mod loader: {loader}")),
    };
    let data: serde_json::Value = crate::open_launcher::utils::get_http_client()
        .get(url)
        .timeout(std::time::Duration::from_secs(12))
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let version = match loader {
        "fabric" | "quilt" => data.as_array().and_then(|versions| {
            versions
                .iter()
                .find(|version| version["loader"]["stable"].as_bool() == Some(true))
                .or_else(|| versions.first())
                .and_then(|version| version["loader"]["version"].as_str())
        }),
        "forge" => data["promos"][format!("{game_version}-recommended")]
            .as_str()
            .or_else(|| data["promos"][format!("{game_version}-latest")].as_str()),
        "neoforge" => data["versions"].as_array().and_then(|versions| {
            let prefix = neoforge_prefix(game_version)?;
            versions
                .iter()
                .rev()
                .filter_map(|version| version.as_str())
                .find(|version| version.starts_with(&prefix) && !version.contains('-'))
        }),
        _ => None,
    };
    version
        .map(|version| Some(version.to_string()))
        .ok_or_else(|| format!("{loader} is not available for Minecraft {game_version}"))
}

fn neoforge_prefix(game_version: &str) -> Option<String> {
    let parts: Vec<_> = game_version.split('.').collect();
    if parts.len() < 2 || parts.len() > 3 || parts.iter().any(|part| part.parse::<u32>().is_err()) {
        return None;
    }
    let patch = parts.get(2).unwrap_or(&"0");
    if parts[0] == "1" {
        Some(format!("{}.{patch}.", parts[1]))
    } else {
        Some(format!("{}.{}.{patch}.", parts[0], parts[1]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_excludes_downloads_but_keeps_legacy_instances() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let installed = root.join("versions/1.21.4");
        let legacy = root.join("versions/my-world");
        std::fs::create_dir_all(&installed).unwrap();
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(installed.join("1.21.4.json"), r#"{"type":"release"}"#).unwrap();
        std::fs::write(
            legacy.join("my-world.json"),
            r#"{"type":"custom","inheritsFrom":"1.21.4"}"#,
        )
        .unwrap();
        assert!(!is_library_entry(&root, "1.21.4"));
        assert!(is_library_entry(&root, "my-world"));

        let existing = root.join("instances/1.21.4");
        std::fs::create_dir_all(existing.join("saves")).unwrap();
        assert!(is_library_entry(&root, "1.21.4"));
        assert_eq!(
            read_instance(&root, "1.21.4").unwrap().minecraft_version,
            "1.21.4"
        );
        assert!(existing.join("saves").is_dir());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_vanilla_keeps_its_loader_and_exact_minecraft_version() {
        let metadata =
            serde_json::from_str(r#"{"type":"custom","inheritsFrom":"1.21.4-pre1"}"#).unwrap();
        let instance = resolve_instance("my-world-2", Some(metadata));
        assert_eq!(instance.minecraft_version, "1.21.4-pre1");
        assert_eq!(instance.loader, None);
    }

    #[test]
    fn metadata_free_pre_release_is_distinct_from_legacy_fabric_directory() {
        let vanilla = resolve_instance("1.21.4-pre1", None);
        let fabric = resolve_instance("optimized-1.21.4", None);
        assert_eq!(vanilla.minecraft_version, "1.21.4-pre1");
        assert_eq!(vanilla.loader, None);
        assert_eq!(fabric.minecraft_version, "1.21.4");
        assert_eq!(fabric.loader.as_deref(), Some("fabric"));
    }
}
