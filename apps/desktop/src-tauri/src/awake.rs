//! Keeps the computer awake while an Autopilot program runs.

use govee_toolkit_server::Awake;
use keepawake::KeepAwake;

/// Holds a sleep lock while the server says a program runs.
///
/// The display can sleep. Without a lock, the system can sleep and the
/// lights stop following the program.
pub async fn hold(awake: Awake) {
    let mut on = false;
    let mut _lock: Option<KeepAwake> = None;
    loop {
        on = awake.changed(on).await;
        _lock = on.then(take).flatten();
    }
}

fn take() -> Option<KeepAwake> {
    match keepawake::Builder::default()
        .idle(true)
        .sleep(true)
        .reason("An Autopilot program runs")
        .app_name("Govee Toolkit Studio")
        .app_reverse_domain("com.gvetk.studio")
        .create()
    {
        Ok(lock) => Some(lock),
        Err(e) => {
            eprintln!("govee-toolkit-desktop: keep awake: {e}");
            None
        }
    }
}
