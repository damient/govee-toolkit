#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

use crate::codec::catalog::Mode;
use crate::codec::{Args, Catalog, validate};

fn catalog(commands: &str) -> Catalog {
    let source = format!(
        "schema_version: 1\nsku: HTEST\nfamily: test\nname: Test\n\
         capabilities: {{}}\ncommands:\n  lan:\n{commands}"
    );
    Catalog::from_sources([("HTEST.yaml", source.as_str())]).expect("the device file parses")
}

const CHUNKED: &str = "    upload:\n      cmd: ptReal\n\
     \n      payload: { command: \"${frames}\" }\n\
     \n      body: \"${b:bytes}\"\n      chunk:\n        size: 17\n\
     \n        header: \"A3 00 ${total} <pad:20> <xor>\"\n\
     \n        data: \"A3 ${index} ${chunk:bytes} <pad:20> <xor>\"\n\
     \n        footer: \"A3 FF <pad:20> <xor>\"\n      args:\n\
     \n        b: { type: bytes, max_len: 64 }\n";

#[test]
fn a_chunked_body_reaches_the_envelope_as_one_string_per_frame() {
    let catalog = catalog(CHUNKED);
    let device = catalog.device("HTEST").expect("the SKU resolves");
    assert_eq!(validate::device(device), []);

    let args = Args::new().bytes("b", vec![7; 20]);
    let encoded = super::encode(device, Mode::Lan, "upload", &args).expect("it encodes");
    let carried = encoded.message.expect("an envelope")["msg"]["data"]["command"].clone();
    let expected: Vec<String> = encoded.frames.iter().map(|f| BASE64.encode(f)).collect();

    assert_eq!(encoded.frames.len(), 4);
    assert_eq!(carried, serde_json::json!(expected));
}

#[test]
fn one_frame_reaches_the_envelope_as_a_list_of_one() {
    let catalog = catalog(
        "    paint:\n      cmd: ptReal\n\
         \n      payload: { command: \"${frames}\" }\n\
         \n      frame: \"33 05 ${v} <pad:20> <xor>\"\n      args:\n\
         \n        v: { type: int, range: [0, 255] }\n",
    );
    let device = catalog.device("HTEST").expect("the SKU resolves");
    assert_eq!(validate::device(device), []);

    let encoded =
        super::encode(device, Mode::Lan, "paint", &Args::new().int("v", 1)).expect("it encodes");
    let carried = &encoded.message.expect("an envelope")["msg"]["data"]["command"];
    assert_eq!(
        carried,
        &serde_json::json!([BASE64.encode(&encoded.frames[0])])
    );
}

#[test]
fn a_body_the_envelope_never_carries_is_refused() {
    let catalog = catalog(&CHUNKED.replace("\"${frames}\"", "1"));
    let device = catalog.device("HTEST").expect("the SKU resolves");
    let problems = validate::device(device);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].message.contains("`${frames}`"));
}

#[test]
fn a_list_of_exchanges_has_no_frames_to_carry() {
    let catalog = catalog(
        "    state:\n      cmd: ptReal\n\
         \n      payload: { command: \"${frames}\" }\n      frames:\n\
         \n        - send: \"AA 01 <pad:20> <xor>\"\n          reply: \"AA 01 ${lit}\"\n\
         \n      args:\n        lit: { type: int, range: [0, 1] }\n",
    );
    let device = catalog.device("HTEST").expect("the SKU resolves");
    let problems = validate::device(device);
    assert!(
        problems
            .iter()
            .any(|p| p.message.contains("neither a `frame:` nor a `body:`")),
        "{problems:?}"
    );
}

const TWO: &str = "    first:\n      cmd: ptReal\n\
     \n      payload: { command: \"${frames}\" }\n\
     \n      frame: \"33 A3 ${v} <pad:20> <xor>\"\n      args:\n\
     \n        v: { type: int, range: [0, 1] }\n\
     \n    second:\n      cmd: ptReal\n\
     \n      payload: { command: \"${frames}\" }\n\
     \n      frame: \"33 05 ${v} <pad:20> <xor>\"\n      args:\n\
     \n        v: { type: int, range: [0, 255] }\n\
     \n    named:\n      cmd: ptReal\n\
     \n      payload: { command: \"${frames}\", v: \"${v}\" }\n\
     \n      frame: \"33 06 ${v} <pad:20> <xor>\"\n      args:\n\
     \n        v: { type: int, range: [0, 255] }\n";

#[test]
fn commands_that_share_an_envelope_go_out_in_one() {
    let catalog = catalog(TWO);
    let device = catalog.device("HTEST").expect("the SKU resolves");
    assert_eq!(validate::device(device), []);

    let one = Args::new().int("v", 1);
    let two = Args::new().int("v", 2);
    let batch = super::encode_batch(
        device,
        Mode::Lan,
        &[("first", &one), ("second", &one), ("second", &two)],
    )
    .expect("it encodes");

    assert_eq!(batch.len(), 1);
    assert_eq!(batch[0].frames.len(), 3);
    let carried = &batch[0].message.as_ref().expect("an envelope")["msg"]["data"]["command"];
    let expected: Vec<String> = batch[0].frames.iter().map(|f| BASE64.encode(f)).collect();
    assert_eq!(carried, &serde_json::json!(expected));
}

#[test]
fn a_payload_that_names_an_argument_keeps_its_envelope() {
    let catalog = catalog(TWO);
    let device = catalog.device("HTEST").expect("the SKU resolves");

    let one = Args::new().int("v", 1);
    let batch = super::encode_batch(
        device,
        Mode::Lan,
        &[("first", &one), ("named", &one), ("named", &one)],
    )
    .expect("it encodes");

    assert_eq!(batch.len(), 3);
}

#[test]
fn a_recorded_frame_gap_keeps_each_command_in_its_own_envelope() {
    let catalog = catalog(&format!(
        "{TWO}measurements:\n  frame_gap_ms: {{ lan: 50 }}\n"
    ));
    let device = catalog.device("HTEST").expect("the SKU resolves");

    let one = Args::new().int("v", 1);
    let batch = super::encode_batch(
        device,
        Mode::Lan,
        &[("first", &one), ("second", &one), ("second", &one)],
    )
    .expect("it encodes");

    assert_eq!(batch.len(), 3);
    assert!(batch.iter().all(|encoded| encoded.frames.len() == 1));
}
