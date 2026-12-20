//! The models of `devices/listed/`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use govee_toolkit::codec::{Catalog, Error, Geometry, Mode, Role, Support, validate};

#[test]
fn every_listed_model_is_well_formed() {
    let catalog = Catalog::embedded().expect("embedded catalog");
    let problems: Vec<String> = catalog
        .listed()
        .flat_map(validate::device)
        .map(|p| p.to_string())
        .collect();
    assert!(
        problems.is_empty(),
        "listed models:\n  {}",
        problems.join("\n  ")
    );
}

fn first_of<'a>(catalog: &'a Catalog, listing: &str) -> &'a govee_toolkit::codec::Device {
    catalog
        .listed()
        .find(|device| device.listing.as_deref() == Some(listing))
        .expect("a listed model")
}

#[test]
fn a_dimmable_model_carries_power_and_brightness_and_nothing_else() {
    let catalog = Catalog::embedded().expect("embedded catalog");
    let device = first_of(&catalog, "govee-lan-dimmable");
    assert_eq!(
        device.capabilities.names().collect::<Vec<_>>(),
        ["brightness", "power"]
    );
    for mode in [Mode::Lan, Mode::Cloud] {
        for role in [Role::Power, Role::Brightness] {
            assert!(device.command_for(mode, role).is_some(), "{mode} {role:?}");
        }
        for role in [Role::Color, Role::ColorTemp] {
            assert!(device.command_for(mode, role).is_none(), "{mode} {role:?}");
        }
    }
}

#[test]
fn a_listed_model_carries_power_brightness_and_color_and_nothing_else() {
    let catalog = Catalog::embedded().expect("embedded catalog");
    let device = first_of(&catalog, "govee-lan");
    assert_eq!(device.verified.by, "");
    assert_eq!(
        device.capabilities.names().collect::<Vec<_>>(),
        ["brightness", "color", "power"]
    );
    for mode in [Mode::Lan, Mode::Cloud] {
        for role in [Role::Power, Role::Brightness, Role::Color] {
            assert!(device.command_for(mode, role).is_some(), "{mode} {role:?}");
        }
        assert!(
            device.command_for(mode, Role::ColorTemp).is_none(),
            "{mode}"
        );
        assert_eq!(device.modes.get(mode).support, Support::Unknown);
    }
    // Over `ble`, the Wi-Fi setup alone, and nobody probed it.
    assert_eq!(device.modes.get(Mode::Ble).support, Support::Unknown);
    for role in [Role::Power, Role::Brightness, Role::Color] {
        assert!(device.command_for(Mode::Ble, role).is_none(), "{role:?}");
    }
    for role in [Role::WifiMac, Role::WifiLink, Role::WifiProvision] {
        assert!(device.command_for(Mode::Ble, role).is_some(), "{role:?}");
    }
}

#[test]
fn a_listed_model_carries_the_category_of_its_source() {
    let catalog = Catalog::embedded().expect("embedded catalog");
    let device = first_of(&catalog, "govee-lan");
    assert!(catalog.category(&device.sku).is_some(), "{}", device.sku);
    assert_eq!(catalog.category("HNONE"), None);
}

#[test]
fn a_device_file_wins_over_the_listing() {
    let catalog = Catalog::embedded().expect("embedded catalog");
    let listed: Vec<&str> = catalog
        .listings()
        .iter()
        .flat_map(|listing| listing.models.iter().map(|model| model.sku.as_str()))
        .collect();
    for device in catalog.devices() {
        let keys = std::iter::once(&device.sku).chain(&device.aliases);
        for key in keys.filter(|key| listed.contains(&key.as_str())) {
            let found = catalog.device(key).unwrap();
            assert!(found.listing.is_none(), "{key} resolves to the listing");
        }
    }
}

const FAMILY: &str = "schema_version: 1\nfamily: shared\ncommands:\n  lan:\n    power:\n      \
     cmd: turn\n      role: power\n      payload: { value: \"${on}\" }\n      args:\n        \
     on: { type: int, range: [0, 1], role: \"on\" }\n";

fn listing(models: &str) -> String {
    format!(
        "schema_version: 1\nlisting: test\nsource: here\ndevice:\n  family: listed\n  \
         include: [shared]\n  capabilities:\n    power:\nmodels:\n{models}"
    )
}

const FILE: &str = "schema_version: 1\nsku: H0001\nfamily: own\nname: Own\naliases: [H0003]\n\
                    capabilities:\n  power:\n";

#[test]
fn a_model_resolves_with_its_own_sku_and_name() {
    let listing = listing("  - { sku: H0002, name: Two }\n");
    let catalog = Catalog::from_parts([], [("f.yaml", FAMILY)], [("l.yaml", listing.as_str())])
        .expect("catalog");
    let device = catalog.device("h0002").expect("a listed model resolves");
    assert_eq!(
        (device.sku.as_str(), device.name.as_str()),
        ("H0002", "Two")
    );
    assert_eq!(device.listing.as_deref(), Some("test"));
    assert_eq!(catalog.devices().count(), 0);
    assert_eq!(catalog.listed().count(), 1);
}

#[test]
fn a_sku_or_an_alias_of_a_device_file_stays_with_the_file() {
    let listing = listing("  - { sku: H0001, name: One }\n  - { sku: H0003, name: Three }\n");
    let catalog = Catalog::from_parts(
        [("H0001.yaml", FILE)],
        [("f.yaml", FAMILY)],
        [("l.yaml", listing.as_str())],
    )
    .expect("catalog");
    for sku in ["H0001", "H0003"] {
        assert!(catalog.device(sku).unwrap().listing.is_none(), "{sku}");
    }
    assert_eq!(catalog.listed().count(), 0);
}

#[test]
fn a_model_listed_twice_is_an_error() {
    let listing = listing("  - { sku: H0002, name: Two }\n  - { sku: H0002, name: Two }\n");
    let error = Catalog::from_parts([], [("f.yaml", FAMILY)], [("l.yaml", listing.as_str())])
        .expect_err("a duplicate");
    assert!(matches!(error, Error::DuplicateSku { .. }), "{error}");
}

#[test]
fn an_overlay_takes_a_listed_sku_back() {
    let listing = listing("  - { sku: H0001, name: One }\n  - { sku: H0003, name: Three }\n");
    let mut catalog = Catalog::from_parts([], [("f.yaml", FAMILY)], [("l.yaml", listing.as_str())])
        .expect("catalog");
    let replaced = catalog.overlay([("H0001.yaml", FILE)]).expect("overlay");
    assert_eq!(replaced.len(), 1);
    for sku in ["H0001", "H0003"] {
        assert!(catalog.device(sku).unwrap().listing.is_none(), "{sku}");
    }
    assert_eq!(catalog.listed().count(), 0);
}

fn draw_entry(device: &govee_toolkit::codec::Device, mode: Mode) -> &govee_toolkit::codec::Command {
    device.entry_for(mode, Role::Draw).expect("a draw entry").1
}

fn default_of(command: &govee_toolkit::codec::Command, arg: &str) -> serde_json::Value {
    let spec = serde_json::to_value(command.args.get(arg).unwrap()).unwrap();
    spec.get("default").cloned().unwrap_or_default()
}

#[test]
fn a_draw_row_bounds_the_drawing_of_its_model_alone() {
    let catalog = Catalog::embedded().expect("embedded catalog");
    let listing = catalog
        .listings()
        .iter()
        .find(|listing| listing.listing == "govee-lan")
        .unwrap();
    assert!(listing.device.command_for(Mode::Lan, Role::Draw).is_none());

    let strip = catalog.device("H6173").unwrap();
    assert_eq!(strip.listing.as_deref(), Some("govee-lan-white-2000-9000"));
    for mode in [Mode::Lan, Mode::Ble] {
        let draw = draw_entry(strip, mode);
        let cells = serde_json::to_value(draw.args.get("cells").unwrap()).unwrap();
        assert_eq!(cells.get("count"), Some(&serde_json::json!(40)), "{mode}");
        assert_eq!(default_of(draw, "effect"), 9, "{mode}");
        assert_eq!(default_of(draw, "speed"), 0, "{mode}");
        assert_eq!(strip.modes.get(mode).support, Support::Unknown);
    }
    for role in [Role::Power, Role::Brightness, Role::Color] {
        assert!(strip.command_for(Mode::Lan, role).is_some(), "{role:?}");
    }

    let grid = catalog.device("H8022").unwrap();
    assert_eq!(
        grid.measurements.extra.get("segment_grid"),
        Some(&serde_json::json!([12, 11]))
    );
    assert!(
        catalog
            .device("H1141")
            .unwrap()
            .command_for(Mode::Lan, Role::Draw)
            .is_none()
    );
}

const GRID: &str = include_str!("../../../devices/families/cells-grid.yaml");

fn with_draws(rows: &str) -> Result<Catalog, Error> {
    let listing = listing("  - { sku: H0002, name: Two }\n");
    let draws = format!("schema_version: 1\nadds: draw\nsource: here\nmodels:\n{rows}");
    Catalog::from_parts(
        [("H0001.yaml", FILE)],
        [("f.yaml", FAMILY), ("g.yaml", GRID)],
        [("l.yaml", listing.as_str()), ("d.yaml", draws.as_str())],
    )
}

#[test]
fn a_draw_row_extends_the_listing_of_its_model() {
    let catalog = with_draws(
        "  - { sku: H0002, draw: { include: cells-grid, cells: 6, grid: [3, 2] } }\n  \
                    - { sku: H0001, draw: { include: cells-grid, cells: 6 } }\n",
    )
    .expect("catalog");
    let drawn = catalog.device("H0002").unwrap();
    assert_eq!(drawn.listing.as_deref(), Some("test"));
    assert_eq!(drawn.name, "Two");
    assert!(drawn.command_for(Mode::Lan, Role::Power).is_some());
    assert!(drawn.command_for(Mode::Lan, Role::Draw).is_some());
    assert!(
        catalog
            .device("H0001")
            .unwrap()
            .command_for(Mode::Lan, Role::Draw)
            .is_none()
    );
}

#[test]
fn a_draw_row_that_does_not_apply_is_an_error() {
    for row in [
        "{ sku: H0002, draw: { include: shared, cells: 4 } }",
        "{ sku: H0002, draw: { include: cells-grid, cells: 4, grid: [3, 2] } }",
        "{ sku: H0002, draw: { include: cells-grid, cells: 4, defaults: { effect: 9 } } }",
        "{ sku: H0009, draw: { include: cells-grid, cells: 4 } }",
    ] {
        let error = with_draws(&format!("  - {row}\n")).expect_err(row);
        assert!(matches!(error, Error::ListedDraw { .. }), "{row}: {error}");
    }
    let twice = "  - { sku: H0002, draw: { include: cells-grid, cells: 4 } }\n";
    let error = with_draws(&format!("{twice}{twice}")).expect_err("a model named twice");
    assert!(matches!(error, Error::ListedDraw { .. }), "{error}");
    let error = with_draws("  - { sku: H0002, draw: { include: nothing, cells: 4 } }\n")
        .expect_err("an unknown family");
    assert!(matches!(error, Error::UnknownFamily { .. }), "{error}");
}

#[test]
fn a_listed_strip_gets_the_length_of_its_row_as_its_geometry() {
    let catalog = Catalog::embedded().expect("embedded catalog");
    let lines = catalog
        .listed()
        .filter(|device| matches!(device.geometry, Some(Geometry::Line { .. })))
        .count();
    assert!(lines > 0, "no listed model has a length");
}

#[test]
fn a_listing_refuses_a_length_that_is_not_above_zero() {
    let listing = r#"
schema_version: 1
listing: "test"
source: "test"
device:
  family: "test"
  capabilities:
    power:
  modes: {}
models:
  - { sku: "HTEST", name: "Test (0m)", length_m: 0 }
"#;
    let error =
        Catalog::from_parts([], [], [("listed/test.yaml", listing)]).expect_err("a length of zero");
    assert!(error.to_string().contains("HTEST"), "{error}");
}
