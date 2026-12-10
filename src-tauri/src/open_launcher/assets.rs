use super::events;
use super::utils::{get_http_client, try_download_file, LauncherError};
use super::Launcher;
use std::collections::HashSet;
use std::error::Error;
use std::path::Path;
use tokio::fs;
use tokio::sync::broadcast;

pub(crate) async fn install_assets_inner(
    game_dir: &Path,
    profile: &serde_json::Value,
    progress_sender: broadcast::Sender<events::Progress>,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    if profile.is_null() {
        return Err(Box::from(LauncherError(
            "Please install a version before installing assets".to_string(),
        )));
    }

    let asset_index_name = profile["assets"].as_str().unwrap_or("legacy").to_string();
    let assets_dir = game_dir.join("assets");
    let indexes_dir = assets_dir.join("indexes");
    let objects_dir = assets_dir.join("objects");

    let marker_path = indexes_dir.join(&format!("{}.installed", asset_index_name));
    let index_path = indexes_dir.join(&format!("{}.json", asset_index_name));

    if marker_path.exists() && index_path.exists() {
        return Ok(());
    }

    let _ = progress_sender.send(events::Progress {
        task: "checking_assets".to_string(),
        file: String::new(),
        total: 0,
        current: 0,
    });

    fs::create_dir_all(&indexes_dir).await?;
    fs::create_dir_all(&objects_dir).await?;

    let client = get_http_client();

    if !index_path.exists() {
        if let Some(index_url) = profile["assetIndex"]["url"].as_str() {
            let index_data = client.get(index_url).send().await?.text().await?;
            fs::write(&index_path, index_data).await?;
        }
    }

    let index: serde_json::Value = serde_json::from_str(&fs::read_to_string(&index_path).await?)?;

    let mut total: u64 = 0;
    let mut objects_to_download = vec![];
    let mut needed_prefixes = HashSet::new();

    if let Some(objects) = index["objects"].as_object() {
        for (name, object) in objects {
            let object = object.as_object().unwrap();
            let hash = object["hash"].as_str().unwrap().to_string();
            let prefix = &hash[..2];
            let object_path = objects_dir.join(prefix).join(&hash);

            if !object_path.exists() {
                total += object["size"].as_u64().unwrap_or(0);
                needed_prefixes.insert(prefix.to_string());
                let mut obj_map = object.clone();
                obj_map.insert(
                    "name".to_string(),
                    serde_json::Value::String(name.to_string()),
                );
                objects_to_download.push(obj_map);
            }
        }
    }

    if !objects_to_download.is_empty() {
        let _ = progress_sender.send(events::Progress {
            task: "downloading_assets".to_string(),
            file: String::new(),
            total,
            current: 0,
        });

        let objects_dir_clone = objects_dir.clone();
        let _ = tokio::task::spawn_blocking(move || {
            for prefix in needed_prefixes {
                let _ = std::fs::create_dir_all(objects_dir_clone.join(prefix));
            }
        })
        .await;
    }

    let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(50));
    let mut tasks = Vec::with_capacity(objects_to_download.len());
    let current_progress = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));

    let is_legacy = asset_index_name == "legacy" || asset_index_name == "pre-1.6";

    for object in objects_to_download {
        let name = object["name"].as_str().unwrap().to_string();
        let hash = object["hash"].as_str().unwrap().to_string();
        let size = object["size"].as_u64().unwrap_or(0);
        let object_path = objects_dir.join(&hash[..2]).join(&hash);

        let semaphore = semaphore.clone();
        let current_progress = current_progress.clone();
        let progress_sender = progress_sender.clone();

        let resources_path = if is_legacy {
            Some(game_dir.join("resources").join(&name))
        } else {
            None
        };

        tasks.push(tokio::spawn(async move {
            let _permit = semaphore.acquire().await.unwrap();

            let object_url = format!(
                "https://resources.download.minecraft.net/{}/{}",
                &hash[..2],
                &hash
            );

            try_download_file(get_http_client(), &object_url, &object_path, &hash, 3).await?;

            let current =
                current_progress.fetch_add(size, std::sync::atomic::Ordering::Relaxed) + size;
            let _ = progress_sender.send(events::Progress {
                task: "downloading_assets".to_string(),
                file: name,
                total,
                current,
            });

            if let Some(resources_path) = resources_path {
                if let Some(parent) = resources_path.parent() {
                    fs::create_dir_all(parent).await?;
                }
                fs::copy(&object_path, &resources_path).await?;
            }

            Ok::<(), Box<dyn Error + Send + Sync>>(())
        }));
    }

    for task in tasks {
        task.await.unwrap()?;
    }

    let _ = fs::write(&marker_path, b"1").await;

    Ok(())
}

impl Launcher {
    /// Install assets for the current version
    pub async fn install_assets(&mut self) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.fix_log4j_vulnerability().await?;
        install_assets_inner(
            &self.game_dir,
            &self.version.profile,
            self.progress_sender.clone(),
        )
        .await
    }

    pub(crate) async fn fix_log4j_vulnerability(
        &mut self,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        // Apply the official Mojang Log4j patch dynamically since older
        // game versions are still vulnerable.
        if self.version.profile["logging"].is_object()
            && self.version.profile["logging"]["client"].is_object()
        {
            let (_major, minor, patch) = super::utils::parse_mc_version(&self.version.id);
            if (minor == 18 && patch > 0) || minor > 18 {
                return Ok(());
            }

            let log4j_path = self.game_dir.join("assets").join("log_configs").join(
                self.version.profile["logging"]["client"]["file"]["id"]
                    .as_str()
                    .unwrap(),
            );

            if !log4j_path.exists() {
                let log4j_url = self.version.profile["logging"]["client"]["file"]["url"]
                    .as_str()
                    .unwrap()
                    .to_string();
                let client = get_http_client();
                let log4j = client.get(&log4j_url).send().await?.bytes().await?;
                if let Some(parent) = log4j_path.parent() {
                    fs::create_dir_all(parent).await?;
                }
                fs::write(&log4j_path, log4j).await?;
            }

            let log4j_arg = self.version.profile["logging"]["client"]["argument"]
                .as_str()
                .unwrap()
                .replace("${path}", log4j_path.to_str().unwrap());
            self.args.push(log4j_arg);

            if (minor == 18 && patch == 0) || minor == 17 {
                self.args
                    .push("-Dlog4j2.formatMsgNoLookups=true".to_string());
            }
        }

        Ok(())
    }
}
