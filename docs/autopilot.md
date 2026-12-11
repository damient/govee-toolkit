# Autopilot

Autopilot runs a program on the lights of one room. The engine is a module
of `govee-server` (`crates/server/src/autopilot/`). It runs when no window
of Studio is open. The routes are in [`server.md`](server.md#routes).

## Switch

The `autopilot` key of `server.json` switches the schedules on. It is off
by default. When it is off, no schedule starts a program, and a program that
a schedule started stops. A start by hand (`POST /api/autopilot/start`) runs
with the switch on or off, and the switch does not stop it. `active` in
`autopilot.json` records it with `"manual": true`. `PUT /api/autopilot`
changes the key.

## Program

A program is a record of `autopilot.json`:

| Key | Value |
| --- | ----- |
| `id`, `name` | the ID that the server gives, and a name |
| `room` | the ID of a room. The program sends to the lights of that room only |
| `base` | the scene that shows when no other scene shows |
| `transition_ms` | the length of each change, 0 to 3000 |
| `random` | at most 32 random scenes |
| `timed` | at most 32 timed scenes |
| `schedules` | at most 32 schedules. With none, the program starts by hand only |

A scene is `{ "kind": "basic", "scene": "<id>" }`, a basic scene of
`basic-scenes.json`, or `{ "kind": "stage", "track", "scene" }`, a scene of
Stage with an optional track.

- A random scene has `min_s` and `max_s`, the wait before it in seconds
  (60 to 86400), a `weight` of 1 to 100, and a `duration_s` of 1 to 86400.
- A timed scene has `at_s`, the time from the start of the program (at most
  7 days), and a `duration_s`.
- A Stage scene takes no `duration_s`: it plays once, for the length that
  the library gives, and the base scene comes back after it.

## Timeline

The engine computes what shows from the start time and a seed. It does not
replay a history. After a restart of the server, the program continues at
the same point.

- The timeline is a sequence of rounds. A round ends at the end of the last
  timed scene, or after 24 h when the program has no timed scene. The
  random timers start again at each round.
- A timed scene wins over a random scene. A timed scene that starts during
  another one cuts it.
- A random scene waits a random time from `min_s` to `max_s` after the end
  of the scene before it. The weight gives its chance. The scene that
  played last does not play again, unless it is the only random scene.
- A random scene that falls in a timed scene starts after it.

## Schedule

A schedule has `days` (`mon` to `sun`), a `start` and an optional `end`, as
`HH:MM` in the local time of the server.

- An `end` at or before the `start` is on the next day.
- With no `end`, the program runs until another program starts or a user
  stops it. Its timeline loops.
- When two schedules overlap, the later start wins. The earlier program
  does not come back when the later one ends.
- A start in a gap of the daylight saving time moves to the first time
  after the gap.

Only one program runs at a time. The last program that starts, by hand or
by a schedule, stops the one before it.

## Arbitration

The engine reads the `applied` events and the requests of the player. It
adds no work to the send path of `lan`.

- A change of a light of the room, or a request of the player, from Studio,
  the CLI or another client stops the program. The `autopilot` event then
  carries `"stopped": "manual"`, and Studio shows a toast.
- A remote action (client `remote`, see [`remote.md`](remote.md)) suspends
  the program. When the player is idle and 300 s have passed since the
  last remote change, the base scene comes back until the current slot
  ends. The timeline then continues.
- A change of a light outside the room changes nothing.
- When a program stops, the lights keep what they show. The player stops
  when the engine started it (a Stage scene, or the track of a basic
  scene), unless a user change stopped the program.

`POST /api/autopilot/play` shows one scene now on the room of the program,
and the program continues after it. The scene can be one that the program
does not play. While the program runs, Studio sends each Play of the page
of the program through this route, so a test of a scene keeps the program.

## Lights that do not answer

The engine checks the state every second. A light that did not take the
last change gets it again 10 s later, until it answers. A light that does
not answer is not an error: `status.waiting` gives the lights that wait.

## Sleep

A program runs only while the computer is awake.

- The desktop app keeps the system awake while a program runs. The
  display can sleep.
- On Linux and on a Raspberry Pi, run `govee-server` as a service.

A systemd unit for a user `pi`:

```ini
# /etc/systemd/system/govee-server.service
[Unit]
Description=Govee Toolkit Studio server
Wants=network-online.target
After=network-online.target

[Service]
User=pi
ExecStart=/usr/local/bin/govee-server --listen 0.0.0.0:4080
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

Enable it with `sudo systemctl enable --now govee-server`. A Raspberry Pi
does not sleep. On a laptop with Linux, keep the lid action at `ignore` in
`/etc/systemd/logind.conf`.
