//! The host imports. On a target other than `wasm32`, each one answers
//! nothing, so that an effect crate builds and runs its tests natively.

#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
mod imports {
    // Each import reads and writes the memory of the guest at the offsets
    // that it receives, and takes no pointer. The guest owns each buffer that
    // it passes, for the length that it passes. That is what makes `safe fn`
    // sound here.
    #[link(wasm_import_module = "stage")]
    unsafe extern "C" {
        pub(super) safe fn events(kind: u32, len: u32, t0: f64, t1: f64, out: u32, cap: u32)
        -> u32;
        pub(super) safe fn notes(stem: u32, len: u32, t0: f64, t1: f64, out: u32, cap: u32) -> u32;
        pub(super) safe fn words(
            pattern: u32,
            len: u32,
            t0: f64,
            t1: f64,
            out: u32,
            cap: u32,
        ) -> u32;
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn events(name: u32, len: u32, t0: f64, t1: f64, out: u32, cap: u32) -> u32 {
    imports::events(name, len, t0, t1, out, cap)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn notes(name: u32, len: u32, t0: f64, t1: f64, out: u32, cap: u32) -> u32 {
    imports::notes(name, len, t0, t1, out, cap)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn words(name: u32, len: u32, t0: f64, t1: f64, out: u32, cap: u32) -> u32 {
    imports::words(name, len, t0, t1, out, cap)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn events(_: u32, _: u32, _: f64, _: f64, _: u32, _: u32) -> u32 {
    0
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn notes(_: u32, _: u32, _: f64, _: f64, _: u32, _: u32) -> u32 {
    0
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn words(_: u32, _: u32, _: f64, _: f64, _: u32, _: u32) -> u32 {
    0
}
