//! The menu of the app on macOS. `WKWebView` has no reload shortcut, and the
//! default menu has no Reload.

use tauri::menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{App, Manager, Wry};

const RELOAD: &str = "reload";
const UPDATE: &str = "update";

/// Studio listens for this event and opens the update check.
const CHECK: &str = "window.dispatchEvent(new Event('studio:update'))";

pub(crate) fn install(app: &App) -> tauri::Result<()> {
    let handle = app.handle();
    let menu = Menu::default(handle)?;
    let reload = MenuItem::with_id(handle, RELOAD, "Reload", true, Some("CmdOrCtrl+R"))?;
    let update = MenuItem::with_id(handle, UPDATE, "Check for Updates...", true, None::<&str>)?;
    let name = &handle.package_info().name;
    for item in menu.items()? {
        let MenuItemKind::Submenu(submenu) = item else {
            continue;
        };
        let text = submenu.text()?;
        if text == "View" {
            submenu.insert_items(&[&reload, &PredefinedMenuItem::separator(handle)?], 0)?;
        } else if text == *name {
            rename(&submenu, name)?;
            // After About.
            submenu.insert(&update, 1)?;
        }
    }
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| {
        let Some(window) = app.get_webview_window("main") else {
            return;
        };
        let done = if event.id() == RELOAD {
            window.reload()
        } else if event.id() == UPDATE {
            window
                .show()
                .and_then(|()| window.set_focus())
                .and_then(|()| window.eval(CHECK))
        } else {
            Ok(())
        };
        if let Err(e) = done {
            eprintln!("govee-toolkit-desktop: menu: {e}");
        }
    });
    Ok(())
}

/// About, Hide and Quit take the process name. Outside a bundle, as in
/// `tauri dev`, that is the executable name, not `productName`.
fn rename(submenu: &Submenu<Wry>, name: &str) -> tauri::Result<()> {
    let Some(exe) = std::env::current_exe()?
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
    else {
        return Ok(());
    };
    for item in submenu.items()? {
        if let MenuItemKind::Predefined(entry) = item
            && let Some(verb) = entry.text()?.strip_suffix(&exe)
        {
            entry.set_text(format!("{verb}{name}"))?;
        }
    }
    Ok(())
}
