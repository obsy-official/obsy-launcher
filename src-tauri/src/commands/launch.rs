use crate::error::{ApiError, ErrorCode};
use crate::{is_safe_jvm_arg, minecraft, open_launcher, validate_safe_id, AppState};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Clone, serde::Serialize)]
struct LaunchProgressPayload {
    status: String,
    progress: f32,
    detail: Option<String>,
}

#[tauri::command]
pub fn is_game_running(state: State<'_, AppState>) -> bool {
    state
        .is_game_running
        .load(std::sync::atomic::Ordering::SeqCst)
}

#[tauri::command]
pub async fn launch_game(
    profile_id: String,
    version_id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), ApiError> {
    if state
        .is_game_running
        .compare_exchange(
            false,
            true,
            std::sync::atomic::Ordering::SeqCst,
            std::sync::atomic::Ordering::SeqCst,
        )
        .is_err()
    {
        return Err(ApiError::already_running());
    }

    let res = launch_game_inner(profile_id, version_id, &state, app).await;
    if res.is_err() {
        state
            .is_game_running
            .store(false, std::sync::atomic::Ordering::SeqCst);
    }
    res
}

async fn launch_game_inner(
    profile_id: String,
    version_id: String,
    state: &State<'_, AppState>,
    app: AppHandle,
) -> Result<(), ApiError> {
    validate_safe_id(&version_id).map_err(|e| ApiError::new(ErrorCode::InvalidInput, e, false))?;
    let (launcher_state, profile) = {
        let l_state = state
            .launcher_state
            .lock()
            .map_err(|e| ApiError::new(ErrorCode::Storage, e.to_string(), false))?
            .clone();
        let profiles = state.profile_store.load();
        let profile = profiles
            .into_iter()
            .find(|p| p.id == profile_id)
            .ok_or_else(|| ApiError::new(ErrorCode::NotFound, "Profile not found", false))?;
        (l_state, profile)
    };

    let auth = if profile.microsoft {
        open_launcher::auth::Auth::new(
            "msa".to_string(),
            "{}".to_string(),
            profile.username.clone(),
            profile.id.clone(),
            profile.access_token.clone().unwrap_or_default(),
        )
    } else {
        open_launcher::auth::OfflineAuth::new(&profile.username)
    };

    let mc_dir = crate::minecraft::versions::get_minecraft_dir();
    let mc_dir_str = mc_dir
        .to_str()
        .ok_or_else(|| ApiError::new(ErrorCode::Storage, "Invalid minecraft dir path", false))?
        .to_string();

    let instance = crate::minecraft::instances::read_instance(&mc_dir, &version_id)
        .map_err(|e| ApiError::new(ErrorCode::NotFound, e, false))?;
    let loader_version = minecraft::instances::resolve_loader_version(
        instance.loader.as_deref(),
        instance.loader_version.as_deref(),
        &instance.minecraft_version,
    )
    .await
    .map_err(|e| ApiError::new(ErrorCode::Network, e, true))?;
    let mc_base_version = instance.minecraft_version;
    let loader = instance.loader;

    let version_jar_exists = mc_dir
        .join("versions")
        .join(&mc_base_version)
        .join(format!("{mc_base_version}.jar"))
        .exists();
    let required_bytes: u64 = if version_jar_exists {
        128 * 1024 * 1024
    } else {
        512 * 1024 * 1024
    };
    let mc_dir_disk = mc_dir.clone();
    tokio::task::spawn_blocking(move || {
        crate::minecraft::disk::ensure_disk_space(&mc_dir_disk, required_bytes)
    })
    .await
    .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string(), false))??;

    let java_path = if let Some(path) = &launcher_state.java_path {
        if path.trim().is_empty() {
            crate::minecraft::java::download_java_if_needed(&mc_base_version, &app)
                .await
                .map_err(|e| ApiError::new(ErrorCode::Java, e, true))?
        } else {
            let check_path = path.clone();
            let is_ok = tokio::task::spawn_blocking(move || {
                std::process::Command::new(&check_path)
                    .arg("-version")
                    .output()
                    .is_ok_and(|out| out.status.success())
            })
            .await
            .unwrap_or(false);
            if is_ok {
                path.clone()
            } else {
                crate::minecraft::java::download_java_if_needed(&mc_base_version, &app)
                    .await
                    .map_err(|e| ApiError::new(ErrorCode::Java, e, true))?
            }
        }
    } else {
        crate::minecraft::java::download_java_if_needed(&mc_base_version, &app)
            .await
            .map_err(|e| ApiError::new(ErrorCode::Java, e, true))?
    };

    let mut launcher = open_launcher::Launcher::new(
        &mc_dir_str,
        &java_path,
        open_launcher::version::Version {
            minecraft_version: mc_base_version.clone(),
            loader: loader.clone(),
            loader_version: loader_version.clone(),
        },
    )
    .await;

    let mut iso_dir = mc_dir.clone();
    iso_dir.push("instances");
    iso_dir.push(&version_id);

    if !iso_dir.exists() {
        let _ = std::fs::create_dir_all(&iso_dir);
    }

    launcher.set_execution_directory(iso_dir);

    launcher.auth(auth);
    launcher.fullscreen(launcher_state.fullscreen);
    launcher.custom_resolution(
        launcher_state.screen_width as i32,
        launcher_state.screen_height as i32,
    );
    #[cfg(target_os = "macos")]
    {
        launcher.jvm_arg("-XstartOnFirstThread");
        launcher.jvm_arg("-Djava.awt.headless=false");
        launcher.jvm_arg("-Dapple.awt.UIElement=false");
    }

    launcher.jvm_arg(&format!("-Xmx{}M", launcher_state.memory_amount));

    // Modern Aikar's G1GC flags to eliminate lag spikes and optimize chunk generation
    launcher.jvm_arg("-XX:+UseG1GC");
    launcher.jvm_arg("-XX:+ParallelRefProcEnabled");
    launcher.jvm_arg("-XX:MaxGCPauseMillis=200");
    launcher.jvm_arg("-XX:+UnlockExperimentalVMOptions");
    launcher.jvm_arg("-XX:+DisableExplicitGC");
    launcher.jvm_arg("-XX:+AlwaysPreTouch");
    launcher.jvm_arg("-XX:G1NewSizePercent=30");
    launcher.jvm_arg("-XX:G1MaxNewSizePercent=40");
    launcher.jvm_arg("-XX:G1ReservePercent=20");
    launcher.jvm_arg("-XX:G1HeapRegionSize=8M");

    if !launcher_state.jvm_arguments.is_empty() {
        for arg in launcher_state.jvm_arguments.split_whitespace() {
            if is_safe_jvm_arg(arg) {
                launcher.jvm_arg(arg);
            } else {
                eprintln!(
                    "[SECURITY] Filtered out potentially dangerous JVM argument: {}",
                    arg
                );
            }
        }
    }

    let mut progress = launcher.on_progress();
    let app_clone = app.clone();

    tokio::spawn(async move {
        let mut last_emit = std::time::Instant::now()
            .checked_sub(std::time::Duration::from_millis(200))
            .unwrap_or_else(std::time::Instant::now);
        let mut last_status = String::new();
        let mut assets_pct = 0.0_f32;
        let mut libs_pct = 0.0_f32;
        let mut natives_pct = 0.0_f32;

        while let Ok(prog) = progress.recv().await {
            let percentage = if prog.total > 0 {
                (prog.current as f32 / prog.total as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };

            match prog.task.as_str() {
                "checking_assets" | "downloading_assets" => {
                    assets_pct = assets_pct.max(percentage);
                }
                "checking_libraries" | "downloading_libraries" | "post_processing" => {
                    libs_pct = libs_pct.max(percentage);
                }
                "checking_natives" | "extracting_natives" => {
                    natives_pct = natives_pct.max(percentage);
                }
                _ => {}
            }

            let global_percentage = 0.15 + 0.40 * assets_pct + 0.35 * libs_pct + 0.10 * natives_pct;

            let now = std::time::Instant::now();
            let is_finished = prog.total > 0 && prog.current >= prog.total;
            let status_changed = prog.task != last_status;
            let elapsed_ms = now.duration_since(last_emit).as_millis();

            if is_finished || status_changed || elapsed_ms >= 50 {
                last_emit = now;
                last_status = prog.task.clone();

                let detail = if prog.task == "downloading_assets" {
                    let current_mb = prog.current as f32 / 1_048_576.0;
                    let total_mb = prog.total as f32 / 1_048_576.0;
                    Some(format!("{:.1}/{:.1} MB", current_mb, total_mb))
                } else if prog.task == "downloading_libraries" || prog.task == "extracting_natives"
                {
                    Some(format!("{}/{}", prog.current, prog.total))
                } else {
                    None
                };

                let _ = app_clone.emit(
                    "launch-progress",
                    LaunchProgressPayload {
                        status: prog.task,
                        progress: global_percentage,
                        detail,
                    },
                );
            }
        }
    });

    app.emit(
        "launch-progress",
        LaunchProgressPayload {
            status: "installing_version".to_string(),
            progress: 0.1,
            detail: None,
        },
    )
    .map_err(|e| e.to_string())?;
    launcher
        .install_version()
        .await
        .map_err(|e| ApiError::new(ErrorCode::Network, e.to_string(), true))?;

    app.emit(
        "launch-progress",
        LaunchProgressPayload {
            status: "installing_assets".to_string(),
            progress: 0.15,
            detail: None,
        },
    )
    .map_err(|e| e.to_string())?;
    launcher
        .install_assets_and_libraries()
        .await
        .map_err(|e| ApiError::new(ErrorCode::Network, e.to_string(), true))?;

    app.emit(
        "launch-progress",
        LaunchProgressPayload {
            status: "launching".to_string(),
            progress: 1.0,
            detail: None,
        },
    )
    .map_err(|e| e.to_string())?;

    let mut command = launcher.command().map_err(|e| e.to_string())?;

    command.stdout(std::process::Stdio::piped());
    command.stderr(std::process::Stdio::piped());

    let mut child = command.spawn().map_err(|e| e.to_string())?;

    let session_logs = Arc::new(Mutex::new(Vec::<String>::new()));
    let start_time = std::time::Instant::now();
    let version_id_clone = version_id.clone();
    let memory_amount = launcher_state.memory_amount;

    let app_clone_out = app.clone();
    let session_logs_out = session_logs.clone();
    if let Some(stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            let reader = BufReader::new(stdout);
            for line in reader.lines().flatten() {
                println!("[MC STDOUT] {}", line);
                if let Ok(mut lock) = session_logs_out.lock() {
                    if lock.len() < 2000 {
                        lock.push(line.clone());
                    }
                }
                let _ = app_clone_out.emit("minecraft-log", line);
            }
        });
    }

    let app_clone_err = app.clone();
    let session_logs_err = session_logs.clone();
    if let Some(stderr) = child.stderr.take() {
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            let reader = BufReader::new(stderr);
            for line in reader.lines().flatten() {
                eprintln!("[MC STDERR] {}", line);
                if let Ok(mut lock) = session_logs_err.lock() {
                    if lock.len() < 2000 {
                        lock.push(line.clone());
                    }
                }
                let _ = app_clone_err.emit("minecraft-error", line);
            }
        });
    }

    let _ = app.emit(
        "launch-progress",
        LaunchProgressPayload {
            status: "success".to_string(),
            progress: 1.0,
            detail: None,
        },
    );

    let app_clone_wait = app.clone();
    let launch_behavior = launcher_state.effective_launch_behavior().to_string();

    std::thread::spawn(move || {
        match launch_behavior.as_str() {
            "exit" => {
                std::thread::sleep(std::time::Duration::from_millis(1000));
                app_clone_wait.exit(0);
                return;
            }
            "hide" => {
                std::thread::sleep(std::time::Duration::from_millis(4000));
                let _ = app_clone_wait.emit("launcher-visibility", false);
                if let Some(window) = app_clone_wait.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            _ => {}
        }

        let exit_status = child.wait().ok();
        let duration_secs = start_time.elapsed().as_secs();

        // Record playtime
        if let Some(app_state) = app_clone_wait.try_state::<AppState>() {
            if let Ok(mut store) = app_state.playtime_store.lock() {
                store.add_session(&version_id_clone, duration_secs, &app_clone_wait);
            }
        } else {
            let mut store = minecraft::playtime::PlaytimeStore::load(&app_clone_wait);
            store.add_session(&version_id_clone, duration_secs, &app_clone_wait);
        }

        // Analyze potential crash
        let logs_combined = session_logs
            .lock()
            .map(|l| l.join("\n"))
            .unwrap_or_default();
        let exit_code = exit_status.and_then(|s| s.code());
        if let Some(diag) =
            minecraft::crash::diagnose(exit_code, &logs_combined, &version_id_clone, memory_amount)
        {
            let _ = app_clone_wait.emit("minecraft-crash-diagnostic", &diag);
            if let Some(app_state) = app_clone_wait.try_state::<AppState>() {
                if let Ok(mut lock) = app_state.last_crash.lock() {
                    *lock = Some(diag);
                }
            }
        }

        if let Some(window) = app_clone_wait.get_webview_window("main") {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
        let _ = app_clone_wait.emit("launcher-visibility", true);

        if let Some(app_state) = app_clone_wait.try_state::<AppState>() {
            app_state
                .is_game_running
                .store(false, std::sync::atomic::Ordering::SeqCst);
        }

        let _ = app_clone_wait.emit(
            "launch-progress",
            LaunchProgressPayload {
                status: "finished".to_string(),
                progress: 0.0,
                detail: None,
            },
        );
    });

    Ok(())
}
