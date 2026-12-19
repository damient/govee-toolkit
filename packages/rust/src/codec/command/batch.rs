use super::resolve::{Frames, placeholder, substitute};
use super::{Encoded, encode, envelope};
use crate::codec::Args;
use crate::codec::catalog::{Device, Mode};
use crate::codec::error::Result;

/// Encode several commands of one device, in order.
///
/// Consecutive commands share one envelope when they carry one `payload:`
/// that names `${frames}` alone, and no frame expects an answer. A device
/// that records `measurements.frame_gap_ms` for `mode` gets one envelope per
/// command: it loses frames that share one.
///
/// # Errors
///
/// As for [`encode`].
pub fn encode_batch(
    device: &Device,
    mode: Mode,
    commands: &[(&str, &Args)],
) -> Result<Vec<Encoded>> {
    let mut batch: Vec<Run<'_>> = Vec::new();
    let apart = device.measurements.frame_gap(mode).is_some();
    for (command, args) in commands {
        let encoded = encode(device, mode, command, args)?;
        let template = (!apart)
            .then(|| shared(device, mode, command, &encoded))
            .flatten();
        if let (Some(template), Some(last)) = (template, batch.last_mut())
            && last.template == Some(template)
            && last.encoded.cmd == encoded.cmd
        {
            last.encoded.frames.extend(encoded.frames);
            last.encoded.replies.extend(encoded.replies);
            last.merged = true;
            continue;
        }
        batch.push(Run {
            command,
            template,
            encoded,
            merged: false,
        });
    }
    batch.into_iter().map(Run::finish).collect()
}

struct Run<'a> {
    command: &'a str,
    template: Option<&'a serde_json::Value>,
    encoded: Encoded,
    merged: bool,
}

impl Run<'_> {
    fn finish(mut self) -> Result<Encoded> {
        if let (true, Some(template)) = (self.merged, self.template) {
            let all = Frames {
                single: None,
                all: &self.encoded.frames,
            };
            let data = substitute(self.command, template, &Args::new(), &all)?;
            self.encoded.message = envelope(&self.encoded.cmd, &data);
        }
        Ok(self.encoded)
    }
}

fn shared<'a>(
    device: &'a Device,
    mode: Mode,
    command: &str,
    encoded: &Encoded,
) -> Option<&'a serde_json::Value> {
    if mode == Mode::Cloud || encoded.message.is_none() || encoded.answers() {
        return None;
    }
    let template = &device.commands.get(mode).get(command)?.payload;
    let mut names = Vec::new();
    placeholders(template, &mut names);
    (!names.is_empty() && names.iter().all(|name| *name == "frames")).then_some(template)
}

fn placeholders<'a>(value: &'a serde_json::Value, names: &mut Vec<&'a str>) {
    match value {
        serde_json::Value::String(s) => names.extend(placeholder(s)),
        serde_json::Value::Object(map) => map.values().for_each(|v| placeholders(v, names)),
        serde_json::Value::Array(items) => items.iter().for_each(|v| placeholders(v, names)),
        _ => {}
    }
}
