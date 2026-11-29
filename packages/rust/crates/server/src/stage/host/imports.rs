//! The host imports of module `stage`: events, notes and words in a time
//! range.

use govee_toolkit_stage_fx::abi::{
    EVENT_SIZE, Event, IMPORT_MODULE, NOTE_SIZE, Note, WORD_SIZE, Word,
};
use wasmi::{Caller, Error, Extern, Linker};

use super::HostState;

/// Reads the name, asks the music, and writes up to `cap` records at `out`.
/// Returns the full count, so that the guest can ask again with room for
/// all.
fn answer<T>(
    caller: &mut Caller<'_, HostState>,
    (name, name_len, out, cap): (u32, u32, u32, u32),
    size: usize,
    query: impl FnOnce(&crate::stage::music::Music, &str, &mut Vec<T>),
    encode: impl Fn(&T, &mut Vec<u8>),
) -> Result<u32, Error> {
    let Some(Extern::Memory(memory)) = caller.get_export("memory") else {
        return Err(Error::new("the module exports no memory"));
    };
    let text = memory
        .data(&*caller)
        .get(name as usize..name as usize + name_len as usize)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .ok_or_else(|| Error::new("the name is outside the memory"))?;
    let mut list = Vec::new();
    if let Some(music) = caller.data().music.clone() {
        query(&music, &text, &mut list);
    }
    let mut bytes = Vec::with_capacity(list.len().min(cap as usize) * size);
    for item in list.iter().take(cap as usize) {
        encode(item, &mut bytes);
    }
    memory
        .write(&mut *caller, out as usize, &bytes)
        .map_err(|_| Error::new("the output is outside the memory"))?;
    Ok(u32::try_from(list.len()).unwrap_or(u32::MAX))
}

pub(super) fn define(linker: &mut Linker<HostState>) -> Result<(), Error> {
    linker.func_wrap(
        IMPORT_MODULE,
        "events",
        |mut c: Caller<'_, HostState>, n: u32, l: u32, t0: f64, t1: f64, out: u32, cap: u32| {
            answer(
                &mut c,
                (n, l, out, cap),
                EVENT_SIZE,
                |m, k, v| m.events(k, t0, t1, v),
                Event::encode,
            )
        },
    )?;
    linker.func_wrap(
        IMPORT_MODULE,
        "notes",
        |mut c: Caller<'_, HostState>, n: u32, l: u32, t0: f64, t1: f64, out: u32, cap: u32| {
            answer(
                &mut c,
                (n, l, out, cap),
                NOTE_SIZE,
                |m, k, v| m.notes(k, t0, t1, v),
                Note::encode,
            )
        },
    )?;
    linker.func_wrap(
        IMPORT_MODULE,
        "words",
        |mut c: Caller<'_, HostState>, n: u32, l: u32, t0: f64, t1: f64, out: u32, cap: u32| {
            answer(
                &mut c,
                (n, l, out, cap),
                WORD_SIZE,
                |m, k, v| m.words(k, t0, t1, v),
                Word::encode,
            )
        },
    )?;
    Ok(())
}
