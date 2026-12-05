//! Where the colors sit in the scene parameters of each layout. Each reader
//! accepts only bytes that it reads to the last one: a byte it does not
//! account for could be a color in a layout it does not know.

/// Where a color sits, and how many cells take it. `cells` is 0 outside a
/// drawing.
pub(super) struct Spot {
    pub(super) at: usize,
    pub(super) cells: usize,
}

const fn spot(at: usize) -> Spot {
    Spot { at, cells: 0 }
}

/// The layer type of a drawing that carries groups of cells.
const CELLS: u8 = 3;

fn le16(bytes: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes([
        *bytes.get(at)?,
        *bytes.get(at + 1)?,
    ])))
}

/// A drawing of `docs/protocol/ble.md` 6.3, from the background on: the
/// background first, then each group in order.
pub(super) fn drawing(bytes: &[u8]) -> Option<Vec<Spot>> {
    let mut spots = vec![spot(0)];
    let layers = *bytes.get(5)?;
    let mut pos = 6;
    for _ in 0..layers {
        let end = pos + 2 + le16(bytes, pos)?;
        if end > bytes.len() || *bytes.get(pos + 2)? != CELLS {
            return None;
        }
        let data = pos + 5;
        let data_end = data + le16(bytes, pos + 3)?;
        if data_end > end {
            return None;
        }
        let groups = *bytes.get(data)?;
        let mut at = data + 1;
        for _ in 0..groups {
            let cells = usize::from(*bytes.get(at)?);
            spots.push(Spot { at: at + 1, cells });
            at += 4 + cells;
        }
        if at != data_end {
            return None;
        }
        pos = end;
    }
    (pos == bytes.len()).then_some(spots)
}

/// Library type 2: an effect count, then each effect behind its length byte.
/// The colors of an effect follow its brightness entries, and two move
/// fields of 3 and 4 bytes close it.
pub(super) fn rgbic(bytes: &[u8]) -> Option<Vec<Spot>> {
    let effects = *bytes.first()?;
    let mut spots = Vec::new();
    let mut pos = 1;
    for _ in 0..effects {
        let start = pos + 1;
        let end = start + usize::from(*bytes.get(pos)?);
        let body = bytes.get(start..end)?;
        if *body.get(1)? > 3 {
            return None;
        }
        let mode = 6 + 6 * usize::from(*body.get(5)?);
        let count = usize::from(*body.get(mode + 3)?);
        let colors = mode + 4;
        if colors + 3 * count + 7 != body.len() {
            return None;
        }
        spots.extend((0..count).map(|k| spot(start + colors + 3 * k)));
        pos = end;
    }
    (pos == bytes.len()).then_some(spots)
}

/// Library type 1. The first byte gives the layout in bits 6 to 4 and the
/// bytes of one color in bits 2 to 0: 3 for RGB, 4 and 5 add white channels,
/// which a turn keeps.
pub(super) fn rgb(bytes: &[u8]) -> Option<Vec<Spot>> {
    let config = *bytes.first()?;
    let size = usize::from(config & 0x07);
    if !(3..=5).contains(&size) {
        return None;
    }
    let entries = usize::from(*bytes.get(1)?);
    let (spots, len): (Vec<Spot>, usize) = match (config >> 4) & 0x07 {
        // The entries, then a color count and the colors.
        0 => {
            let colors = 3 + 5 * entries;
            let count = usize::from(*bytes.get(colors - 1)?);
            let spots = (0..count).map(|k| spot(colors + size * k)).collect();
            (spots, colors + size * count)
        }
        // Each entry carries its color after 5 bytes.
        1 => {
            let spots = (0..entries).map(|k| spot(2 + (5 + size) * k + 5)).collect();
            (spots, 2 + (5 + size) * entries)
        }
        _ => return None,
    };
    (len == bytes.len()).then_some(spots)
}
