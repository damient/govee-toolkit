# Autopilot

Autopilot runs a program on the lights of a room, one program per room.
The engine is a module
of `govee-server` (`crates/server/src/autopilot/`). It runs when no window
of Studio is open. The routes are in [`server.md`](server.md#routes).

## Switch

The `autopilot` key of `server.json` switches the schedules on. It is off
by default. When it is off, no schedule starts a program, and a program that
a schedule started stops. A start by hand (`POST /api/autopilot/start`) runs
with the switch on or off, and the switch does not stop it. Its record in
`active` of `autopilot.json` carries `"manual": true`. `PUT /api/autopilot`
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
- When two schedules of one room overlap, the later start wins. The
  earlier program does not come back when the later one ends.
- A start in a gap of the daylight saving time moves to the first time
  after the gap.

## Rooms

Each room runs one program at a time. The last program that starts in a
room, by hand or by a schedule, stops the one before it in that room. The
programs of the other rooms go on. `active` of `autopilot.json` lists the
programs that run, and `stops` keeps the time of the last start or stop of
each room for its schedules.

- A light can be in two rooms. Of two programs that run on it, the later
  start holds it. The other program sends it nothing, and its show leaves
  it. When the later program stops, the light goes back to the other one,
  which sends it the scene that shows. `status.running[].lent` gives these
  lights.
- A room can name an audio output (`audio` in `rooms.json`). Each output
  has its own player, so the rooms with their own output play their Stage
  scenes at the same time.
- The rooms with no output share the player of the default output. Of the
  programs on one player, the later start holds it. An older program shows
  its base scene in place of a Stage scene, and plays no track. It gets the
  player back when the later program stops.
- `status.running[].player_holder` gives the program that holds the player
  in place of this program, or `null`. While it is set, `scene` gives the
  base scene (`null`) in place of a Stage scene.

`stop`, `play`, `release` and `level` take `program`, the program to act
on. Without it, `stop` stops every program, and the others act on the one
program that runs, or get 409 when two programs run.

## Users and the program

A change by a user takes only what it changes. The program goes on with
the rest of the room. Studio, the CLI, another client and remote access
(see [`remote.md`](remote.md)) follow the same rules.

Each light of the room has 3 parts: `power`, `brightness` and `look` (the
color, the white, a scene of the device, a drawing or a music effect). Each
part belongs to the program, or to the last change by a user that set it.

- The engine reads the `applied` events of the lights of the room. Each
  event becomes a takeover: the parts that it changed, on its lights. A
  change of a light outside the room changes nothing.
- The last change wins, part by part. A later change takes the parts from
  an earlier one.
- The program sends each light only the parts that it holds. A light that a
  user switched off gets nothing.
- A release (`POST /api/autopilot/release`) gives the parts of a takeover
  back to the program, not to an earlier takeover. The engine sends those
  lights the scene that shows.
- Changes with the same source and the same `origin` make one takeover:
  the lights of a basic scene, or the steps of a slider.
- When a program starts or stops, the takeovers go away.

### The player

The program drives the player of its room: one Stage scene plays at a time
on each player.

- A load of a player by a user takes the player from the program that
  holds it, and the lights of its scene in the room of the program. The takeover ends when the show ends: the program then
  gets the player back.
- A pause, a stop or a seek of the show of the program takes the player
  until a release. The program then shows its base scene in place of its
  Stage scene.
- While the program holds the player, a user can take some lights of its
  Stage scene. `POST /api/apply` takes them out of the show before it
  sends, and waits until their streams are closed: a stream that closes
  after the change puts back the color before the show. A change of
  `brightness` alone keeps the light in the show, which sends it no
  brightness.
- The engine sends the lights that users hold to the player
  (`PUT /api/player/holds`). A light that a release gives back opens again
  into the show at once. The stop of the show does not put back a light
  that a user holds.
- A basic scene with no track leaves the Stage scene of a program. Studio
  and remote access then send the basic scene to its lights alone.

### Room level

`PUT /api/autopilot/level` sets the room level, 1 to 100 percent. The
engine scales each brightness of the program by it, and the player scales
each brightness of the show. A brightness never goes under 1. The lights
that users hold keep their own brightness. The level goes back to 100 when
a program starts or stops.

### Stops

- When a program stops, the lights keep what they show. The player stops
  when the engine started it (a Stage scene, or the track of a basic
  scene). A show that a user started goes on.
- The takeovers are in memory: after a restart of the server, the program
  shows the room again.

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
