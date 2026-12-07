//! Emits the bytes of a parsed frame layout.
//!
//! A missing or too-wide value is an error, never a default: the firmware
//! clamps such a value in silence and then reports success.

use super::fields::{
    bytes_arg, int_arg, mask, pad, push_int, rgb_arg, text_arg, too_long, write_len, write_span,
    zones_arg,
};
use super::groups::groups;
use super::turned::turned;
use super::{Frame, RepeatItem, Token};
use crate::codec::args::{ArgValue, Args};
use crate::codec::error::{Error, Result};

impl Frame {
    /// Emit the bytes.
    ///
    /// `args` must already be resolved and validated. See
    /// [`crate::codec::command`].
    ///
    /// # Errors
    ///
    /// [`Error::MissingArg`], [`Error::ArgType`] or [`Error::FrameWidth`] if
    /// a value is absent, of the wrong shape, or too wide for its field;
    /// [`Error::ArgSyntax`] for a `tail` of no bytes, and for turned scene
    /// parameters that break the layout of their colors;
    /// [`Error::FieldTooLong`] for a string its length prefix cannot count or
    /// a zone its mask cannot carry, and [`Error::FrameOverflow`] for a frame
    /// already past the size `<pad:...>` declares.
    pub fn build(&self, command: &str, args: &Args) -> Result<Vec<u8>> {
        let mut out: Vec<u8> = Vec::with_capacity(self.size_hint(args));
        let mut len_pos: Option<usize> = None;
        let mut payload_start: Option<usize> = None;
        let mut spans: Vec<(usize, usize, bool)> = Vec::new();
        let checksum = self.trailing_checksum();

        for token in &self.tokens {
            match token {
                Token::Literal(b) => out.push(*b),
                Token::Len16 => {
                    len_pos = Some(out.len());
                    out.extend_from_slice(&[0, 0]);
                }
                // Parsing guarantees this follows `<len:16>` when there is one,
                // so the payload the length counts starts here.
                Token::Opcode(bytes) => {
                    out.extend_from_slice(bytes);
                    payload_start = Some(out.len());
                }
                Token::Arg { name, bits } => {
                    let value = int_arg(command, args, name)?;
                    push_int(&mut out, command, name, value, *bits)?;
                }
                Token::Arg16Le { name } => {
                    let value = int_arg(command, args, name)?;
                    push_int(&mut out, command, name, value, 16)?;
                    let len = out.len();
                    if let Some(field) = out.get_mut(len - 2..) {
                        field.reverse();
                    }
                }
                Token::Text { name, prefix } => {
                    let text = text_arg(command, args, name)?.as_bytes();
                    let max = (1usize << (prefix * 8)) - 1;
                    if text.len() > max {
                        return Err(too_long(command, name, text.len(), max));
                    }
                    let len = text.len().to_be_bytes();
                    out.extend_from_slice(len.get(len.len() - prefix..).unwrap_or_default());
                    out.extend_from_slice(text);
                }
                Token::Mask { name, width } => out.extend_from_slice(&mask(
                    command,
                    zones_arg(command, args, name)?,
                    name,
                    *width,
                )?),
                Token::Bytes { name, skip } => {
                    let bytes = bytes_arg(command, args, name)?;
                    let kept = bytes.get(*skip..).ok_or_else(|| Error::ArgSyntax {
                        command: command.to_owned(),
                        arg: name.clone(),
                        expected: format!("more than {skip} bytes"),
                        got: format!("{} bytes", bytes.len()),
                    })?;
                    out.extend_from_slice(kept);
                }
                Token::Turned { param, hue, layout } => {
                    out.extend(turned(command, args, (param, hue), *layout)?);
                }
                Token::Pad(size) => pad(&mut out, command, *size, checksum.is_some())?,
                Token::Span { width, little } => {
                    spans.push((out.len(), *width, *little));
                    out.resize(out.len() + width, 0);
                }
                // Parsing pairs every end with an open span.
                Token::SpanEnd => {
                    if let Some((pos, width, little)) = spans.pop() {
                        write_span(&mut out, command, pos, width, little)?;
                    }
                }
                Token::Groups { cells, colors } => out.extend(groups(
                    command,
                    (cells, zones_arg(command, args, cells)?),
                    (colors, rgb_arg(command, args, colors)?),
                )?),
                Token::Repeat { list, count, item } => {
                    let n = usize::try_from(int_arg(command, args, count)?).unwrap_or(0);
                    let colors = rgb_arg(command, args, list)?;
                    match item {
                        RepeatItem::Rgb => {
                            for rgb in colors.iter().take(n) {
                                out.extend_from_slice(rgb);
                            }
                        }
                    }
                }
                // A checksum is validated as the last token.
                Token::Xor | Token::Sum => break,
            }
        }

        if let (Some(pos), Some(start)) = (len_pos, payload_start) {
            let len = out.len() - start;
            write_len(&mut out, pos, len);
        }
        match checksum {
            Some(Token::Xor) => out.push(out.iter().fold(0u8, |acc, b| acc ^ b)),
            Some(Token::Sum) => out.push(out.iter().fold(0u8, |acc, b| acc.wrapping_add(*b))),
            _ => {}
        }
        Ok(out)
    }
}

impl Frame {
    fn trailing_checksum(&self) -> Option<&Token> {
        self.tokens.last().filter(|t| t.is_checksum())
    }

    /// Bytes this layout emits, so one allocation is enough. `<pad:…>` sets the
    /// whole frame size on its own.
    fn size_hint(&self, args: &Args) -> usize {
        let mut size = 0usize;
        for token in &self.tokens {
            size += match token {
                Token::Literal(_) | Token::Xor | Token::Sum => 1,
                Token::Len16 | Token::Arg16Le { .. } => 2,
                Token::SpanEnd => 0,
                Token::Groups { cells, .. } => match args.get(cells) {
                    Some(ArgValue::Zones(zones)) => 1 + zones.len() * 5,
                    _ => 1,
                },
                Token::Opcode(bytes) => bytes.len(),
                Token::Arg { bits, .. } => (*bits as usize).div_ceil(8),
                Token::Mask { width, .. } | Token::Span { width, .. } => *width,
                Token::Text { name, prefix } => match args.get(name) {
                    Some(ArgValue::Text(text)) => prefix + text.len(),
                    _ => *prefix,
                },
                Token::Bytes { name, skip } => match args.get(name) {
                    Some(ArgValue::Bytes(bytes)) => bytes.len().saturating_sub(*skip),
                    _ => 0,
                },
                Token::Turned { param, .. } => match args.get(param) {
                    Some(ArgValue::Bytes(bytes)) => bytes.len(),
                    _ => 0,
                },
                Token::Pad(declared) => return *declared,
                Token::Repeat { list, item, .. } => match item {
                    RepeatItem::Rgb => match args.get(list) {
                        Some(ArgValue::Rgb(colors)) => colors.len() * 3,
                        _ => 0,
                    },
                },
            };
        }
        size
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::format_collect,
        clippy::indexing_slicing
    )]

    use super::*;
    use crate::codec::hex;

    /// The one frame in the documentation that comes from a real capture.
    #[test]
    fn arm_frame_matches_the_captured_bytes() {
        let frame = Frame::parse("arm", "BB <len:16> <op:B1> ${on} <xor>").unwrap();
        let bytes = frame.build("arm", &Args::new().int("on", 1)).unwrap();
        assert_eq!(hex(&bytes), "bb0001b1010a");
    }

    #[test]
    fn length_covers_the_payload_only() {
        let frame = Frame::parse(
            "seg",
            "BB <len:16> <op:B0> ${gradient} ${n} (${colors}:rgb)×${n} <xor>",
        )
        .unwrap();
        let args = Args::new()
            .int("gradient", 0)
            .int("n", 2)
            .rgb("colors", vec![[255, 0, 0], [0, 255, 0]]);
        let bytes = frame.build("seg", &args).unwrap();
        // len = 2 + 3 × 2 = 8, header, opcode and checksum excluded.
        assert_eq!(hex(&bytes), "bb0008b00002ff000000ff0001");
    }

    #[test]
    fn a_string_travels_behind_its_length_prefix() {
        let frame = Frame::parse("x", "${s:str8} ${t:str16}").unwrap();
        let args = Args::new().text("s", "Test").text("t", "ab");
        assert_eq!(hex(&frame.build("x", &args).unwrap()), "045465737400026162");
    }

    #[test]
    fn a_string_longer_than_its_prefix_counts_is_refused() {
        let frame = Frame::parse("x", "${s:str8}").unwrap();
        let args = Args::new().text("s", "a".repeat(256));
        assert_eq!(
            frame.build("x", &args).unwrap_err().code(),
            "field_too_long"
        );
    }

    #[test]
    fn zones_become_one_bit_each_least_significant_first() {
        let frame = Frame::parse("x", "${z:mask16}").unwrap();
        let args = Args::new().zones("z", vec![0, 1, 14]);
        assert_eq!(hex(&frame.build("x", &args).unwrap()), "0340");
    }

    /// The firmware drops a bit past its zone count in silence, and a saturated
    /// mask looks exactly like an ignored one, so the build must refuse it.
    #[test]
    fn a_zone_the_mask_cannot_carry_is_refused() {
        let frame = Frame::parse("x", "${z:mask8}").unwrap();
        let args = Args::new().zones("z", vec![8]);
        assert_eq!(frame.build("x", &args).unwrap_err().code(), "out_of_range");
    }

    /// A wider mask reaches further and agrees with a narrower one below it, so
    /// a device file widens the field without changing the bytes it already
    /// sent. See `docs/protocol/ble.md` 2.4.
    #[test]
    fn a_wider_mask_agrees_with_a_narrower_one() {
        let args = Args::new().zones("z", vec![0, 1, 14]);
        let narrow = Frame::parse("x", "${z:mask16}").unwrap();
        let wide = Frame::parse("x", "${z:mask32}").unwrap();
        assert_eq!(hex(&narrow.build("x", &args).unwrap()), "0340");
        assert_eq!(hex(&wide.build("x", &args).unwrap()), "03400000");

        let far = Args::new().zones("z", vec![31]);
        assert_eq!(hex(&wide.build("x", &far).unwrap()), "00000080");
        assert_eq!(narrow.build("x", &far).unwrap_err().code(), "out_of_range");
    }

    #[test]
    fn padding_fills_the_frame_out_to_its_declared_size() {
        let frame = Frame::parse("x", "33 01 ${on} <pad:20> <xor>").unwrap();
        let bytes = frame.build("x", &Args::new().int("on", 1)).unwrap();
        assert_eq!(bytes.len(), 20);
        assert_eq!(hex(&bytes), "3301010000000000000000000000000000000033");
    }

    #[test]
    fn sum_carries_the_low_byte_of_the_total_and_pads_nothing() {
        let frame = Frame::parse("x", "A5 02 83 ${r} ${g} ${b} <sum>").unwrap();
        let args = Args::new().int("r", 255).int("g", 0).int("b", 0);
        let bytes = frame.build("x", &args).unwrap();
        assert_eq!(bytes.len(), 7);
        assert_eq!(hex(&bytes), "a50283ff000029");
    }

    #[test]
    fn a_frame_already_past_its_declared_size_is_refused() {
        let frame = Frame::parse("x", "${b:bytes} <pad:4> <xor>").unwrap();
        let args = Args::new().bytes("b", vec![0; 8]);
        assert_eq!(
            frame.build("x", &args).unwrap_err().code(),
            "frame_overflow"
        );
    }

    #[test]
    fn a_span_counts_the_bytes_it_encloses_nested_or_not() {
        let frame = Frame::parse("x", "<span:16le> 03 <span:8> AA BB </span> </span> CC").unwrap();
        assert_eq!(
            hex(&frame.build("x", &Args::new()).unwrap()),
            "04000302aabbcc"
        );
    }

    #[test]
    fn a_span_longer_than_its_field_counts_is_refused() {
        let frame = Frame::parse("x", "<span:8> ${b:bytes} </span>").unwrap();
        let args = Args::new().bytes("b", vec![0; 256]);
        assert_eq!(
            frame.build("x", &args).unwrap_err().code(),
            "field_too_long"
        );
    }

    #[test]
    fn groups_name_each_color_once() {
        let frame = Frame::parse("x", "${cells,colors:groups}").unwrap();
        let args = Args::new()
            .zones("cells", vec![7, 2, 9])
            .rgb("colors", vec![[1, 2, 3], [4, 5, 6], [1, 2, 3]]);
        assert_eq!(
            hex(&frame.build("x", &args).unwrap()),
            "020201020307090104050602"
        );
    }

    #[test]
    fn one_color_paints_every_cell() {
        let frame = Frame::parse("x", "${cells,colors:groups}").unwrap();
        let args = Args::new()
            .zones("cells", vec![0, 1])
            .rgb("colors", vec![[9, 9, 9]]);
        assert_eq!(hex(&frame.build("x", &args).unwrap()), "01020909090001");
    }

    #[test]
    fn rejects_a_value_too_wide_for_its_field() {
        let frame = Frame::parse("x", "BB ${v}").unwrap();
        let err = frame.build("x", &Args::new().int("v", 256)).unwrap_err();
        assert_eq!(err.code(), "frame_width");
    }

    proptest::proptest! {
        /// The checksum is the XOR of everything before it, whatever the frame
        /// carries, and the length field always agrees with what follows the
        /// opcode.
        #[test]
        fn checksum_and_length_hold_for_any_zone_count(
            colors in proptest::collection::vec(proptest::array::uniform3(0u8..=255), 1..40),
            gradient in 0i64..=1,
        ) {
            let frame =
                Frame::parse(
                    "seg",
                    "BB <len:16> <op:B0> ${gradient} ${n} (${colors}:rgb)×${n} <xor>",
                )
                    .unwrap();
            let n = i64::try_from(colors.len()).unwrap();
            let args = Args::new().int("gradient", gradient).int("n", n).rgb("colors", colors.clone());
            let bytes = frame.build("seg", &args).unwrap();

            let (body, checksum) = bytes.split_at(bytes.len() - 1);
            proptest::prop_assert_eq!(
                body.iter().fold(0u8, |acc, b| acc ^ b),
                checksum[0]
            );

            let declared = u16::from_be_bytes([bytes[1], bytes[2]]);
            proptest::prop_assert_eq!(usize::from(declared), 2 + 3 * colors.len());
            proptest::prop_assert_eq!(bytes.len(), 4 + usize::from(declared) + 1);
        }
    }
}
