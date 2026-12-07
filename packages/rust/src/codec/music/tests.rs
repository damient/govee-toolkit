#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use super::*;

const EFFECTS: &str = "schema_version: 1\neffects:\n  spectrum: { names: { en: Spectrum } }\n";

#[test]
fn the_embedded_library_reads() {
    let music = Music::embedded().unwrap();
    assert!(!music.effects.is_empty());
}

#[test]
fn a_table_finds_its_model_in_any_case() {
    let tables = "schema_version: 1\ntables:\n  - { id: a, skus: [H1234], source: s, effects: [{ code: 3, effect: spectrum }] }\n";
    let music = Music::from_sources([("e.yaml", EFFECTS), ("t.yaml", tables)]).unwrap();
    assert_eq!(music.table("h1234").unwrap().id, "a");
    assert!(music.table("H9999").is_none());
}

#[test]
fn a_model_that_two_tables_name_gets_no_table() {
    let tables = "schema_version: 1\ntables:\n  - { id: a, skus: [H1], source: s, effects: [] }\n  - { id: b, skus: [h1], source: s, effects: [] }\n";
    let music = Music::from_sources([("e.yaml", EFFECTS), ("t.yaml", tables)]).unwrap();
    assert!(music.table("H1").is_none());
}

#[test]
fn an_unknown_effect_a_repeated_code_and_a_repeated_id_are_refused() {
    for tables in [
        "  - { id: a, skus: [H1], source: s, effects: [{ code: 1, effect: nothing }] }\n",
        "  - { id: a, skus: [H1], source: s, effects: [{ code: 1, effect: spectrum }, { code: 1, effect: spectrum }] }\n",
        "  - { id: a, skus: [H1], source: s, effects: [] }\n  - { id: a, skus: [H2], source: s, effects: [] }\n",
    ] {
        let yaml = format!("schema_version: 1\ntables:\n{tables}");
        let refused = Music::from_sources([("e.yaml", EFFECTS), ("t.yaml", yaml.as_str())]);
        assert!(matches!(refused, Err(Error::MusicTable { .. })), "{tables}");
    }
}

fn transfer<'a>(music: &'a Music, table: &str, effect: &str) -> &'a Transfer {
    let table = music.tables.iter().find(|t| t.id == table).unwrap();
    let entry = table.effects.iter().find(|e| e.effect == effect).unwrap();
    entry.transfer.as_ref().unwrap()
}

fn tail_in(
    table: &str,
    effect: &str,
    leds: Option<i64>,
    values: &[(&str, i64)],
) -> Result<Vec<u8>> {
    let music = Music::embedded().unwrap();
    let values = values
        .iter()
        .map(|(name, value)| ((*name).to_owned(), *value))
        .collect();
    transfer(&music, table, effect).tail(effect, &music.controls, leds, &values)
}

fn tail(effect: &str, leds: i64, values: &[(&str, i64)]) -> Result<Vec<u8>> {
    tail_in("h6102-1", effect, Some(leds), values)
}

#[test]
fn the_h6022_tails_need_no_led_count() {
    assert_eq!(tail_in("h6022-1", "energetic", None, &[]).unwrap(), [1, 0]);
    assert_eq!(tail_in("h6022-1", "joy", None, &[]).unwrap(), [0, 25]);
    assert_eq!(
        tail_in("h6022-1", "light_waves", None, &[("vertical", 1)]).unwrap(),
        [1, 1, 0]
    );
    assert_eq!(tail_in("h6022-1", "meteor_shower", None, &[]).unwrap(), [0]);
    assert!(tail_in("h6022-1", "meteor_shower", None, &[("horizontal", 2)]).is_err());
}

#[test]
fn the_tails_match_what_the_rope_rendered_at_42_leds() {
    // The conformance vectors of `music_effect` in
    // tests/fixtures/golden/ble/H61A0.json.
    assert_eq!(tail("separation", 42, &[]).unwrap(), [3, 0, 99]);
    assert_eq!(
        tail("joy", 42, &[]).unwrap(),
        [1, 1, 1, 25, 98, 1, 3, 6, 17]
    );
}

#[test]
fn the_tails_follow_the_controls_and_the_led_count() {
    assert_eq!(
        tail("separation", 20, &[("gradient", 1)]).unwrap(),
        [3, 1, 94]
    );
    assert_eq!(tail("fountain", 42, &[]).unwrap(), [1, 2, 5, 85]);
    assert_eq!(
        tail("fountain", 42, &[("direction", 0)]).unwrap(),
        [0, 3, 7, 85]
    );
    assert_eq!(
        tail("fountain", 20, &[("direction", 2)]).unwrap(),
        [2, 1, 6, 80]
    );
    assert_eq!(tail("piano_keys", 42, &[]).unwrap(), [0, 15, 35, 1, 7]);
    assert_eq!(tail("bloom", 42, &[("style", 1)]).unwrap(), [10, 20]);
    assert_eq!(tail("shiny", 42, &[]).unwrap(), [5, 100, 10]);
    assert_eq!(
        tail("day_and_night", 42, &[("speed", 60)]).unwrap(),
        [7, 60, 0]
    );
    assert_eq!(
        tail("joy", 42, &[("background", 0x00_80FF)]).unwrap()[..3],
        [0x00, 0x80, 0xFF]
    );
}

#[test]
fn a_value_the_effect_does_not_take_is_refused() {
    for values in [
        &[("point", 6)][..],
        &[("point", 0)],
        &[("gradient", 2)],
        &[("speed", 50)],
    ] {
        assert!(
            matches!(
                tail("separation", 42, values),
                Err(Error::MusicParam { .. })
            ),
            "{values:?}"
        );
    }
    assert!(tail("fountain", 42, &[("direction", 3)]).is_err());
}

#[test]
fn the_bounds_are_worked_out_for_the_led_count() {
    let music = Music::embedded().unwrap();
    let keys = &transfer(&music, "h6102-1", "piano_keys")
        .resolve("piano_keys", &music.controls, Some(42))
        .unwrap()[0];
    assert_eq!((keys.min, keys.max, keys.default), (9, 26, 15));
    assert!(
        transfer(&music, "h6102-1", "piano_keys")
            .resolve("piano_keys", &music.controls, None)
            .is_err()
    );
}

#[test]
fn a_transfer_that_does_not_hold_together_is_refused() {
    let controls = "schema_version: 1\ncontrols:\n  gradient: { kind: switch, names: { en: G } }\n";
    for transfer in [
        "{ colors: { range: [1, 8], default: [] }, tail: [] }",
        "{ colors: { range: [1, 1], default: [[0, 0, 0]] }, params: [{ control: nothing, default: 0 }], tail: [] }",
        "{ colors: { range: [1, 1], default: [[0, 0, 0]] }, params: [{ control: gradient, range: [0, 1], default: 0 }], tail: [] }",
        "{ colors: { range: [1, 1], default: [[0, 0, 0]] }, tail: [point] }",
    ] {
        let tables = format!(
            "schema_version: 1\ntables:\n  - {{ id: a, skus: [H1], source: s, effects: [{{ code: 1, effect: spectrum, transfer: {transfer} }}] }}\n"
        );
        let refused = Music::from_sources([
            ("c.yaml", controls),
            ("e.yaml", EFFECTS),
            ("t.yaml", tables.as_str()),
        ]);
        assert!(
            matches!(refused, Err(Error::MusicTable { .. })),
            "{transfer}"
        );
    }
}

fn formula_at(text: &str, leds: i64) -> i64 {
    let formula = Formula::parse(text).unwrap();
    formula
        .eval(&|name| (name == "leds").then_some(leds))
        .unwrap()
}

#[test]
fn the_operators_keep_their_precedence() {
    assert_eq!(formula_at("1 + 2 * 3", 0), 7);
    assert_eq!(formula_at("(1 + 2) * 3", 0), 9);
    assert_eq!(formula_at("leds * 3 / 4", 42), 31);
    assert_eq!(formula_at("-2 + leds", 3), 1);
}

#[test]
fn the_functions_and_the_comparisons_answer() {
    assert_eq!(formula_at("ceil(leds * 6, 50)", 42), 6);
    assert_eq!(formula_at("ceil(leds * 20, 50)", 42), 17);
    assert_eq!(formula_at("ceil(10, 5)", 0), 2);
    assert_eq!(formula_at("if(leds >= 30, 98, 94)", 42), 98);
    assert_eq!(formula_at("if(leds >= 30, 98, 94)", 20), 94);
    assert_eq!(formula_at("max(1, min(leds, 3))", 0), 1);
    assert_eq!(formula_at("0x010101", 0), 0x01_0101);
}

#[test]
fn a_bad_formula_is_refused() {
    for text in ["1 +", "if(1, 2)", "nothing(1)", "(1", "1 2", "1 $ 2", ""] {
        assert!(Formula::parse(text).is_err(), "{text}");
    }
    let formula = Formula::parse("1 / leds").unwrap();
    assert!(formula.eval(&|_| Some(0)).is_err());
    assert!(formula.eval(&|_| None).is_err());
}

#[test]
fn the_names_and_the_bare_name_are_found() {
    let formula = Formula::parse("if(gradient, leds, 1)").unwrap();
    assert_eq!(formula.names(), ["gradient", "leds"]);
    assert_eq!(Formula::parse("point").unwrap().bare_name(), Some("point"));
    assert_eq!(Formula::parse("point + 1").unwrap().bare_name(), None);
}
