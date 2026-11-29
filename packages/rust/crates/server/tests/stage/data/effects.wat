;; A hand-written effect module for the tests of the host. It follows the
;; ABI of docs/stage.md, "Interface", without the guest SDK.
;;
;; warm paints (1, 0.5, 0.25) and cool paints (0.1, 0.4, 0.9) on every pixel.
;; spin never returns from a frame, crash traps, refuse refuses its creation,
;; and kicks paints the red channel with the count of `kick` events / 10.
(module
  (import "stage" "events" (func $events (param i32 i32 f64 f64 i32 i32) (result i32)))
  (memory (export "memory") 4)
  (global $fx (mut i32) (i32.const 0))
  (global $count (mut i32) (i32.const 0))
  (data (i32.const 0x80) "no")
  (data (i32.const 0x90) "kick")
  (data (i32.const 0x100) "{\"abi\":1,\"id\":\"test\",\"name\":\"Test effects\",\"version\":\"1.0.0\",\"effects\":[{\"id\":\"warm\",\"name\":\"Warm\",\"params\":[{\"key\":\"level\",\"type\":\"number\",\"default\":0.5,\"min\":0,\"max\":1}]},{\"id\":\"cool\",\"name\":\"Cool\",\"kinds\":[\"strip\",\"bulb\"]},{\"id\":\"spin\",\"name\":\"Spin\"},{\"id\":\"crash\",\"name\":\"Crash\"},{\"id\":\"refuse\",\"name\":\"Refuse\"},{\"id\":\"kicks\",\"name\":\"Kicks\"}]}")

  (func (export "stage_manifest") (result i64)
    (i64.or (i64.shl (i64.const 0x100) (i64.const 32)) (i64.const 347)))
  (func (export "stage_inbox") (param i32) (result i32) (i32.const 0x2000))
  (func (export "stage_error") (result i64)
    (i64.or (i64.shl (i64.const 0x80) (i64.const 32)) (i64.const 2)))
  (func (export "stage_output") (param i32) (result i32) (i32.const 0x20000))
  (func (export "stage_drop") (param i32))

  (func (export "stage_create") (param $effect i32) (param i32 i32) (param $n i32) (result i32)
    (if (i32.eq (local.get $effect) (i32.const 4)) (then (return (i32.const -3))))
    (global.set $fx (local.get $effect))
    (global.set $count (local.get $n))
    (i32.const 0))

  (func (export "stage_frame") (param i32 i32) (result i32)
    (local $i i32) (local $at i32) (local $r f32) (local $g f32) (local $b f32)
    (if (i32.eq (global.get $fx) (i32.const 2)) (then (loop $forever (br $forever))))
    (if (i32.eq (global.get $fx) (i32.const 3)) (then unreachable))
    (local.set $r (f32.const 1)) (local.set $g (f32.const 0.5)) (local.set $b (f32.const 0.25))
    (if (i32.eq (global.get $fx) (i32.const 1)) (then
      (local.set $r (f32.const 0.1)) (local.set $g (f32.const 0.4)) (local.set $b (f32.const 0.9))))
    (if (i32.eq (global.get $fx) (i32.const 5)) (then
      (local.set $r (f32.div
        (f32.convert_i32_u (call $events (i32.const 0x90) (i32.const 4)
          (f64.const -1e9) (f64.const 1e9) (i32.const 0x30000) (i32.const 16)))
        (f32.const 10)))
      (local.set $g (f32.const 0)) (local.set $b (f32.const 0))))
    (f32.store (i32.const 0x20000) (f32.const 1))
    (local.set $at (i32.const 0x20004))
    (block $done
      (loop $next
        (br_if $done (i32.ge_u (local.get $i) (global.get $count)))
        (f32.store (local.get $at) (local.get $r))
        (f32.store offset=4 (local.get $at) (local.get $g))
        (f32.store offset=8 (local.get $at) (local.get $b))
        (f32.store offset=12 (local.get $at) (f32.const 1))
        (local.set $at (i32.add (local.get $at) (i32.const 16)))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $next)))
    (i32.const 0)))
