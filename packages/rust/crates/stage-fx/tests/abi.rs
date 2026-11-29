//! The layouts of the ABI and the manifest check.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use govee_toolkit_stage_fx::abi::{
    self, Bands, EVENT_SIZE, FRAME_HEADER, FrameState, Grid, NOTE_SIZE, PIXEL_SIZE, PaletteState,
    Reader, WORD_SIZE,
};
use govee_toolkit_stage_fx::export::build_manifest;
use govee_toolkit_stage_fx::{
    Band, Context, Effect, EffectManifest, Event, Frame, Kind, Manifest, Note, ParamSpec, Params,
    Pixel, Rgb, Word,
};

#[test]
fn records_have_their_sizes_and_round_trip() {
    let p = Pixel {
        pos: [1.0, 2.0, 3.0],
        u: 0.25,
        h: 0.5,
        angle: 1.5,
        ring: 2,
        col: 7,
        kind: Kind::Lamp,
        light: 3,
        seed: 41,
    };
    let mut b = Vec::new();
    p.encode(&mut b);
    assert_eq!(b.len(), PIXEL_SIZE);
    assert_eq!(&b[32..36], 1u32.to_le_bytes(), "kind sits at byte 32");
    assert_eq!(Pixel::decode(&b), Ok(p));

    let mut b = Vec::new();
    Event {
        t: 1.5,
        strength: 0.5,
        index: 9,
    }
    .encode(&mut b);
    assert_eq!(b.len(), EVENT_SIZE);
    Note {
        t0: 1.0,
        t1: 2.0,
        midi: 40.0,
        amplitude: 0.5,
    }
    .encode(&mut b);
    assert_eq!(b.len(), EVENT_SIZE + NOTE_SIZE);
    Word {
        t0: 1.0,
        t1: 1.2,
        end: 1.3,
        p: 0.9,
        index: 4,
    }
    .encode(&mut b);
    assert_eq!(b.len(), EVENT_SIZE + NOTE_SIZE + WORD_SIZE);
    let mut r = Reader::new(&b);
    assert_eq!(Event::decode(&mut r).unwrap().index, 9);
    assert_eq!(Note::decode(&mut r).unwrap().midi, 40.0);
    assert_eq!(Word::decode(&mut r).unwrap().index, 4);
    assert!(Event::decode(&mut r).is_err());
}

#[test]
fn frame_state_round_trips() {
    let s = FrameState {
        t: 12.5,
        dt: 1.0 / 30.0,
        period: 0.5,
        tempo: 120.0,
        bands: Bands([0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]),
        beat: Grid {
            index: 24,
            phase: 0.25,
            total: 24.25,
        },
        bar: Grid {
            index: -1,
            phase: 0.5,
            total: -0.5,
        },
        chroma: [0.5; 12],
        spectrum: vec![0.1, 0.9, 0.3],
        palette: PaletteState {
            current: vec![[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            previous: vec![[0.0, 1.0, 0.0]],
            mix: 0.25,
        },
    };
    let mut b = Vec::new();
    s.encode(&mut b);
    assert_eq!(b.len(), s.size());
    assert_eq!(b.len(), FRAME_HEADER + 12 * 3 + 4 * 3);
    assert_eq!(
        &b[136..140],
        1u32.to_le_bytes(),
        "the previous stop count sits at byte 136"
    );
    let mut back = FrameState::default();
    back.decode_into(&b).unwrap();
    assert_eq!(back, s);
    assert_eq!(back.bands.get(Band::Centroid), 0.7);
    assert!(back.decode_into(&b[..b.len() - 1]).is_err());
    assert_eq!(abi::unpack(abi::pack(0x1234, 99)), (0x1234, 99));
}

struct Solid;

impl Effect for Solid {
    fn manifest() -> EffectManifest {
        EffectManifest::new("solid", "Solid").param(ParamSpec::band("by", Band::Bass))
    }

    fn create(_: &Params, _: &Context, _: &[Pixel]) -> Result<Self, String> {
        Ok(Self)
    }

    fn pixel(&mut self, _: &Pixel, f: &Frame<'_>, _: &Context) -> Option<Rgb> {
        Some(f.pal(0.0))
    }
}

#[test]
fn the_manifest_checks_itself() {
    let info = govee_toolkit_stage_fx::export::ModuleInfo {
        id: "demo",
        name: "Demo",
        version: "1.0.0",
    };
    let m = build_manifest(&info, &[govee_toolkit_stage_fx::export::entry::<Solid>()]);
    assert_eq!(m.abi, 1);
    assert_eq!(m.check(), Ok(()));
    let json = serde_json::to_value(&m).unwrap();
    assert_eq!(json["effects"][0]["params"][0]["type"], "band");
    let back: Manifest = serde_json::from_value(json).unwrap();
    assert_eq!(back, m);

    let broken = |f: fn(&mut Manifest)| {
        let mut x = m.clone();
        f(&mut x);
        x.check().is_err()
    };
    assert!(broken(|x| x.abi = 2));
    assert!(broken(|x| x.id = "Demo".to_owned()));
    assert!(broken(|x| x.effects.clear()));
    assert!(broken(|x| x.effects.push(x.effects[0].clone())));
    assert!(broken(|x| x.effects[0].params[0].default = "treble".into()));
    assert!(broken(|x| x.effects[0]
        .params
        .push(ParamSpec::number("by", 0.0))));
    assert!(broken(|x| x.effects[0]
        .params
        .push(ParamSpec::number("n", 0.0).range(1.0, 0.0))));
}
