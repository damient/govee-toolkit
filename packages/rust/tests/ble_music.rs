//! The `role: music` verb over a transport that is not a radio: what the
//! fixture's entry marks is what goes out, and nothing else. The fixture is
//! [`ble_fake`].

#![cfg(feature = "ble")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod ble_fake;

use govee_toolkit::{Music, MusicControls};

use self::ble_fake::{Fake, One, enabling_ble, govee, id};

/// The fixture's `role: music` entry, effect 3 at sensitivity 60, with the
/// colors left to the firmware.
const EFFECT_3: [u8; 20] = [
    0x33, 0x05, 0x13, 0x03, 0x3c, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x1a,
];

/// The same entry, effect 1 in fades, on a red the caller imposes.
const EFFECT_1_RED: [u8; 20] = [
    0x33, 0x05, 0x13, 0x01, 0, 0x01, 0x01, 0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xdb,
];

fn playing(effect: i64, sensitivity: i64) -> Music {
    Music {
        effect,
        sensitivity,
        soft: false,
        color: None,
    }
}

#[tokio::test]
async fn an_effect_carries_the_sensitivity_and_leaves_the_colors_to_the_firmware() {
    let ble = Fake::knowing(&id());
    let govee = govee(&ble, &enabling_ble());

    govee
        .one()
        .music(&playing(3, 60))
        .await
        .expect("the command goes out");

    assert_eq!(ble.written(), vec![EFFECT_3.to_vec()]);
}

#[tokio::test]
async fn a_color_the_caller_imposes_sets_the_switch_beside_it() {
    let ble = Fake::knowing(&id());
    let govee = govee(&ble, &enabling_ble());
    let music = Music {
        soft: true,
        color: Some([255, 0, 0]),
        ..playing(1, 0)
    };

    govee
        .one()
        .music(&music)
        .await
        .expect("the command goes out");

    assert_eq!(ble.written(), vec![EFFECT_1_RED.to_vec()]);
}

#[tokio::test]
async fn an_effect_outside_the_declared_range_is_refused_rather_than_clamped() {
    let ble = Fake::knowing(&id());
    let govee = govee(&ble, &enabling_ble());

    let error = govee
        .one()
        .music(&playing(8, 0))
        .await
        .expect_err("8 is outside the declared range");

    assert_eq!(error.code(), "out_of_range");
    assert!(ble.written().is_empty(), "{:?}", ble.written());
}

/// A configuration that names the rope, whose embedded file declares
/// `role: music_transfer` and a table in `devices/music/`.
fn enabling_rope() -> String {
    format!(
        "defaults:\n  modes: [ble]\ndevices:\n  \"{}\":\n    sku: \"H61A0\"\n",
        ble_fake::MAC
    )
}

#[tokio::test]
async fn an_effect_with_a_transfer_sends_the_colors_and_the_tail_then_plays_it() {
    let ble = Fake::knowing(&id());
    let govee = govee(&ble, &enabling_rope());

    govee
        .one()
        .music_with(&playing(50, 99), &MusicControls::default())
        .await
        .expect("the transfer goes out");

    // The frames of the `music_effect` vector of effect 50 in
    // tests/fixtures/golden/ble/H61A0.json, which the unit rendered.
    let expected: Vec<Vec<u8>> = [
        "a3000102413207ff0000ff7f00ffff0000ff0054",
        "a3ff0000ff00ffff8b00ff0300630000000000b7",
        "3305133263000000000000000000000000000074",
    ]
    .iter()
    .map(|hex| {
        (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
            .collect()
    })
    .collect();
    assert_eq!(ble.written(), expected);
}

#[tokio::test]
async fn a_control_the_effect_does_not_take_is_refused_before_a_frame_goes_out() {
    let ble = Fake::knowing(&id());
    let govee = govee(&ble, &enabling_rope());
    let mut controls = MusicControls::default();
    controls.values.insert("point".to_owned(), 9);

    let error = govee
        .one()
        .music_with(&playing(50, 99), &controls)
        .await
        .expect_err("9 is outside the separation points");

    assert_eq!(error.code(), "music_param");
    controls.values.clear();
    controls.colors = vec![[0, 0, 0]; 9];
    let error = govee
        .one()
        .music_with(&playing(50, 99), &controls)
        .await
        .expect_err("9 colors is past the bound of 8");
    assert_eq!(error.code(), "music_param");
    assert!(ble.written().is_empty(), "{:?}", ble.written());
}

#[tokio::test]
async fn an_effect_with_no_transfer_goes_out_as_music_and_takes_no_controls() {
    let ble = Fake::knowing(&id());
    let govee = govee(&ble, &enabling_ble());

    govee
        .one()
        .music_with(&playing(3, 60), &MusicControls::default())
        .await
        .expect("the command goes out");
    assert_eq!(ble.written(), vec![EFFECT_3.to_vec()]);

    let controls = MusicControls {
        colors: vec![[255, 0, 0]],
        ..MusicControls::default()
    };
    let error = govee
        .one()
        .music_with(&playing(3, 60), &controls)
        .await
        .expect_err("a frame effect takes no controls");
    assert_eq!(error.code(), "music_param");
}
