//! The scene parameters with every color turned around the hue circle:
//! `${param,hue:drawing}` and `${param,hue,scene_type:scene}`.

use super::Token;
use super::fields::{bytes_arg, int_arg};
use crate::codec::args::Args;
use crate::codec::error::{Error, Result};
use crate::codec::tone::{self, Layout};

/// Where the colors of a [`Token::Turned`] field sit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Turned {
    /// `drawing`: a drawing after its marker byte.
    Drawing,
    /// `scene`: the layout that the library type in this argument gives.
    Scene {
        /// The integer argument that holds the library type.
        scene_type: String,
    },
}

/// `param,hue:drawing` or `param,hue,scene_type:scene`.
pub(super) fn parse(names: &str, kind: &str) -> Option<Token> {
    let names: Vec<&str> = names.split(',').map(str::trim).collect();
    if names.iter().any(|n| n.is_empty()) {
        return None;
    }
    let (param, hue, layout) = match (kind, names.as_slice()) {
        ("drawing", [param, hue]) => (param, hue, Turned::Drawing),
        ("scene", [param, hue, scene_type]) => (
            param,
            hue,
            Turned::Scene {
                scene_type: (*scene_type).to_owned(),
            },
        ),
        _ => return None,
    };
    Some(Token::Turned {
        param: (*param).to_owned(),
        hue: (*hue).to_owned(),
        layout,
    })
}

/// The scene parameters of `param` with their colors turned by `hue`
/// degrees.
pub(super) fn turned(
    command: &str,
    args: &Args,
    (param, hue): (&str, &str),
    layout: &Turned,
) -> Result<Vec<u8>> {
    let bytes = bytes_arg(command, args, param)?;
    let degrees = int_arg(command, args, hue)?;
    let syntax = |arg: &str, expected: &str, got: String| Error::ArgSyntax {
        command: command.to_owned(),
        arg: arg.to_owned(),
        expected: expected.to_owned(),
        got,
    };
    let degrees = u16::try_from(degrees)
        .map_err(|_| syntax(hue, "a turn of 0 to 65535", degrees.to_string()))?;
    let (layout, kept) = match layout {
        Turned::Drawing => (
            Some(Layout::Drawing),
            bytes.get(1..).ok_or_else(|| {
                syntax(param, "more than 1 bytes", format!("{} bytes", bytes.len()))
            })?,
        ),
        Turned::Scene { scene_type } => (
            Layout::of_scene_type(int_arg(command, args, scene_type)?),
            bytes,
        ),
    };
    if degrees.is_multiple_of(360) {
        return Ok(kept.to_vec());
    }
    let layout = layout.ok_or_else(|| {
        syntax(
            hue,
            "0 for a scene type with no known layout",
            degrees.to_string(),
        )
    })?;
    tone::turn(layout, kept, degrees)
        .map_err(|expected| syntax(param, expected, format!("{} bytes", bytes.len())))
}
