use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};

fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        let focused = window.is_focused().unwrap_or(false);
        if visible && focused {
            let _ = app.emit("launcher-visibility", false);
            let _ = window.hide();
        } else {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            let _ = app.emit("launcher-visibility", true);
        }
    }
}

pub fn setup_tray(app: &AppHandle, is_russian: bool) -> tauri::Result<()> {
    let toggle_label = if is_russian {
        "Показать / Скрыть"
    } else {
        "Show / Hide"
    };
    let folder_label = if is_russian {
        "Папка Minecraft"
    } else {
        "Minecraft Folder"
    };
    let quit_label = if is_russian { "Выход" } else { "Quit" };

    let toggle = MenuItem::with_id(app, "toggle", toggle_label, true, None::<&str>)?;
    let open_folder = MenuItem::with_id(app, "open_folder", folder_label, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &open_folder, &quit])?;

    let mut builder = TrayIconBuilder::with_id("obsy-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => toggle_main_window(app),
            "open_folder" => {
                let mc_dir = crate::minecraft::versions::get_minecraft_dir();
                let _ = std::fs::create_dir_all(&mc_dir);
                let _ = crate::open_path_or_url(app, &mc_dir.to_string_lossy(), false);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}
