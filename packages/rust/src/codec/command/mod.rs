//! Turns a device file entry and its arguments into something sendable.
//!
//! Nothing here knows a SKU or a command name: the device file supplies the
//! `cmd`, the `payload` template, the `frame` layout and the `reply` layout,
//! and this module only validates and substitutes.

use std::collections::{BTreeMap, BTreeSet};

use crate::codec::catalog::{ArgRole, Command, Device, Mode};
use crate::codec::cloud::Request;
use crate::codec::error::{Error, Result};
use crate::codec::reply::Layout as ReplyLayout;
use crate::codec::{Args, chunk, exchange};

mod batch;
#[cfg(test)]
mod frames_tests;
mod resolve;

pub use batch::encode_batch;
use resolve::{Frames, resolve, substitute};
pub(crate) use resolve::{packed_rgb, packed_rgb_list, placeholder};

/// A command ready to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoded {
    /// The value carried in `msg.cmd` over `lan`, the capability instance
    /// over `cloud`, empty where the wire carries no name.
    pub cmd: String,
    /// The envelope over `lan`, and the capability object over `cloud`.
    /// `None` where the mode puts the frames on the wire with nothing wrapped
    /// around them, and on a `cloud` command that only reads.
    pub message: Option<serde_json::Value>,
    /// The raw frames, in the order they go out. Empty for a command that
    /// travels in its envelope alone. A single frame also reaches `message`
    /// as base64 where the payload asks for it.
    pub frames: Vec<Vec<u8>>,
    /// The reply each frame expects, parallel to `frames`. Empty for a command
    /// that only writes, and `None` on a frame the device answers nothing to.
    pub replies: Vec<Option<ReplyLayout>>,
    /// The role each captured field carries, where `args:` marks one, so a
    /// transport reads a status without a field name reaching this crate.
    pub roles: BTreeMap<String, ArgRole>,
    /// What a `cloud` command needs beyond the body. `None` on every other
    /// mode.
    pub request: Option<Request>,
    /// The layout of a report that the device sends unasked. A read of such
    /// a command waits for the report and writes nothing. See
    /// [`Command::notice`].
    pub notice: Option<ReplyLayout>,
}

impl Encoded {
    /// The datagram payload: the envelope, serialized.
    ///
    /// # Errors
    ///
    /// [`Error::NoEnvelope`] for a command that carries none: an empty
    /// payload would reach the device as a command nobody wrote.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let message = self.message.as_ref().ok_or_else(|| Error::NoEnvelope {
            command: self.cmd.clone(),
        })?;
        serde_json::to_vec(message).map_err(|e| Error::Serialize {
            command: self.cmd.clone(),
            reason: e.to_string(),
        })
    }

    /// Every frame, in order, paired with the layout that reads its answer
    /// where the command expects one. A frame that expects none still goes
    /// out: a chunked transfer is answered once, after its last frame.
    pub fn exchanges(&self) -> impl Iterator<Item = (&[u8], Option<&ReplyLayout>)> {
        self.frames.iter().enumerate().map(|(i, frame)| {
            (
                frame.as_slice(),
                self.replies.get(i).and_then(Option::as_ref),
            )
        })
    }

    /// Whether any frame expects an answer.
    #[must_use]
    pub fn answers(&self) -> bool {
        self.replies.iter().any(Option::is_some)
    }

    /// Every frame that expects an answer, paired with the layout to read it
    /// with. Empty for a command that only writes.
    #[must_use]
    pub fn reads(&self) -> Vec<(&[u8], &ReplyLayout)> {
        self.frames
            .iter()
            .zip(&self.replies)
            .filter_map(|(frame, reply)| Some((frame.as_slice(), reply.as_ref()?)))
            .collect()
    }
}

/// Encode one command of one device.
///
/// # Errors
///
/// See [`Error`]. Out-of-range values are rejected, never clamped.
pub fn encode(device: &Device, mode: Mode, command: &str, args: &Args) -> Result<Encoded> {
    use crate::codec::catalog::Support;

    // `Unknown` is not refused here: nobody probed the mode, so "unsupported"
    // would be a claim. The command table answers instead, and an empty one
    // produces `UnknownCommand`.
    if device.modes.get(mode).support == Support::None {
        return Err(Error::ModeUnsupported {
            sku: device.sku.clone(),
            mode,
        });
    }

    let spec = device
        .commands
        .get(mode)
        .get(command)
        .ok_or_else(|| Error::UnknownCommand {
            sku: device.sku.clone(),
            mode,
            command: command.to_owned(),
        })?;

    let exchanges = exchange::exchanges(command, spec, &spec.parsed_exchanges)?;
    let chunked = match (spec.body.as_deref(), spec.chunk.as_ref()) {
        (Some(body), Some(chunk)) => Some(chunk::layout(command, body, chunk, &spec.parsed_chunk)?),
        _ => None,
    };

    let sends: Vec<&crate::codec::Frame> = match (exchanges, chunked) {
        (Some(exchanges), _) => exchanges.sends().collect(),
        (None, Some(layout)) => vec![layout.body()],
        (None, None) => Vec::new(),
    };
    // A `reply:` and a cloud `reads:` are the same claim: the device fills
    // that argument in, so the caller supplies none.
    let mut captured: BTreeSet<&str> = exchanges
        .map(|e| e.capture_names().collect())
        .unwrap_or_default();
    captured.extend(chunked.iter().flat_map(|layout| layout.capture_names()));
    captured.extend(spec.reads.iter().map(|read| read.arg.as_str()));
    let notice = spec
        .notice()
        .map(|reply| ReplyLayout::parse(command, reply))
        .transpose()?;
    captured.extend(notice.iter().flat_map(ReplyLayout::capture_names));
    let resolved = resolve(command, spec, &sends, &captured, args)?;

    let (frames, replies) = match (exchanges, chunked) {
        (Some(exchanges), _) => exchanges.build(command, &resolved)?,
        (None, Some(layout)) => layout.build(command, &resolved)?,
        (None, None) => (Vec::new(), Vec::new()),
    };

    // The validator refuses `${frame}` on chunks, and both names on exchanges.
    let single = (spec.frame.is_some() && spec.frames.is_empty())
        .then(|| frames.first().map(Vec::as_slice))
        .flatten();
    let all: &[Vec<u8>] = if spec.frames.is_empty() { &frames } else { &[] };
    let data = substitute(command, &spec.payload, &resolved, &Frames { single, all })?;

    let roles: BTreeMap<String, ArgRole> = captured
        .iter()
        .filter_map(|name| {
            let role = spec.args.get(*name)?.role()?;
            Some(((*name).to_owned(), role))
        })
        .collect();

    if mode == Mode::Cloud {
        return Ok(cloud(spec, &data, roles));
    }

    Ok(Encoded {
        cmd: spec.cmd.clone(),
        message: envelope(&spec.cmd, &data),
        frames,
        replies,
        roles,
        request: None,
        notice,
    })
}

fn envelope(cmd: &str, data: &serde_json::Value) -> Option<serde_json::Value> {
    (!cmd.is_empty()).then(|| serde_json::json!({ "msg": { "cmd": cmd, "data": data } }))
}

fn cloud(spec: &Command, value: &serde_json::Value, roles: BTreeMap<String, ArgRole>) -> Encoded {
    let capability = spec.capability.as_ref();
    Encoded {
        cmd: capability.map(|c| c.instance.clone()).unwrap_or_default(),
        message: capability.map(|c| {
            serde_json::json!({
                "capability": { "type": c.kind, "instance": c.instance, "value": value },
            })
        }),
        frames: Vec::new(),
        replies: Vec::new(),
        roles,
        request: Some(Request {
            reads: spec
                .reads
                .iter()
                .map(|read| (read.instance.clone(), read.arg.clone()))
                .collect(),
        }),
        notice: None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

    use serde_json::json;

    use crate::codec::args::{ArgValue, Args};
    use crate::codec::catalog::{ArgRole, Mode};
    use crate::codec::{Catalog, Encoded};

    /// A mode whose frames are a fixed size, with no envelope around them.
    const CHUNKED: &str = r#"
schema_version: 1
sku: HTEST
family: test
name: Test
capabilities: {}
commands:
  ble:
    provision:
      body: "${ssid:str8}"
      chunk:
        size: 16
        header: "A1 <op:11> 00 ${count} 00 <pad:20> <xor>"
        data: "A1 <op:11> ${index} ${chunk:bytes} <pad:20> <xor>"
        footer: "A1 <op:11> FF <pad:20> <xor>"
      args:
        ssid: { type: string, max_len: 32 }
"#;

    /// One entry that reads two values, neither named anywhere but here.
    const READS: &str = r#"
schema_version: 1
sku: HTEST
family: test
name: Test
capabilities: {}
commands:
  ble:
    state:
      role: status
      frames:
        - send: "AA <op:01> <pad:20> <xor>"
          reply: "AA 01 ${lit}"
        - send: "AA <op:04> <pad:20> <xor>"
          reply: "AA 04 ${level}"
      args:
        lit: { type: int, range: [0, 1], role: "on" }
        level: { type: int, range: [0, 100], role: brightness }
"#;

    /// A cloud entry that packs the one color of a list into an integer.
    const PACKED: &str = r#"
schema_version: 1
sku: HTEST
family: test
name: Test
capabilities: {}
commands:
  cloud:
    paint:
      role: segment_color_masked
      capability:
        type: "devices.capabilities.segment_color_setting"
        instance: "segmentedColorRgb"
      payload:
        segment: "${zones}"
        rgb: "${colors:rgb24}"
      args:
        zones: { type: zones, count: 15, role: zones }
        colors: { type: rgb_list, max_len: 2, role: colors }
"#;

    fn encode(source: &str, command: &str, args: &Args) -> crate::codec::Result<Encoded> {
        encode_on(source, Mode::Ble, command, args)
    }

    fn encode_on(
        source: &str,
        mode: Mode,
        command: &str,
        args: &Args,
    ) -> crate::codec::Result<Encoded> {
        let catalog = Catalog::from_sources([("HTEST.yaml", source)]).expect("the file parses");
        let device = catalog.device("HTEST").expect("the SKU resolves");
        super::encode(device, mode, command, args)
    }

    #[test]
    fn a_chunked_command_encodes_to_a_frame_per_slice_and_no_envelope() {
        let encoded = encode(CHUNKED, "provision", &Args::new().text("ssid", "Test"))
            .expect("the command encodes");

        assert_eq!(encoded.message, None);
        assert_eq!(encoded.frames.len(), 3);
        assert!(encoded.frames.iter().all(|f| f.len() == 20));
        assert_eq!(encoded.reads(), []);
        assert_eq!(encoded.to_bytes().unwrap_err().code(), "no_envelope");
    }

    #[test]
    fn a_string_past_the_cap_the_file_declares_is_refused() {
        let err = encode(
            CHUNKED,
            "provision",
            &Args::new().text("ssid", "0".repeat(33)),
        )
        .expect_err("the cap is enforced");
        assert_eq!(err.code(), "out_of_range");
    }

    #[test]
    fn a_list_of_exchanges_encodes_one_frame_and_one_layout_each() {
        let encoded = encode(READS, "state", &Args::new()).expect("the command encodes");

        assert_eq!(encoded.frames.len(), 2);
        assert_eq!(encoded.reads().len(), 2);
        assert_eq!(
            encoded.roles.get("lit").copied(),
            Some(ArgRole::On),
            "{:?}",
            encoded.roles
        );
        assert_eq!(
            encoded.roles.get("level").copied(),
            Some(ArgRole::Brightness)
        );
    }

    /// The device fills a captured field in, so the caller passes nothing for
    /// it. The file still declares it, so the reply has somewhere to land.
    #[test]
    fn a_captured_argument_is_not_one_the_caller_supplies() {
        let encoded = encode(READS, "state", &Args::new()).expect("nothing to supply");
        let reads = encoded.reads();
        let (_, layout) = reads.first().expect("the first exchange");
        let captured = layout
            .read("state", &[0xaa, 0x01, 0x01])
            .expect("it matches");
        assert_eq!(captured.get("lit"), Some(&ArgValue::Int(1)));
    }

    #[test]
    fn a_colors_list_packs_into_one_integer() {
        let args = Args::new()
            .rgb("colors", vec![[0, 255, 0]])
            .zones("zones", vec![1, 0]);
        let encoded = encode_on(PACKED, Mode::Cloud, "paint", &args).expect("the command encodes");

        let message = encoded.message.expect("a cloud entry carries a message");
        assert_eq!(message["capability"]["value"]["rgb"], 65280);
        assert_eq!(message["capability"]["value"]["segment"], json!([0, 1]));
    }

    /// The placeholder is one integer, so a second color has nowhere to go.
    #[test]
    fn a_colors_list_of_another_length_is_refused() {
        for colors in [vec![], vec![[0, 255, 0], [255, 0, 0]]] {
            let args = Args::new().rgb("colors", colors).zones("zones", vec![0]);
            let err =
                encode_on(PACKED, Mode::Cloud, "paint", &args).expect_err("only one color packs");
            assert_eq!(err.code(), "out_of_range");
        }
    }
}
