//! The guest SDK end to end: `tests/stage/effect` builds against
//! `govee-toolkit-stage-fx` for `wasm32-unknown-unknown`, and the host runs
//! it. Without that target the test says so and passes:
//! `rustup target add wasm32-unknown-unknown` turns it on.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::print_stderr
)]

#[path = "stage/common.rs"]
mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use govee_toolkit_server::stage::math::to_byte;
use govee_toolkit_server::stage::{EffectHost, Engine, FaultKind, Layer, Modules, Scene};
use serde_json::json;

const TARGET: &str = "wasm32-unknown-unknown";

fn build() -> Option<Vec<u8>> {
    let sysroot = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .ok()?;
    let sysroot = PathBuf::from(String::from_utf8_lossy(&sysroot.stdout).trim());
    if !sysroot.join("lib/rustlib").join(TARGET).exists() {
        eprintln!("skipped: the {TARGET} target is not installed");
        return None;
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stage/effect/Cargo.toml");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stage-effect");
    let status = Command::new(env!("CARGO"))
        .args([
            "build",
            "--quiet",
            "--release",
            "--target",
            TARGET,
            "--manifest-path",
        ])
        .arg(&manifest)
        .arg("--target-dir")
        .arg(&target)
        .status()
        .expect("cargo runs");
    assert!(status.success(), "the test effect builds");
    Some(std::fs::read(target.join(TARGET).join("release/stage_test_effect.wasm")).unwrap())
}

fn layer(effect: &str, params: &serde_json::Value) -> Layer {
    serde_json::from_value(json!({ "id": "x", "effect": effect, "fade": 0, "params": params }))
        .unwrap()
}

fn engine(modules: &Modules, layer: Layer) -> Engine {
    let mut scene: Scene = common::scene();
    scene.layers = vec![layer];
    scene.lights.clear();
    scene.master.attack = 0.0;
    Engine::new(scene, &common::room(), common::music(), modules)
}

#[test]
fn an_effect_built_with_the_sdk_runs_in_the_host() {
    let Some(wasm) = build() else { return };
    let module = EffectHost::default().load(&wasm).unwrap();
    let manifest = module.manifest();
    assert_eq!((manifest.abi, manifest.id.as_str()), (1, "sdk-test"));
    assert_eq!(manifest.effects[0].params.len(), 3);
    let mut modules = Modules::new();
    modules.insert(module);

    let mut e = engine(
        &modules,
        layer(
            "sdk-test/probe",
            &json!({ "color": "#ffffff", "level": 0.5 }),
        ),
    );
    assert!(e.faults().is_empty(), "{:?}", e.faults());
    assert_eq!(e.render(0.2).rgb(), [0; 12], "no kick yet: the alpha is 0");
    let lit = to_byte(0.5 * 0.9, 1.3);
    assert_eq!(
        e.render(0.5).rgb(),
        [lit; 12],
        "the first kick lights every pixel"
    );

    // Position 0 of the scene palette, `#ff0000` to `#0000ff`, is red.
    let mut e = engine(
        &modules,
        layer("sdk-test/probe", &json!({ "level": 0.5, "on": [[0.1, 1]] })),
    );
    e.render(0.0);
    assert_eq!(&e.render(0.1).rgb()[..3], [lit, 0, 0]);

    let e = engine(&modules, layer("sdk-test/refuse", &json!({})));
    let f = &e.faults()[0];
    assert_eq!(
        (f.kind, f.message.as_str()),
        (FaultKind::Create, "refused on purpose")
    );
}
