#![allow(clippy::indexing_slicing)]

use super::*;

const RED: [u8; 3] = [0xFF, 0x00, 0x00];
const GREEN: [u8; 3] = [0x00, 0xFF, 0x00];
const BLUE: [u8; 3] = [0x00, 0x00, 0xFF];

/// One layer, two groups: red on cells 0 and 1, green on cell 2. The
/// background is black.
fn drawing() -> Vec<u8> {
    let mut out = vec![0x01, 0x01, 0x01, 0x64, 0x00, 0x01];
    out.extend([26, 0, 3, 12, 0]);
    out.extend([2, 2, 0xFF, 0x00, 0x00, 0, 1, 1, 0x00, 0xFF, 0x00, 2]);
    out.extend([0x32, 0x64, 0xFF, 0x00, 0x01, 0xFF, 0xFF, 0, 0, 0, 0]);
    out
}

/// Type 2: one effect, one brightness entry, then green, white and red.
fn rgbic() -> Vec<u8> {
    let mut body = vec![0x10, 0x00, 0x00, 0x05, 0x00, 0x01, 1, 2, 3, 4, 5, 6];
    body.extend([0x01, 0x32, 0x00, 3]);
    body.extend([0x00, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00]);
    body.extend([0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    let mut out = vec![1, u8::try_from(body.len()).unwrap_or_default()];
    out.extend(body);
    out
}

#[test]
fn the_palette_of_a_drawing_puts_the_color_of_the_most_cells_first_and_drops_black() {
    assert_eq!(palette(Layout::Drawing, &drawing()), Some(vec![RED, GREEN]));
}

#[test]
fn the_palette_of_a_drawing_keeps_a_vivid_background_first() {
    let mut bytes = drawing();
    bytes[..3].copy_from_slice(&BLUE);
    assert_eq!(
        palette(Layout::Drawing, &bytes),
        Some(vec![BLUE, RED, GREEN])
    );
}

#[test]
fn a_turn_of_a_drawing_changes_the_colors_and_nothing_else() {
    let mut expected = drawing();
    expected[13..16].copy_from_slice(&GREEN);
    expected[19..22].copy_from_slice(&BLUE);
    assert_eq!(turn(Layout::Drawing, &drawing(), 120), Ok(expected));
}

#[test]
fn the_palette_of_type_2_keeps_the_order_and_drops_white() {
    assert_eq!(palette(Layout::Rgbic, &rgbic()), Some(vec![GREEN, RED]));
}

#[test]
fn a_turn_of_type_2_changes_the_colors_and_keeps_white() {
    let turned = turn(Layout::Rgbic, &rgbic(), 120).unwrap_or_default();
    assert_eq!(
        turned[18..27],
        [0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0x00]
    );
    assert_eq!(turned[..18], rgbic()[..18]);
    assert_eq!(turned[27..], rgbic()[27..]);
}

#[test]
fn type_1_reads_both_layouts_and_keeps_the_white_channel() {
    // Layout 0: one entry, then two colors.
    let first = [
        0x03, 1, 9, 9, 9, 0, 0, 2, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF,
    ];
    assert_eq!(palette(Layout::Rgb, &first), Some(vec![RED, BLUE]));
    // Layout 1, RGBW: each entry carries its color and a white byte.
    let second = [0x14, 1, 9, 9, 9, 0, 0, 0xFF, 0x00, 0x00, 0x80];
    assert_eq!(
        turn(Layout::Rgb, &second, 120).unwrap_or_default()[7..],
        [0x00, 0xFF, 0x00, 0x80]
    );
}

#[test]
fn a_turn_of_zero_gives_any_bytes_back() {
    assert_eq!(turn(Layout::Rgbic, &[1, 2, 3], 0), Ok(vec![1, 2, 3]));
    assert_eq!(turn(Layout::Drawing, &drawing(), 360), Ok(drawing()));
}

#[test]
fn bytes_that_break_the_layout_have_no_palette_and_take_no_turn() {
    let mut short = drawing();
    short.pop();
    assert_eq!(palette(Layout::Drawing, &short), None);
    assert!(turn(Layout::Drawing, &short, 30).is_err());
    let mut other_layer = drawing();
    other_layer[8] = 0;
    assert_eq!(palette(Layout::Drawing, &other_layer), None);
    let mut long = rgbic();
    long.push(0);
    assert_eq!(palette(Layout::Rgbic, &long), None);
    assert_eq!(palette(Layout::Rgb, &[0x02, 0]), None);
}

#[test]
fn the_turn_of_a_color_truncates_as_the_phone_controller_does() {
    assert_eq!(turn_color([0xFB, 0x56, 0x07], 0), [0xFB, 0x56, 0x07]);
    assert_eq!(turn_color(RED, 30), [0xFF, 0x7F, 0x00]);
    assert_eq!(turn_color(RED, 330), [0xFF, 0x00, 0x7F]);
}
