//! The music data that stays in the host: events, notes and words in a time
//! range.
//!
//! Each call asks the host once, and again with a larger buffer when the
//! answer does not fit.

use crate::abi::{EVENT_SIZE, Event, NOTE_SIZE, Note, Reader, ShortBuffer, WORD_SIZE, Word, count};
use crate::ffi;

type Import = fn(u32, u32, f64, f64, u32, u32) -> u32;

/// The offset of a buffer in the memory of the guest. On `wasm32` an address
/// fits a `u32`. On another target the imports ignore it.
fn offset(b: &[u8]) -> u32 {
    u32::try_from(b.as_ptr() as usize).unwrap_or(0)
}

fn ask<T>(
    import: Import,
    name: &str,
    t0: f64,
    t1: f64,
    size: usize,
    decode: fn(&mut Reader<'_>) -> Result<T, ShortBuffer>,
) -> Vec<T> {
    let mut cap = 64;
    loop {
        let mut buf = vec![0u8; cap * size];
        let n = import(
            offset(name.as_bytes()),
            count(name.len()),
            t0,
            t1,
            offset(&buf),
            count(cap),
        ) as usize;
        if n > cap {
            cap = n;
            continue;
        }
        buf.truncate(n * size);
        let mut r = Reader::new(&buf);
        return (0..n).map_while(|_| decode(&mut r).ok()).collect();
    }
}

/// The events of one kind in `(t0, t1]`, in time order. The host adds `beat`
/// and `bar`, and scales the strength of a `kick` by the low end.
#[must_use]
pub fn events(kind: &str, t0: f64, t1: f64) -> Vec<Event> {
    ask(ffi::events, kind, t0, t1, EVENT_SIZE, Event::decode)
}

/// The notes of one stem that sound at some time in `[t0, t1]`, by start.
#[must_use]
pub fn notes(stem: &str, t0: f64, t1: f64) -> Vec<Note> {
    ask(ffi::notes, stem, t0, t1, NOTE_SIZE, Note::decode)
}

/// The words that sound at some time in `[t0, t1]`, by start. `pattern` holds
/// `|`-separated words, each matched whole and without case. An empty
/// pattern matches every word.
#[must_use]
pub fn words(pattern: &str, t0: f64, t1: f64) -> Vec<Word> {
    ask(ffi::words, pattern, t0, t1, WORD_SIZE, Word::decode)
}
