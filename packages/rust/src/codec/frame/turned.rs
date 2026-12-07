//! The scene parameters with every color turned around the hue circle:
//! `${param,hue:drawing}`, `${param,hue:rgb}` and `${param,hue:rgbic}`.

use super::Token;
use super::fields::{bytes_arg, int_arg};
use crate::codec::args::Args;
use crate::codec::error::{Error, Result};
use crate::codec::tone::{self, Layout};

/// `param,hue`, read in the layout that `kind` names.
pub(super) fn parse(names: &str, kind: &str) -> Option<Token> {
    let layout = match kind {
        "drawing" => Layout::Drawing,
        "rgb" => Layout::Rgb,
        "rgbic" => Layout::Rgbic,
        _ => return None,
    };
    let (param, hue) = names.split_once(',')?;
    let (param, hue) = (param.trim(), hue.trim());
    if param.is_empty() || hue.is_empty() || hue.contains(',') {
        return None;
    }
    Some(Token::Turned {
        param: param.to_owned(),
        hue: hue.to_owned(),
        layout,
    })
}

/// The scene parameters of `param` with their colors turned by `hue`
/// degrees.
pub(super) fn turned(
    command: &str,
    args: &Args,
    (param, hue): (&str, &str),
    layout: Layout,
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
    let kept = layout
        .colors(bytes)
        .ok_or_else(|| syntax(param, "more than 1 bytes", format!("{} bytes", bytes.len())))?;
    if degrees.is_multiple_of(360) {
        return Ok(kept.to_vec());
    }
    tone::turn(layout, kept, degrees)
        .map_err(|expected| syntax(param, expected, format!("{} bytes", bytes.len())))
}
