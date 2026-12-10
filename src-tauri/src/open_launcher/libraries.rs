use super::utils::get_os;
use super::utils::{extract_all, try_download_file};
use super::version::InternalVersion;
use super::Launcher;
use super::{events, forge};
use serde_json::Value;
use std::collections::HashSet;
use std::error::Error;
use std::path::Path;
use tokio::fs;
use tokio::sync::broadcast;

pub(crate) fn get_lib_path(name: &str) -> String {
    let parts: Vec<&str> = name.split(':').collect();
    let group = parts[0].replace(".", std::path::MAIN_SEPARATOR_STR);
    let artifact = parts[1].to_string();
    let version = match parts[2].find('@') {
        Some(index) => parts[2][..index].to_string(),
        None => parts[2].to_string(),
    };
    let classifier = match parts.get(3) {
        Some(classifier) => match classifier.find('@') {
            Some(index) => format!("-{}", classifier[..index].to_string()),
            None => format!("-{}", classifier.to_string()),
        },
        None => "".to_string(),
    };
    let extension = match name.find('@') {
        Some(index) => name[index + 1..].to_string(),
        None => "jar".to_string(),
    };

    group
        + std::path::MAIN_SEPARATOR_STR
        + &artifact
        + std::path::MAIN_SEPARATOR_STR
        + &version
        + std::path::MAIN_SEPARATOR_STR
        + &format!("{}-{}{}.{}", artifact, version, classifier, extension)
}

pub(crate) fn allowed_rule(library: &Value) -> bool {
    let mut allowed = false;

    if let Some(rules) = library.get("rules") {
        for rule in rules.as_array().unwrap() {
            let rule = rule.as_object().unwrap();
            let action = rule["action"].as_str().unwrap();
            let os = rule.get("os");

            if action == "allow" {
                if os.is_none() {
                    allowed = true;
                } else {
                    let os = os.unwrap().as_object().unwrap();
                    let name = os.get("name").unwrap().as_str().unwrap();
                    if name == get_os() {
                        allowed = true;
                    }
                }
            } else if action == "disallow" {
                if os.is_none() {
                    allowed = false;
                } else {
                    let os = os.unwrap().as_object().unwrap();
                    let name = os.get("name").unwrap().as_str().unwrap();
                    if name == get_os() {
                        allowed = false;
                    }
                }
            }
        }

        allowed
    } else {
        true
    }
}

pub(crate) async fn sort_libs(
    libs: &Vec<Value>,
    libraries_dir: &Path,
    base_url: &str,
) -> Result<Vec<Value>, Box<dyn Error + Send + Sync>> {
    let mut libraries_vec = vec![];

    for library in libs {
        let name = library["name"].as_str().unwrap();
        let base_url = match library {
            Value::Object(library) => match library.get("url") {
                Some(url) => url.as_str().unwrap(),
                None => base_url,
            },
            _ => base_url,
        };
        let url = format!("{}{}", base_url, get_lib_path(name));
        let url = match library {
            Value::Object(library) => match library.get("downloads") {
                Some(downloads) => match downloads.get("artifact") {
                    Some(artifact) => match artifact.get("url") {
                        Some(url) => url.as_str().unwrap().to_string(),
                        None => url,
                    },
                    None => url,
                },
                None => url,
            },
            Value::String(_) => url,
            _ => url,
        };
        let hash = match library {
            Value::Object(library) => match library.get("downloads") {
                Some(downloads) => match downloads.get("artifact") {
                    Some(artifact) => match artifact.get("sha1") {
                        Some(sha1) => sha1.as_str().unwrap(),
                        None => "",
                    },
                    None => "",
                },
                None => "",
            },
            Value::String(_) => "",
            _ => "",
        };

        let path = libraries_dir.join(get_lib_path(name));

        if !path.exists() && allowed_rule(library) {
            libraries_vec.push(serde_json::json!({
                "name": name,
                "url": url,
                "hash": hash,
                "path": path.to_str().unwrap(),
            }));
        }
    }

    Ok(libraries_vec)
}

pub(crate) async fn download_libs(
    libs: &Vec<Value>,
    progress: &mut events::Progress,
    progress_sender: broadcast::Sender<events::Progress>,
) -> Result<events::Progress, Box<dyn Error + Send + Sync>> {
    let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(50));
    let mut tasks = vec![];
    let current_progress = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(progress.current));
    let total_progress = progress.total;

    for library in libs {
        let name = library["name"].as_str().unwrap().to_string();
        let url = library["url"].as_str().unwrap().to_string();
        let hash = library["hash"].as_str().unwrap().to_string();
        let path = Path::new(library["path"].as_str().unwrap()).to_path_buf();

        let semaphore = semaphore.clone();
        let progress_sender = progress_sender.clone();
        let current_progress = current_progress.clone();

        tasks.push(tokio::spawn(async move {
            let _permit = semaphore.acquire().await.unwrap();
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).await?;
            }
            try_download_file(super::utils::get_http_client(), &url, &path, &hash, 3).await?;

            let current = current_progress.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            let _ = progress_sender.send(events::Progress {
                task: "downloading_libraries".to_string(),
                file: name.to_string(),
                total: total_progress,
                current,
            });

            Ok::<(), Box<dyn Error + Send + Sync>>(())
        }));
    }

    for task in tasks {
        task.await.unwrap()?;
    }

    progress.current = current_progress.load(std::sync::atomic::Ordering::SeqCst);
    Ok(progress.clone())
}

pub(crate) async fn sort_natives(
    natives: &Vec<Value>,
    natives_dir: &std::path::Path,
) -> Vec<Value> {
    let mut natives_vec = vec![];
    let natives_json = natives_dir.join("natives.json");
    let parsed_natives: Option<serde_json::Value> = if natives_json.exists() {
        fs::read_to_string(&natives_json)
            .await
            .ok()
            .and_then(|content| serde_json::from_str(&content).ok())
    } else {
        None
    };

    for library in natives {
        let library = library.as_object().unwrap();
        let name = library["name"].as_str().unwrap();

        if library.get("downloads").is_none() {
            continue;
        }

        let classifiers = library["downloads"].get("classifiers");

        if classifiers.is_none() {
            continue;
        }

        let classifiers = classifiers.unwrap().as_object().unwrap();
        let natives = classifiers.get(&("natives-".to_string() + get_os().as_str()));

        if natives.is_none() {
            continue;
        }

        let natives = natives.unwrap().as_object().unwrap();
        let hash = natives["sha1"].as_str().unwrap();
        let parts: Vec<&str> = name.split(':').collect();
        let artifact = parts[1];
        let version = parts[2];
        let path = natives_dir.join(
            &format!(
                "{}-{}-natives-{}.jar",
                artifact,
                version,
                get_os().replace("windows", "win")
            )
            .replace("linux", "nix"),
        );

        if let Some(parsed) = parsed_natives.as_ref() {
            if let Some(extracted) = parsed[name].as_array() {
                let mut all_exist = true;
                for native in extracted {
                    if let Some(native_path_str) = native["path"].as_str() {
                        if !Path::new(native_path_str).exists() {
                            all_exist = false;
                            break;
                        }
                    } else {
                        all_exist = false;
                        break;
                    }
                }

                if all_exist && !extracted.is_empty() {
                    continue;
                }
            }
        }

        natives_vec.push(serde_json::json!({
            "name": name,
            "url": natives["url"].as_str().unwrap(),
            "hash": hash,
            "path": path.to_str().unwrap(),
        }));
    }

    natives_vec
}

pub(crate) async fn extract_natives(
    natives: &Vec<Value>,
    natives_dir: &std::path::Path,
    progress: &mut events::Progress,
    progress_sender: broadcast::Sender<events::Progress>,
) -> Result<events::Progress, Box<dyn Error + Send + Sync>> {
    if natives.is_empty() {
        return Ok(progress.clone());
    }

    let natives_json = natives_dir.join("natives.json");
    let mut natives_json_content = if natives_json.exists() {
        let natives_json_content = fs::read_to_string(&natives_json).await.unwrap_or_default();
        serde_json::from_str(&natives_json_content).unwrap_or_else(|_| serde_json::Map::new())
    } else {
        serde_json::Map::new()
    };

    let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(16));
    let current_progress = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let total_natives = natives.len() as u64;
    let mut tasks = Vec::with_capacity(natives.len());

    for library in natives {
        let name = library["name"].as_str().unwrap().to_string();
        let url = library["url"].as_str().unwrap().to_string();
        let hash = library["hash"].as_str().unwrap().to_string();
        let path = Path::new(library["path"].as_str().unwrap()).to_path_buf();
        let natives_dir_buf = natives_dir.to_path_buf();
        let semaphore = semaphore.clone();
        let current_progress = current_progress.clone();
        let progress_sender = progress_sender.clone();

        tasks.push(tokio::spawn(async move {
            let _permit = semaphore.acquire().await.unwrap();
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).await?;
            }
            let client = super::utils::get_http_client();
            try_download_file(client, &url, &path, &hash, 3).await?;

            let extracted = extract_all(&path, &natives_dir_buf).await?;
            let _ = fs::remove_file(&path).await;

            let current = current_progress.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            let _ = progress_sender.send(events::Progress {
                task: "extracting_natives".to_string(),
                file: name.clone(),
                total: total_natives,
                current,
            });

            Ok::<(String, Vec<Value>), Box<dyn Error + Send + Sync>>((name, extracted))
        }));
    }

    for task in tasks {
        let (name, extracted) = task.await.unwrap()?;
        natives_json_content.insert(name, serde_json::Value::Array(extracted));
    }

    progress.current = current_progress.load(std::sync::atomic::Ordering::Relaxed);
    progress.total = total_natives;

    fs::create_dir_all(natives_dir).await?;
    fs::write(
        natives_json,
        serde_json::Value::Object(natives_json_content).to_string(),
    )
    .await
    .unwrap();

    Ok(progress.clone())
}

pub(crate) fn get_libraries_classpath(
    game_dir: &std::path::PathBuf,
    libraries: &Vec<Value>,
) -> Vec<String> {
    let mut classpath = Vec::new();
    let mut seen = HashSet::new();

    for library in libraries {
        let name = match library {
            serde_json::Value::Object(library) => library["name"].as_str().unwrap(),
            serde_json::Value::String(library) => library.as_str(),
            _ => "",
        };

        let path = game_dir.join("libraries").join(get_lib_path(name));
        if path.exists() && allowed_rule(library) {
            let path_str = path.to_str().unwrap().to_string();
            if seen.insert(path_str.clone()) {
                classpath.push(path_str);
            }
        }
    }

    classpath
}

pub(crate) async fn install_libraries_inner(
    game_dir: &std::path::PathBuf,
    java_executable: &std::path::PathBuf,
    version: &InternalVersion,
    progress_sender: broadcast::Sender<events::Progress>,
) -> Result<events::Progress, Box<dyn Error + Send + Sync>> {
    if version.profile.is_null() {
        return Err("Please install a version before installing libraries".into());
    }

    let mut progress = events::Progress {
        task: "checking_libraries".to_string(),
        file: String::new(),
        current: 0,
        total: 0,
    };
    let _ = progress_sender.send(progress.clone());

    let libraries_dir = game_dir.join("libraries");
    let natives_dir = game_dir
        .join("versions")
        .join(format!("{}-natives", &version.id));

    let vanilla_libs = sort_libs(
        &version.profile["libraries"].as_array().unwrap(),
        &libraries_dir,
        "https://libraries.minecraft.net/",
    )
    .await
    .unwrap();
    let modded_libs = if version.modded_profile.is_object() {
        sort_libs(
            &version.modded_profile["libraries"].as_array().unwrap(),
            &libraries_dir,
            if version.forge.enabled {
                "https://maven.creeperhost.net/"
            } else if version.neoforge.enabled {
                "https://maven.neoforged.net/releases/"
            } else if version.fabric.enabled {
                "https://maven.fabricmc.net/"
            } else if version.quilt.enabled {
                "https://maven.quiltmc.org/repository/release/"
            } else {
                "https://libraries.minecraft.net/"
            },
        )
        .await
        .unwrap()
    } else {
        vec![]
    };
    let post_processing_libs =
        if (version.forge.enabled && !version.forge.legacy) || version.neoforge.enabled {
            sort_libs(
                &version.forge.install_profile["libraries"]
                    .as_array()
                    .unwrap(),
                &libraries_dir,
                if version.forge.enabled {
                    "https://maven.creeperhost.net/"
                } else {
                    "https://maven.neoforged.net/releases/"
                },
            )
            .await
            .unwrap()
        } else {
            vec![]
        };

    let mut libs =
        Vec::with_capacity(vanilla_libs.len() + modded_libs.len() + post_processing_libs.len());
    let mut seen_lib_paths = HashSet::new();
    for lib in vanilla_libs
        .into_iter()
        .chain(modded_libs)
        .chain(post_processing_libs)
    {
        if let Some(p) = lib["path"].as_str() {
            if seen_lib_paths.insert(p.to_string()) {
                libs.push(lib);
            }
        }
    }

    progress = events::Progress {
        task: "downloading_libraries".to_string(),
        file: String::new(),
        total: libs.len() as u64,
        current: 0,
    };
    let _ = progress_sender.send(progress.clone());

    download_libs(&libs, &mut progress, progress_sender.clone()).await?;

    if (version.forge.enabled && !version.forge.legacy) || version.neoforge.enabled {
        forge::post_process(
            game_dir,
            java_executable,
            &version.forge.install_profile,
            progress_sender.clone(),
        )
        .await?;
    }

    let vanilla_natives = sort_natives(
        &version.profile["libraries"].as_array().unwrap(),
        &natives_dir,
    )
    .await;
    let modded_natives = if version.modded_profile.is_object() {
        sort_natives(
            &version.modded_profile["libraries"].as_array().unwrap(),
            &natives_dir,
        )
        .await
    } else {
        vec![]
    };

    let mut natives = Vec::with_capacity(vanilla_natives.len() + modded_natives.len());
    let mut seen_native_names = HashSet::new();
    for native in vanilla_natives.into_iter().chain(modded_natives) {
        if let Some(n) = native["name"].as_str() {
            if seen_native_names.insert(n.to_string()) {
                natives.push(native);
            }
        }
    }

    progress = events::Progress {
        task: "checking_natives".to_string(),
        file: String::new(),
        total: natives.len() as u64,
        current: 0,
    };
    let _ = progress_sender.send(progress.clone());

    progress = extract_natives(&natives, &natives_dir, &mut progress, progress_sender).await?;
    Ok(progress)
}

impl Launcher {
    pub async fn install_libraries(&mut self) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.progress = install_libraries_inner(
            &self.game_dir,
            &self.java_executable,
            &self.version,
            self.progress_sender.clone(),
        )
        .await?;
        Ok(())
    }

    pub(crate) fn get_classpath(&self) -> Vec<String> {
        let mut classpath = get_libraries_classpath(
            &self.game_dir,
            &self.version.profile["libraries"].as_array().unwrap(),
        );

        if self.version.modded_profile.is_object()
            && self.version.modded_profile["libraries"].is_array()
        {
            let modded_classpath = get_libraries_classpath(
                &self.game_dir,
                &self.version.modded_profile["libraries"].as_array().unwrap(),
            );
            for path in modded_classpath {
                if !classpath.contains(&path) {
                    classpath.push(path);
                }
            }
        }

        classpath
    }
}
