//! The menu bar icon of macOS. A click shows the panel of Studio at `/panel`:
//! power and brightness for every light. A right click shows a menu.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use govee_toolkit_server::Welcomed;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::{Effect, EffectState, EffectsBuilder};
use tauri::{
    App, AppHandle, Manager, PhysicalPosition, Rect, Url, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

const PANEL: &str = "panel";
const OPEN: &str = "tray-open";
const QUIT: &str = "tray-quit";
const WIDTH: f64 = 300.0;
const HEIGHT: f64 = 144.0;
/// The corner radius of the menus of the menu bar. `.panel` in Studio takes
/// the same value.
const RADIUS: f64 = 12.0;

/// A click on the icon takes the focus from the panel and hides it before the
/// click arrives. A click this soon after that hide must not show it again.
const REOPEN: Duration = Duration::from_millis(300);

/// When the panel hid on a loss of focus.
struct Hidden(Mutex<Option<Instant>>);

/// Show the main window, which a close on macOS only hides.
pub(crate) fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main")
        && let Err(e) = window.show().and_then(|()| window.set_focus())
    {
        eprintln!("govee-toolkit-desktop: show: {e}");
    }
}

/// `base` is the address of the server. The panel and the icon come when
/// Studio is past its welcome: the panel reads the lights when it loads, and
/// a read before the welcome would make macOS ask for the local network.
pub(crate) fn install(app: &App, base: &Url, welcomed: Welcomed) -> tauri::Result<()> {
    app.manage(Hidden(Mutex::new(None)));
    let handle = app.handle();
    let menu = Menu::with_items(
        handle,
        &[
            &MenuItem::with_id(
                handle,
                OPEN,
                "Open Govee Toolkit Studio",
                true,
                None::<&str>,
            )?,
            &PredefinedMenuItem::separator(handle)?,
            &MenuItem::with_id(handle, QUIT, "Quit", true, None::<&str>)?,
        ],
    )?;
    let tray = TrayIconBuilder::with_id("main")
        .icon_templated(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip("Govee Toolkit Studio")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            if event.id() == OPEN {
                show_main(app);
            } else if event.id() == QUIT {
                app.exit(0);
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                rect,
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
                && let Some(panel) = tray.app_handle().get_webview_window(PANEL)
                && let Err(e) = toggle(&panel, rect)
            {
                eprintln!("govee-toolkit-desktop: panel: {e}");
            }
        })
        .build(app)?;
    tray.set_visible(false)?;
    let url = base.join("panel").map_err(tauri::Error::InvalidUrl)?;
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        welcomed.wait().await;
        if let Err(e) = panel(&handle, url).and_then(|_| tray.set_visible(true)) {
            eprintln!("govee-toolkit-desktop: tray: {e}");
        }
    });
    Ok(())
}

fn panel(app: &AppHandle, url: Url) -> tauri::Result<WebviewWindow> {
    let handle = app.clone();
    let window = WebviewWindowBuilder::new(app, PANEL, WebviewUrl::External(url))
        .title("Govee Toolkit Studio")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .decorations(false)
        // A window with no frame has square corners. The effect view gives the
        // corners. A transparent webview needs the `macos-private-api` feature.
        .transparent(true)
        // The shadow of the window draws a 1 px outline around the panel.
        .shadow(false)
        .effects(
            EffectsBuilder::new()
                .effect(Effect::Popover)
                .state(EffectState::Active)
                .radius(RADIUS)
                .build(),
        )
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        // The panel opens Studio through a link to `/open`.
        .on_navigation(move |url| {
            if url.path() != "/open" {
                return true;
            }
            show_main(&handle);
            if let Some(panel) = handle.get_webview_window(PANEL) {
                let _ = panel.hide();
            }
            false
        })
        .build()?;
    let hidden = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            if let Ok(mut at) = hidden.state::<Hidden>().0.lock() {
                *at = Some(Instant::now());
            }
            let _ = hidden.hide();
        }
    });
    Ok(window)
}

fn toggle(panel: &WebviewWindow, rect: Rect) -> tauri::Result<()> {
    if panel.is_visible()? {
        return panel.hide();
    }
    let recent = panel
        .state::<Hidden>()
        .0
        .lock()
        .ok()
        .and_then(|at| *at)
        .is_some_and(|at| at.elapsed() < REOPEN);
    if recent {
        return Ok(());
    }
    let scale = panel.scale_factor()?;
    let at = rect.position.to_physical::<f64>(scale);
    let size = rect.size.to_physical::<f64>(scale);
    let mut x = at.x + size.width / 2.0 - WIDTH * scale / 2.0;
    if let Some(screen) = panel.monitor_from_point(at.x, at.y)? {
        let right = f64::from(screen.position().x) + f64::from(screen.size().width);
        x = x.min(right - (WIDTH + 8.0) * scale);
    }
    let y = at.y + size.height;
    panel.set_position(PhysicalPosition::new(x, y))?;
    panel.show()?;
    panel.set_focus()?;
    // The panel reads the lights again each time that it shows.
    panel.eval("window.dispatchEvent(new Event('studio:panel'))")
}
