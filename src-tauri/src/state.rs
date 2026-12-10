use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

static TOTAL_MEMORY_MB: OnceLock<u64> = OnceLock::new();

fn get_total_memory_mb() -> u64 {
    *TOTAL_MEMORY_MB.get_or_init(|| {
        let sys = sysinfo::System::new_with_specifics(
            sysinfo::RefreshKind::nothing().with_memory(sysinfo::MemoryRefreshKind::everything()),
        );
        sys.total_memory() / 1024 / 1024
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Language {
    English,
    Russian,
}

impl Default for Language {
    fn default() -> Self {
        Language::English
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Theme {
    Light,
    Dark,
}

impl Default for Theme {
    fn default() -> Self {
        Theme::Light
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LauncherState {
    pub scale: i32,
    pub language: Language,
    pub theme: Theme,

    pub memory_amount: i32,
    pub auto_memory: bool,

    pub screen_width: i32,
    pub screen_height: i32,
    pub fullscreen: bool,
    pub jvm_arguments: String,
    pub java_path: Option<String>,
    pub close_after_launch: bool,
    #[serde(default)]
    pub launch_behavior: Option<String>,
    #[serde(default)]
    pub download_speed_limit_kbps: u32,

    pub release_filter: bool,
    pub modded_filter: bool,
    pub snapshot_filter: bool,
    pub legacy_filter: bool,

    pub selected_profile_id: Option<String>,
    pub selected_version_id: Option<String>,
}

impl Default for LauncherState {
    fn default() -> Self {
        Self {
            scale: 1,
            language: Language::English,
            theme: Theme::Light,
            memory_amount: 4096,
            auto_memory: true,
            screen_width: 854,
            screen_height: 480,
            fullscreen: false,
            jvm_arguments: String::new(),
            java_path: None,
            close_after_launch: false,
            launch_behavior: None,
            download_speed_limit_kbps: 0,
            release_filter: true,
            modded_filter: true,
            snapshot_filter: false,
            legacy_filter: false,
            selected_profile_id: None,
            selected_version_id: None,
        }
    }
}

impl LauncherState {
    pub fn effective_launch_behavior(&self) -> &str {
        match self.launch_behavior.as_deref() {
            Some("exit") => "exit",
            Some("hide") => "hide",
            Some("keep") => "keep",
            _ => {
                if self.close_after_launch {
                    "hide"
                } else {
                    "keep"
                }
            }
        }
    }

    pub fn normalize(&mut self) {
        self.scale = self.scale.max(1);
        self.memory_amount = self.memory_amount.clamp(512, 65536);
        self.download_speed_limit_kbps = self.download_speed_limit_kbps.min(1_000_000);
        if self.auto_memory {
            let total_mb = get_total_memory_mb();
            let half_ram = (total_mb / 2) as i32;
            self.memory_amount = half_ram.clamp(2048, 8192);
        }
        if self.screen_width < 1 {
            self.screen_width = 854;
        }
        if self.screen_height < 1 {
            self.screen_height = 480;
        }
    }

    pub fn get_path(_app_handle: &tauri::AppHandle) -> PathBuf {
        crate::minecraft::versions::get_minecraft_dir().join("launcher_state.json")
    }

    pub fn load(app_handle: &tauri::AppHandle) -> Self {
        let path = Self::get_path(app_handle);
        let existed = path.exists();
        let mut state = if existed {
            match fs::read_to_string(&path) {
                Ok(contents) => serde_json::from_str(&contents).unwrap_or_default(),
                Err(_) => Self::default(),
            }
        } else {
            Self::default()
        };
        let before = state.clone();
        state.normalize();
        if !existed || before != state {
            let _ = state.save(app_handle);
        }
        state
    }

    pub fn save(&self, app_handle: &tauri::AppHandle) -> Result<(), String> {
        let path = Self::get_path(app_handle);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let contents = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, contents).map_err(|e| e.to_string())?;
        Ok(())
    }
}
