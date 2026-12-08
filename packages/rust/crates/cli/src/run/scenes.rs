use govee_toolkit::exit::{Failure, Writer};
use govee_toolkit::{Scene, scenes};
use serde_json::json;

use crate::cli::Scenes;

pub(super) async fn run(writer: Writer, action: &Scenes) -> Result<(), Failure> {
    match action {
        Scenes::Fetch { sku } => {
            let count = fetch(sku).await?;
            writer.emit(
                &json!({ "sku": sku, "scenes": count }),
                &format!("{sku}: {count} scenes stored"),
            );
        }
        Scenes::List { sku } => {
            for scene in &scenes::load(sku).map_err(from)? {
                writer.emit(&json!(scene), &line(scene));
            }
        }
    }
    Ok(())
}

#[cfg(feature = "cloud")]
async fn fetch(sku: &str) -> Result<usize, Failure> {
    Ok(scenes::fetch(sku).await.map_err(from)?.len())
}

/// The library comes from the cloud API alone.
#[cfg(not(feature = "cloud"))]
#[expect(
    clippy::unused_async,
    reason = "the same signature as the `cloud` build"
)]
async fn fetch(_sku: &str) -> Result<usize, Failure> {
    Err(Failure::unsupported(
        "this build carries no `cloud`: `govee scenes fetch` needs it. Install a build with the `cloud` feature.",
    ))
}

fn from(error: scenes::Error) -> Failure {
    Failure::from(govee_toolkit::Error::from(error))
}

/// A scene with no parameters is one the firmware stores.
fn line(scene: &Scene) -> String {
    let kind = if scene.param.is_empty() {
        "stored".to_owned()
    } else {
        format!("type {}, {} bytes", scene.scene_type, scene.param.len())
    };
    format!(
        "{:>5}  {:<24} {:<20} {kind}",
        scene.code, scene.name, scene.category
    )
}
