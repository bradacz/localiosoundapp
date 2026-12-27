use crate::app_info::detect_desktop_env;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::AppHandle;

pub const STUDIO_MENU_ACTION_EVENT: &str = "studio-menu-action";

pub mod action_id {
    pub const OPEN_ABOUT: &str = "open-about";
    pub const OPEN_SETTINGS: &str = "open-settings";
    pub const CHECK_UPDATES: &str = "check-updates";
    pub const OPEN_HELP: &str = "open-help";
    pub const OPEN_SHORTCUTS: &str = "open-shortcuts";
    pub const OPEN_WHATS_NEW: &str = "open-whats-new";
    pub const REPORT_BUG: &str = "report-bug";
    #[allow(dead_code)]
    pub const NEW_SESSION: &str = "new-session";
}

pub fn build_app_menu<R: tauri::Runtime>(
    app: &AppHandle<R>,
    lang: &str,
    desktop_env: &str,
) -> tauri::Result<Option<Menu<R>>> {
    let is_cs = lang != "en";

    #[cfg(target_os = "macos")]
    {
        let _ = desktop_env;
        let about = MenuItem::with_id(
            app,
            action_id::OPEN_ABOUT,
            if is_cs { "O aplikaci LocalioSound" } else { "About LocalioSound" },
            true,
            None::<&str>,
        )?;
        let settings = MenuItem::with_id(
            app,
            action_id::OPEN_SETTINGS,
            if is_cs { "Nastavení…" } else { "Settings…" },
            true,
            Some("CmdOrCtrl+,"),
        )?;
        let check_updates = MenuItem::with_id(
            app,
            action_id::CHECK_UPDATES,
            if is_cs { "Zkontrolovat aktualizace…" } else { "Check for Updates…" },
            true,
            None::<&str>,
        )?;

        let app_submenu = Submenu::with_items(
            app,
            "LocalioSound",
            true,
            &[
                &about,
                &PredefinedMenuItem::separator(app)?,
                &settings,
                &check_updates,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::services(app, None)?,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::hide(app, None)?,
                &PredefinedMenuItem::hide_others(app, None)?,
                &PredefinedMenuItem::show_all(app, None)?,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::quit(app, None)?,
            ],
        )?;

        let edit_submenu = Submenu::with_items(
            app,
            if is_cs { "Úpravy" } else { "Edit" },
            true,
            &[
                &PredefinedMenuItem::undo(app, None)?,
                &PredefinedMenuItem::redo(app, None)?,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::cut(app, None)?,
                &PredefinedMenuItem::copy(app, None)?,
                &PredefinedMenuItem::paste(app, None)?,
                &PredefinedMenuItem::select_all(app, None)?,
            ],
        )?;

        let window_submenu = Submenu::with_items(
            app,
            if is_cs { "Okno" } else { "Window" },
            true,
            &[
                &PredefinedMenuItem::minimize(app, None)?,
                &PredefinedMenuItem::maximize(app, None)?,
                &PredefinedMenuItem::close_window(app, None)?,
            ],
        )?;

        let help_open = MenuItem::with_id(
            app,
            action_id::OPEN_HELP,
            if is_cs { "Nápověda pro LocalioSound" } else { "LocalioSound Help" },
            true,
            None::<&str>,
        )?;
        let help_shortcuts = MenuItem::with_id(
            app,
            action_id::OPEN_SHORTCUTS,
            if is_cs { "Klávesové zkratky" } else { "Keyboard Shortcuts" },
            true,
            None::<&str>,
        )?;
        let help_whats_new = MenuItem::with_id(
            app,
            action_id::OPEN_WHATS_NEW,
            if is_cs { "Co je nového" } else { "What’s New" },
            true,
            None::<&str>,
        )?;
        let help_bug = MenuItem::with_id(
            app,
            action_id::REPORT_BUG,
            if is_cs { "Nahlásit chybu…" } else { "Report a Bug…" },
            true,
            None::<&str>,
        )?;

        let help_submenu = Submenu::with_items(
            app,
            if is_cs { "Nápověda" } else { "Help" },
            true,
            &[
                &help_open,
                &help_shortcuts,
                &help_whats_new,
                &PredefinedMenuItem::separator(app)?,
                &help_bug,
            ],
        )?;

        let menu = Menu::with_items(app, &[&app_submenu, &edit_submenu, &window_submenu, &help_submenu])?;
        Ok(Some(menu))
    }

    #[cfg(target_os = "windows")]
    {
        let _ = desktop_env;
        let new_session = MenuItem::with_id(
            app,
            action_id::NEW_SESSION,
            if is_cs { "Nová session" } else { "New Session" },
            true,
            Some("CmdOrCtrl+N"),
        )?;
        let settings = MenuItem::with_id(
            app,
            action_id::OPEN_SETTINGS,
            if is_cs { "Nastavení…" } else { "Settings…" },
            true,
            Some("CmdOrCtrl+,"),
        )?;
        let file_menu = Submenu::with_items(
            app,
            if is_cs { "Soubor" } else { "File" },
            true,
            &[
                &new_session,
                &settings,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::quit(app, None)?,
            ],
        )?;
        let edit_menu = Submenu::with_items(
            app,
            if is_cs { "Úpravy" } else { "Edit" },
            true,
            &[
                &PredefinedMenuItem::undo(app, None)?,
                &PredefinedMenuItem::redo(app, None)?,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::cut(app, None)?,
                &PredefinedMenuItem::copy(app, None)?,
                &PredefinedMenuItem::paste(app, None)?,
                &PredefinedMenuItem::select_all(app, None)?,
            ],
        )?;
        let help_open = MenuItem::with_id(
            app,
            action_id::OPEN_HELP,
            if is_cs { "Nápověda pro LocalioSound Studio" } else { "LocalioSound Studio Help" },
            true,
            Some("F1"),
        )?;
        let help_shortcuts = MenuItem::with_id(
            app,
            action_id::OPEN_SHORTCUTS,
            if is_cs { "Klávesové zkratky" } else { "Keyboard Shortcuts" },
            true,
            None::<&str>,
        )?;
        let help_whats_new = MenuItem::with_id(
            app,
            action_id::OPEN_WHATS_NEW,
            if is_cs { "Co je nového" } else { "What’s New" },
            true,
            None::<&str>,
        )?;
        let help_bug = MenuItem::with_id(
            app,
            action_id::REPORT_BUG,
            if is_cs { "Nahlásit chybu…" } else { "Report a Bug…" },
            true,
            None::<&str>,
        )?;
        let help_updates = MenuItem::with_id(
            app,
            action_id::CHECK_UPDATES,
            if is_cs { "Zkontrolovat aktualizace…" } else { "Check for Updates…" },
            true,
            None::<&str>,
        )?;
        let help_about = MenuItem::with_id(
            app,
            action_id::OPEN_ABOUT,
            if is_cs { "O aplikaci LocalioSound Studio" } else { "About LocalioSound Studio" },
            true,
            None::<&str>,
        )?;
        let help_menu = Submenu::with_items(
            app,
            if is_cs { "Nápověda" } else { "Help" },
            true,
            &[
                &help_open,
                &help_shortcuts,
                &help_whats_new,
                &PredefinedMenuItem::separator(app)?,
                &help_bug,
                &help_updates,
                &PredefinedMenuItem::separator(app)?,
                &help_about,
            ],
        )?;
        let menu = Menu::with_items(app, &[&file_menu, &edit_menu, &help_menu])?;
        Ok(Some(menu))
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        if desktop_env != "kde" {
            // GNOME and other Linux desktops use the in-window ☰ primary menu button.
            return Ok(None);
        }
        let new_session = MenuItem::with_id(
            app,
            action_id::NEW_SESSION,
            if is_cs { "Nová session" } else { "New Session" },
            true,
            Some("CmdOrCtrl+N"),
        )?;
        let file_menu = Submenu::with_items(
            app,
            if is_cs { "Soubor" } else { "File" },
            true,
            &[
                &new_session,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::quit(app, None)?,
            ],
        )?;
        let edit_menu = Submenu::with_items(
            app,
            if is_cs { "Úpravy" } else { "Edit" },
            true,
            &[
                &PredefinedMenuItem::undo(app, None)?,
                &PredefinedMenuItem::redo(app, None)?,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::cut(app, None)?,
                &PredefinedMenuItem::copy(app, None)?,
                &PredefinedMenuItem::paste(app, None)?,
                &PredefinedMenuItem::select_all(app, None)?,
            ],
        )?;
        let settings_configure = MenuItem::with_id(
            app,
            action_id::OPEN_SETTINGS,
            if is_cs { "Nastavit LocalioSound Studio…" } else { "Configure LocalioSound Studio…" },
            true,
            Some("CmdOrCtrl+,"),
        )?;
        let settings_shortcuts = MenuItem::with_id(
            app,
            action_id::OPEN_SHORTCUTS,
            if is_cs { "Klávesové zkratky" } else { "Keyboard Shortcuts" },
            true,
            None::<&str>,
        )?;
        let settings_menu = Submenu::with_items(
            app,
            if is_cs { "Nastavení" } else { "Settings" },
            true,
            &[&settings_configure, &settings_shortcuts],
        )?;
        let help_open = MenuItem::with_id(
            app,
            action_id::OPEN_HELP,
            if is_cs { "Příručka pro LocalioSound Studio" } else { "LocalioSound Studio Handbook" },
            true,
            Some("F1"),
        )?;
        let help_whats_new = MenuItem::with_id(
            app,
            action_id::OPEN_WHATS_NEW,
            if is_cs { "Co je nového" } else { "What’s New" },
            true,
            None::<&str>,
        )?;
        let help_bug = MenuItem::with_id(
            app,
            action_id::REPORT_BUG,
            if is_cs { "Nahlásit chybu…" } else { "Report a Bug…" },
            true,
            None::<&str>,
        )?;
        let help_about = MenuItem::with_id(
            app,
            action_id::OPEN_ABOUT,
            if is_cs { "O aplikaci LocalioSound Studio" } else { "About LocalioSound Studio" },
            true,
            None::<&str>,
        )?;
        let help_menu = Submenu::with_items(
            app,
            if is_cs { "Nápověda" } else { "Help" },
            true,
            &[
                &help_open,
                &help_whats_new,
                &help_bug,
                &PredefinedMenuItem::separator(app)?,
                &help_about,
            ],
        )?;
        let menu = Menu::with_items(app, &[&file_menu, &edit_menu, &settings_menu, &help_menu])?;
        Ok(Some(menu))
    }
}

pub fn apply_app_menu<R: tauri::Runtime>(app: &AppHandle<R>, lang: &str) -> Result<(), String> {
    let desktop_env = detect_desktop_env();
    match build_app_menu(app, lang, desktop_env).map_err(|e| format!("Menu build failed: {e}"))? {
        Some(menu) => {
            app.set_menu(menu)
                .map_err(|e| format!("Failed to apply app menu: {e}"))?;
        }
        None => {
            let _ = app.remove_menu();
        }
    }
    Ok(())
}
