use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::work::is_id;

/// The custom section that holds the manifest, as UTF-8 JSON. A stand-in
/// until `crates/stage` reads the manifest that the module exports.
const SECTION: &str = "govee-stage-manifest";

/// The `abi` values that this host reads.
const ABI: &[u32] = &[1];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Manifest {
    pub(crate) abi: u32,
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) effects: Vec<Effect>,
    #[serde(flatten)]
    pub(crate) rest: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Effect {
    pub(crate) id: String,
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) kinds: Vec<String>,
    #[serde(default)]
    pub(crate) params: Vec<Value>,
    #[serde(flatten)]
    pub(crate) rest: Map<String, Value>,
}

/// Reads and checks the manifest of a module.
pub(crate) fn manifest(wasm: &[u8]) -> Result<Manifest, String> {
    let text = section(wasm, SECTION)?
        .ok_or_else(|| "the module carries no manifest: build it with stage-fx".to_owned())?;
    let manifest: Manifest =
        serde_json::from_slice(text).map_err(|e| format!("the manifest is not valid: {e}"))?;
    if !ABI.contains(&manifest.abi) {
        return Err(format!(
            "the module needs the effect interface {}, which this server does not know: update govee-server",
            manifest.abi
        ));
    }
    if !is_id(&manifest.id) {
        return Err(format!("the module id `{}` is not valid", manifest.id));
    }
    if manifest.effects.is_empty() {
        return Err("the module holds no effect".to_owned());
    }
    for (i, effect) in manifest.effects.iter().enumerate() {
        if effect.id.is_empty() || effect.id.contains('/') {
            return Err(format!("the effect id `{}` is not valid", effect.id));
        }
        if manifest.effects.iter().take(i).any(|e| e.id == effect.id) {
            return Err(format!("two effects have the id `{}`", effect.id));
        }
    }
    Ok(manifest)
}

/// The payload of the first custom section `name`.
fn section<'a>(wasm: &'a [u8], name: &str) -> Result<Option<&'a [u8]>, String> {
    let not_wasm = || "the file is not a WebAssembly module".to_owned();
    let mut rest = wasm.strip_prefix(b"\0asm\x01\0\0\0").ok_or_else(not_wasm)?;
    while let Some((&id, after)) = rest.split_first() {
        let (size, after) = leb(after).ok_or_else(not_wasm)?;
        if after.len() < size {
            return Err(not_wasm());
        }
        let (payload, after) = after.split_at(size);
        rest = after;
        if id != 0 {
            continue;
        }
        let (length, payload) = leb(payload).ok_or_else(not_wasm)?;
        if payload.len() < length {
            return Err(not_wasm());
        }
        let (title, data) = payload.split_at(length);
        if title == name.as_bytes() {
            return Ok(Some(data));
        }
    }
    Ok(None)
}

/// An unsigned LEB128 of 32 bits at most.
fn leb(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let mut value: u32 = 0;
    for (i, byte) in bytes.iter().take(5).enumerate() {
        value |= u32::from(byte & 0x7f) << (7 * i);
        if byte & 0x80 == 0 {
            return Some((usize::try_from(value).ok()?, bytes.get(i + 1..)?));
        }
    }
    None
}

/// A module with no code that carries `manifest` in its section.
#[cfg(test)]
pub(crate) fn module(manifest: &str) -> Vec<u8> {
    fn leb(mut n: usize, out: &mut Vec<u8>) {
        loop {
            let byte = u8::try_from(n & 0x7f).unwrap_or(0);
            n >>= 7;
            if n == 0 {
                out.push(byte);
                return;
            }
            out.push(byte | 0x80);
        }
    }
    let mut payload = Vec::new();
    leb(SECTION.len(), &mut payload);
    payload.extend_from_slice(SECTION.as_bytes());
    payload.extend_from_slice(manifest.as_bytes());
    let mut wasm = b"\0asm\x01\0\0\0".to_vec();
    wasm.push(0);
    leb(payload.len(), &mut wasm);
    wasm.extend(payload);
    wasm
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use serde_json::json;

    use super::*;

    fn text(abi: u32, id: &str) -> String {
        json!({ "abi": abi, "id": id, "name": "P", "version": "1.0.0",
            "effects": [{ "id": "flame", "name": "Flame" }] })
        .to_string()
    }

    #[test]
    fn the_manifest_comes_from_its_section() {
        let manifest = manifest(&module(&text(1, "poc"))).unwrap();
        assert_eq!(manifest.id, "poc");
        assert_eq!(manifest.effects.len(), 1);
    }

    #[test]
    fn a_file_that_is_not_a_module_or_has_no_manifest_is_refused() {
        assert!(manifest(b"hello").is_err());
        assert!(manifest(b"\0asm\x01\0\0\0").is_err());
        assert!(manifest(&module(&text(2, "poc"))).is_err());
        assert!(manifest(&module(&text(1, "Poc"))).is_err());
        let mut cut = module(&text(1, "poc"));
        cut.truncate(20);
        assert!(manifest(&cut).is_err());
    }
}
