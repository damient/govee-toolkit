# Changelog

Changes to `govee-toolkit-stage-fx`, the guest SDK of the effects of Stage, in
`packages/rust/crates/stage-fx`. The ABI that it implements is `abi` in the
manifest, and [`docs/stage.md`](../../../../docs/stage.md), "Interface",
pins it. The policy is
[`../../../../docs/versioning.md`](../../../../docs/versioning.md).

## [Unreleased]

### Added

- The `Effect` trait and the `export!` macro: one module exports several
  effects for `wasm32-unknown-unknown`, at `abi: 1`.
- The manifest types, with the check that the host also runs:
  `Manifest`, `EffectManifest`, `ParamSpec` and its builders, `Kind`, `Band`.
- `Params` reads each parameter type of the manifest: `ColorSpec`,
  `EventSource`, `LightRef`, or a struct of the effect through `parse`.
- `Frame` (the time, the bands, the beat and bar grids, the chroma, the
  spectrum, the palette) and `Context` (the room, the layer, the music).
- `events`, `notes` and `words` ask the host for a time range.
- Colors in linear RGB: `hex`, `hsv`, `mix`, `scale`, `pitch_hue`, and
  `Gradient`, which mixes its stops in `OKLab`.
- `abi`: the binary layouts that cross the boundary, for a host in Rust.
