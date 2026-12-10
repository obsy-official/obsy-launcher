use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;
use zip::ZipArchive;

static ICON_CACHE: OnceLock<Mutex<HashMap<(String, u64, u64), Option<String>>>> = OnceLock::new();

const METADATA_LIMIT: u64 = 128 * 1024;
const ICON_LIMIT: u64 = 256 * 1024;
const PREFERRED_ICON_SIZE: u32 = 64;

#[derive(Deserialize)]
struct ForgeMetadata {
    mods: Vec<ForgeMod>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ForgeMod {
    logo_file: Option<String>,
}

pub fn read_mod_icon(path: &Path) -> Option<String> {
    let cache_key = path.file_name().and_then(|n| n.to_str()).and_then(|name| {
        let base_name = name.strip_suffix(".disabled").unwrap_or(name).to_string();
        let meta = std::fs::metadata(path).ok()?;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Some((base_name, meta.len(), mtime))
    });

    if let Some(ref key) = cache_key {
        if let Ok(guard) = ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock() {
            if let Some(cached) = guard.get(key) {
                return cached.clone();
            }
        }
    }

    let icon = File::open(path)
        .ok()
        .and_then(|f| ZipArchive::new(f).ok())
        .and_then(|mut archive| find_icon(&mut archive))
        .map(|bytes| STANDARD.encode(bytes));

    if let Some(key) = cache_key {
        if let Ok(mut guard) = ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock() {
            guard.insert(key, icon.clone());
        }
    }

    icon
}

fn find_icon(archive: &mut ZipArchive<impl Read + Seek>) -> Option<Vec<u8>> {
    for (name, pointer) in [
        ("fabric.mod.json", "/icon"),
        ("quilt.mod.json", "/quilt_loader/metadata/icon"),
    ] {
        if let Some(metadata) = read_entry(archive, name, METADATA_LIMIT)
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        {
            if let Some(icon) = metadata.pointer(pointer) {
                for path in icon_paths(icon) {
                    if let Some(bytes) = read_png(archive, path) {
                        return Some(bytes);
                    }
                }
            }
        }
    }

    for name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        let metadata = read_entry(archive, name, METADATA_LIMIT)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .and_then(|text| toml::from_str::<ForgeMetadata>(&text).ok());
        if let Some(metadata) = metadata {
            for path in metadata
                .mods
                .iter()
                .filter_map(|entry| entry.logo_file.as_deref())
            {
                if let Some(bytes) = read_png(archive, path) {
                    return Some(bytes);
                }
            }
        }
    }

    None
}

fn icon_paths(icon: &Value) -> Vec<&str> {
    if let Some(path) = icon.as_str() {
        return vec![path];
    }
    let Some(sizes) = icon.as_object() else {
        return Vec::new();
    };
    let mut paths: Vec<_> = sizes
        .iter()
        .filter_map(|(size, path)| Some((size.parse::<u32>().ok()?, path.as_str()?)))
        .collect();
    paths.sort_by_key(|(size, _)| {
        (
            *size < PREFERRED_ICON_SIZE,
            size.abs_diff(PREFERRED_ICON_SIZE),
        )
    });
    paths.into_iter().map(|(_, path)| path).collect()
}

fn read_entry(
    archive: &mut ZipArchive<impl Read + Seek>,
    name: &str,
    limit: u64,
) -> Option<Vec<u8>> {
    let entry = archive.by_name(name).ok()?;
    if !entry.is_file() || entry.size() > limit {
        return None;
    }

    let mut bytes = Vec::new();
    entry.take(limit + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

fn read_png(archive: &mut ZipArchive<impl Read + Seek>, path: &str) -> Option<Vec<u8>> {
    let bytes = read_entry(archive, path.trim_start_matches('/'), ICON_LIMIT)?;
    if bytes.get(..16)? != b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR" {
        return None;
    }
    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    ((1..=1024).contains(&width) && (1..=1024).contains(&height)).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;

    #[test]
    fn reads_icons_from_supported_metadata() {
        const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jZ1EAAAAASUVORK5CYII=";
        let cases = [
            (
                "fabric.mod.json",
                r#"{"icon":{"32":"small.png","64":"icon.png"}}"#,
            ),
            (
                "quilt.mod.json",
                r#"{"quilt_loader":{"metadata":{"icon":"icon.png"}}}"#,
            ),
            ("META-INF/mods.toml", "[[mods]]\nlogoFile = 'icon.png'"),
            (
                "META-INF/neoforge.mods.toml",
                "[[mods]]\nlogoFile = 'icon.png'",
            ),
        ];
        for (name, metadata) in cases {
            let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
            writer
                .start_file(name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(metadata.as_bytes()).unwrap();
            writer
                .start_file("icon.png", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(&STANDARD.decode(PNG).unwrap()).unwrap();
            let mut archive = ZipArchive::new(writer.finish().unwrap()).unwrap();
            assert_eq!(
                find_icon(&mut archive)
                    .map(|bytes| STANDARD.encode(bytes))
                    .as_deref(),
                Some(PNG),
                "{name}"
            );
        }
    }

    #[test]
    fn read_mod_icon_reuses_cache_across_toggle() {
        const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jZ1EAAAAASUVORK5CYII=";
        let dir = std::env::temp_dir().join(format!("obsy_icon_cache_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let jar_path = dir.join("example-mod.jar");
        let disabled_path = dir.join("example-mod.jar.disabled");

        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("fabric.mod.json", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(br#"{"icon":"icon.png"}"#).unwrap();
        writer
            .start_file("icon.png", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&STANDARD.decode(PNG).unwrap()).unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        std::fs::write(&jar_path, &bytes).unwrap();

        assert_eq!(read_mod_icon(&jar_path).as_deref(), Some(PNG));

        std::fs::rename(&jar_path, &disabled_path).unwrap();
        assert_eq!(read_mod_icon(&disabled_path).as_deref(), Some(PNG));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
