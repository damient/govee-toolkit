# Changelog

Changes to `govee-toolkit-server`, the crate of the `govee-server` binary in
`packages/rust/crates/server`. It releases under `server-vX.Y.Z`. The policy
is [`../../../../docs/versioning.md`](../../../../docs/versioning.md).

## [Unreleased]

### Added

- `GOVEE_NO_UPDATE_CHECK` at build time turns off the update check of
  Studio. `GET /api/settings` gives it as `server.updates`.
- DreamView reads the screen of a browser for a server with no screen:
  `screen.display` `browser`, and `GET /api/dreamview/screen`, a WebSocket
  that takes the frames. A start with no browser linked fails with
  `no_device`, and the run never falls back to a display of the server.
- `GOVEE_HTTPS_PORT` at build time opens a second listener over HTTPS, with
  a self-signed certificate that the server makes and keeps in the
  configuration folder. The listener of `--listen` stays plain HTTP.
  `GET /api/settings` gives the port as `server.https`.
- `GOVEE_SHARE_URL` at build time sets the `url` of `GET /api/share`, which
  the Mobile page of Studio shows, for example `http://govee.local/`.
- An access code of 6 digits protects the server on the network:
  `GET` and `PUT /api/access`, and `POST /api/access/login`. A client on the
  network gives the code once and keeps a cookie that does not expire. A new
  code makes every cookie invalid. A client on this machine needs no code.
  Without the cookie, each route of `/api` answers 401 `access_code`, except
  `GET /api/access` and the login. After
  5 wrong codes, a client waits, 15 min at most. `server.json` keeps a hash
  of the code.
- `POST /api/basic-scenes/{id}/play` plays a basic scene in one request:
  the music step on the player of its room, then one `POST /api/apply`
  for each group of lights that take one change. It answers the player and
  one outcome per light. A press on the active scene that holds its track
  pauses or resumes the track.
- The status of Autopilot gives `player_holder` for each program that
  runs: the program that holds the player of its audio output in place of
  it, or `null`.
- DreamView: `music.mapping` at `room` runs the music effect once over the
  3D layout of the room, so that a wave crosses the room from light to
  light. `music.direction` gives the line: `width`, `depth`, `height`,
  `radius` from the center of the lights, `around` it, `auto` (the line
  that the layout of the lights suits) or `random` (another line every 32
  beats). A file without these keys keeps one effect per light.
- DreamView: three music effects change once per beat and hold between
  two beats, so that a light that takes `color` commands follows them:
  `chase`, `ping_pong` and `rotate`. In the `room` mapping, their strip
  has one zone per light of one zone, in the order of the lights along
  `music.direction`.
- DreamView: a light that streams one zone takes the timing of a light
  that takes `color` commands in the `screen` mode too: a new color twice
  a second, and a fade to it.

- DreamView: the server streams colors to the zones of the lights over
  `lan`. The `screen` mode maps a
  display on a grid of cells or on the 3D layout of a room and its
  screen, with black bar detection, saturation and smoothing. The `music`
  mode runs one of twelve effects (`pulse`, `level`, `flash`, `keys`,
  `sweep`, `bloom`, `glide`, `mosaic`, `orbit`, `sparks`, `ripple`,
  `bounce`) on the beats of an audio output or input. The analysis finds
  a beat in five frequency ranges, every 10 ms, and gives its energy. A
  quiet source such as a microphone takes a gain of up to 16. An
  effect animates each beat: `music.sensitivity` sets the step count and
  `music.speed` the waits. Each frame goes
  to each light at 30 Hz in both modes, unless the device
  file measured a lower rate for the light. A light whose device file
  records a `segment_grid`, as a lamp of stacked rings, streams one zone.
  Another light streams the
  `reactive_zones` of its device file, else the largest resolution that
  its device file measured at 10 Hz or more. The status gives this zone
  count before and during a run, and the grid, the room mapping and the
  effects paint these zones. The `gradient` default of
  the segment channel in the device file sets the gradient of the stream.
  A light with no segment channel over `lan` and a `color` command takes
  one zone, sent as a `color` command at 2 Hz at most, and gets its color
  back at the stop. A light that takes no color over `lan` shows
  `no_color` in the status.
  A light of one zone, a lamp of stacked rings or a light that takes
  `color` commands, runs one effect in music mode, whatever the effect of
  the settings: each beat fades it to the next palette color in about
  0.75 s and lifts its brightness, and with no beat the palette turns
  slowly. A stream of one zone takes the timing of a light that takes
  `color` commands: a new color twice a second, and a fade of 500 ms to
  it.
  While DreamView is off, the status lists every light that takes colors
  over `lan` in the room, so a client can pick among them with `lights`.
  The status of a light carries the error of a failed start. A `room`
  in the settings keeps the lights of one room in both modes, and is the
  room of the room mapping. The bands of the preview take a gain of
  `music.sensitivity`. `docs/dreamview.md` gives the
  contract.
- An object of a stage layout takes `"kind": "screen"` and a `facing`:
  the screen that DreamView maps. A stage holds one screen at most.
- `/api/dreamview`: the status, the settings in `dreamview.json`, start and
  stop, the displays and audio devices, the permissions of the system, and
  a WebSocket preview. `GET /api/events` sends `dreamview` at each change
  of the status, and `changed` with `dreamview`.
- While DreamView is on, it owns every light: a start stops Autopilot and
  the players of Stage, and each route that sends to a light answers 409
  with `"code": "dreamview"`. A stop puts each light back.
- A backup and a restore carry `dreamview.json`, and a reset of the devices
  removes it.
- The `capture` feature, on by default, connects DreamView to the screen
  and the sound of the computer through the `govee-capture` crate. Screen
  capture code from govee-mirror by Replica-, MIT. On macOS, the build
  needs the Xcode command line tools.
- Anonymous statistics: `/api/sts`, `/api/sts/events` and a queue in
  `stats.json` ([`stats.md`](../../../../docs/stats.md)).
- `stats` in `server.json` (on by default), `GOVEE_STATS=off` and
  `DO_NOT_TRACK=1` stop them. A debug build sends nothing.
- `DELETE /api/rooms/{id}` deletes a room with what names it: its layout,
  its Stage scenes, the basic scenes saved from it, its Autopilot programs
  and the pads of those scenes. It stops the program of the room that
  runs and unloads its scene from the player. `GET /api/rooms/{id}/links`
  gives the numbers first.
- `GET /api/devices` gives `reachable` for each device: `true` when the
  server heard from it and would send to it now. A client can leave out
  of a change a device that would hold the others behind a scan.
- Autopilot: the server runs a program on the lights of a room, by hand
  or on a schedule, also when no window of Studio is open. A program has a
  base scene, random scenes and timed scenes. A change by a user, from
  Studio, the CLI or remote access, takes only the parts that it changes
  (power, brightness, look) of its lights, and the program drives the
  rest. A load of the player by a user takes the player until its show
  ends. A light that does not answer gets the change again. A stop also stops the player when the
  program started it, for a Stage scene or the track of a basic scene.
  `docs/autopilot.md` gives the model.
- `/api/autopilot`: the switch, the programs, start, stop and a scene to
  show now, also one that the program does not play, for a length that
  the request gives. The switch is the `autopilot` key of `server.json`, off by
  default, and the programs are in `autopilot.json`. It drives the
  schedules: a start by hand runs with the switch on or off.
- `GET /api/events` sends `autopilot` at each change of its status, and
  `changed` with `autopilot`.
- `status.takeovers` of `GET /api/autopilot`: what users hold, with its
  lights, its parts and its origin. `POST /api/autopilot/release` gives one
  takeover, or all, back to the program.
- `PUT /api/autopilot/level`: the room level, the percent of each
  brightness that the program sends, in its basic scenes and its Stage
  scenes.
- Autopilot runs one program per room, and programs of different rooms run
  at the same time. A start stops the program of its room only. Of two
  programs that share a light, the later start holds it, and the light goes
  back to the other program when the later one stops. `active` of
  `GET /api/autopilot` is a list, and `status` is `{ "state", "running" }`
  with one record per program. `stop`, `play`, `release` and `level` take
  an optional `program`. An `autopilot.json` with one `active` object reads
  as a list of one.
- A room takes an optional `audio`: the id of an audio output of this
  computer. `GET /api/audio/outputs` lists the outputs. Each output has a
  player: a room with its own output plays its Stage scene at the same time
  as the others, and the rooms with no output share the player of the
  default output. There, the later program holds the player, and an older
  program shows its base scene in place of a Stage scene.
- The routes of `/api/player` take `?room=` or `?device=` to name a player,
  and the default output by default. A load of a scene goes to the player
  of its room. The state gives `device`. `GET /api/players` gives the state
  of each player.
- `PUT /api/player/holds`: the lights that leave the show of the player,
  or that keep their own brightness in it. While a program runs,
  `POST /api/apply` takes a light of the show out of it before it sends.
- `X-Studio-Origin` on `POST /api/apply` names what a change comes from,
  and the `applied` event carries it as `origin`.
- Remote access: `power`, `brightness`, `track`, `stop` and `pause` take
  an optional `room`. With no room, `stop` and `pause` reach every player,
  and `track` plays on the default output. A basic scene leaves the Stage
  scene of an Autopilot program on its other
  lights.
- A backup carries the programs, and `POST /api/reset` takes `autopilot`.
- `transition` of `POST /api/apply` takes a number of milliseconds, 0 to
  3000.
- `Options::awake` and `Awake`: a signal that is on while a program runs.
- Remote access: the server opens a WebSocket link to a relay, and a web
  page outside the LAN runs an action of Studio through it. An action is a
  basic scene, a Stage scene, a track, a stop, a pause, power or
  brightness, with one run at a time and a pause in minutes. The server
  runs only the actions that it lists. `docs/remote.md` gives the protocol.
- `GET /api/remote`, `PUT /api/remote` and `/api/remote/actions`: the link,
  its key and the actions. Only a client on this computer reads or changes
  them. No route answers the key.
- `GET /api/events` sends `remote` at each change of state of the link.
- `verified` in `GET /api/remote`: the relay accepted the studio ID and the
  key once. A refusal or a change of either clears it.
- `single` in `GET /api/remote` and `PUT /api/remote`, on by default: while
  a timed action starts or the player plays a show, the server refuses
  every action, `stop` included. An action with `single` off is not held.
- `pause` in `GET /api/remote` and `PUT /api/remote`: the minutes from the
  start of any action to the next start of any action, 0 by default. An
  action with a shorter pause, 1 minute or more, keeps its own.
- `POST /api/reset` takes `remote`: it clears the studio ID, the key and
  the actions, and closes the link.
- Transitions: `POST /api/apply` takes `transition`, and `server.json`
  takes `transition_ms`, 0 to 3000, which `GET /api/settings` and
  `PUT /api/settings` read and change. The server ramps the brightness and
  the color with one command every 50 ms, or the command gap of the light
  when it is longer. From a solid color, it ramps to the main color of a
  scene, a drawing or a paint of zones before the light takes it. It dims a
  light through a music effect and through a look after a look. During a transition, the status
  gives the target. A power off keeps the level before it, and the next
  power on comes back to it. Each change of a light, and a Stage scene,
  stops its transition.
- Remote access runs its actions with a transition.
- DreamView recovers from a fault that can pass. A capture that stops puts the
  lights to black and starts again, and a display that went away gives way
  to the main display. A stream that fails opens again, and a sleep of the
  computer restarts the capture and every stream. The server stops after 30
  seconds without a result. A black border of the screen moves by 1 % of the
  side at each new frame.
- DreamView puts the lights to black in the screen mode while the macOS
  session is locked.

### Changed

- `GET /api/backup` answers a zip: `backup.json` and the `tracks`,
  `scenes` and `effects` folders of the work folder under `work/`. The
  server writes the zip while the client reads it. `backup.json` adds
  `basic_scenes` and `pads`, so that an import gives back every file of
  the server. `POST /api/backup` takes the zip, and replaces the work
  folder with a `.import.bak` copy that `POST /api/backup/restore` puts
  back. It still takes the JSON document of an older server, which keeps
  the work folder. An import keeps the setting `work_folder` of the
  server, so that a backup moves from one machine to another.
- Every client that the server admits can use every route. Wi-Fi,
  catalog updates, statistics, the work folder, sharing, backup, reset and
  `/api/remote` answer a client from the network as they answer one on this
  machine, and no route answers 403 `local_only`.
- The `applied` event of a paint of zones gives `zones` by device ID: the
  zones of each light after the paint. A client reads them from the event
  in place of the status of each light.
- In the status of Autopilot, `scene` gives the base scene (`null`) in
  place of a Stage scene while another program holds the player.
- The DreamView preview sends nothing while the client watches no source
  and DreamView is off, and leaves out the screen when it did not change.
- Autopilot follows the `player` events to see the end of a show that a
  user started, in place of a read of the player on each tick.
- A route that only this computer can use answers a client from the
  network 403 and `"code": "local_only"`, so that a client reads the code
  and not the text: the Wi-Fi, the catalog switch, the backup, the reset,
  the sharing switch, the work folder and remote access.
- Live is now Pads: `/api/live` is `/api/pads`, the grids are in
  `pads.json`, and `GET /api/events` sends `changed` with `pads`. At the
  start, the server moves the `live.json` of an older server to
  `pads.json`. A client of `/api/live` must use the new path.
- A `stream` scene shows black for the lead-in and at the stop only when
  `POST /api/player/load` carries `"blackout": true`. Without it, the
  lead-in sends the first frame of the scene, and the stop puts each light
  back with no black. A light that is on gets no power command, and its
  brightness goes after the first frame, so that its previous look does
  not flash. With `transition_ms` above 0, the scene comes in from the look
  of each light over that time: its color, the drawing or the paint of
  zones that the server sent last, or the palette of a scene of the
  device. At the stop, each light goes back to that look over the same
  time, then takes back its state.
- The preview of a `cues` scene paints a scene of the device in the colors of
  its palette, turned by the `hue` of the cue, in equal parts along the light.
  The colors stay still: the firmware plays the animation. A scene with no
  palette, or a model with no cached scene library, stays grey.
- DreamView: the `screen` mode maps the display again only when the
  captured image or the mapping changes. Between two images, it only
  smooths the colors. The capture image goes to the engine without a copy.
- `/api/remote` refuses a client on another machine with 403 before it
  reads the body, also for a body that does not parse.

### Fixed

- Remote access and Autopilot send the scene, the music effect and the
  zones of a light of a basic scene, as Studio does. They sent its color
  or its white alone.
- `GET /api/devices/{id}/status` answers `online: false` for a light that
  left the local network. It answered 500 when the system refused the send
  with "No route to host" or "Host is down".
- A scene with music also ends when the audio output gives a final position
  some milliseconds short of the duration of the track. The player stayed
  in `playing` on the last frame, and the lights never got back their
  state.
- A scene with music ends at the end of its track. The clock of the audio
  output stopped short of the end by the delay of the output, so the player
  stayed in `playing`.
- A light of a basic scene takes `scene`, `hue`, `music` and `zones`, so a
  scene of the device, a music effect and a paint of zones play again.
- `GET /api/devices/{id}/status` and the `applied` event give
  `music_change`, the last music effect with its settings. The status gives
  `zones`, the colors of the last paint of zones. The `applied` event of a
  paint of zones carries `segment`, and a client reads the status of each
  light.

## [0.5.0] — 2026-12-08

### Added

- Carries Studio 0.5.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- The server checks for a catalog release 30 s after the start, then once a
  day, and applies a newer catalog at once. It reloads the device facts and
  the music effects and starts the SDK again: a scene that plays stops.
  `catalog_updates` in `server.json` turns the check off.
- `GET /api/catalog`, `PUT /api/catalog` and `POST /api/catalog/update`: the
  catalog in use, the switch of the daily check and a check now.
- `GET /api/settings` and `PUT /api/settings` give `server.local`: true when
  the client runs on the computer of the server.

### Changed

- The device facts and the music effects come from the catalog in use: the
  catalog release that `govee catalog update` installs, when it is newer than
  the embedded catalog.

### Fixed

- `govee-server` builds with one transport alone, with no warning.

## [0.4.0] — 2026-12-07

### Added

- Carries Studio 0.4.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- `stage`: the scene engine of Stage. It runs Luau effects in a sandbox
  ([`docs/stage.md`](../../../../docs/stage.md)). Its API is not stable.
- `/api/player` and `/api/player/ws`: the player of Stage. It plays the audio
  on this computer (feature `audio`) and streams the lights over `lan`.
- `/api/library`: the tracks, the scenes and the effect modules of the work
  folder. A deletion goes to the trash of the system.
- A Stage scene takes `duration` with no track, `mode` (`stream` or `cues`)
  and `favorite`.
- `POST /api/player/load` takes `mix` and `repeat`. `POST /api/player/lift`
  stops the scene and keeps the track.
- `/api/stages` keeps the 3D layout of each room.
  `GET /api/stages/{room}/pixels` gives its pixels.
- `/api/basic-scenes` and `/api/live` keep the basic scenes and the grids of
  Live. `active` is the same for every client.
- `GET /api/devices/{id}/scenes` lists the library scenes of a device, with
  their icons and `tones`. `POST /api/apply` takes `hue` with `scene`.
- `features.music` lists the music effects of a device with their controls.
  `POST /api/apply` takes `music`.
- The status and the `applied` event carry the last `scene`, `hue` and
  `music`.
- Wi-Fi setup: `/api/wifi`, `/api/scan/ble`, `/api/scan/lan/{id}`,
  `POST /api/ble/{endpoint}/identify` and `POST /api/provision/{endpoint}`.
- `/api/devices` and `/api/scan` give `category` and `length_m`.
- The `work_folder` setting, and `router_with_ble()`.

### Changed

- The settings of the server move from `studio.json` to `server.json`, which
  the server migrates at start. The file is `0600` when it holds a network.
- **Breaking:** `Storage` adds `work` and `trash`.
- On Linux, the `audio` feature needs the ALSA headers.

### Fixed

- `POST /api/apply` with `power`, `brightness` and `color` sets the color.
  The light dropped the third command, and the answer said `ok`.

## [0.3.0] — 2026-11-29

### Added

- Carries Studio 0.3.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- `POST /api/welcomed`: Studio sends it after its welcome. `Options` takes
  `welcomed`, a `Welcomed` that the desktop app waits for.

### Fixed

- On macOS, a scan reaches the lights after the user gives the local network
  access.

## [0.2.0] — 2026-11-28

### Added

- Carries Studio 0.2.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- `GET /api/events` streams server-sent events: `applied`, `changed`, and
  `status` for a status read with `X-Studio-Share`.
- `POST /api/apply` takes `scene` (a name or a code of the cached library),
  `draw` (one color per LED) and `segment` as `{ "colors": [...] }`.
- The status adds `features.draw` (the LED count and the grid) and `drawing`,
  the last `draw` sent.
- `/api/presets` keeps the presets of Studio in `presets.json`. A backup
  carries them, and `POST /api/reset` takes `presets`.
- `server` of `GET /api/settings` adds `desktop` (the desktop app version,
  or `null`) and `os`. `Options` takes `desktop`.

### Changed

- **Breaking:** `GET /api/devices/{id}/status` answers 200 and
  `"online": false` for a device that does not answer, in place of 502.
- **Breaking:** the server drives every light over `lan` alone.
  `GET /api/devices` leaves out an entry of `config.yaml` with no `lan`.
- An SDK error gets the HTTP status of its `code`, with `code` in the body
  (see "Errors" in the README). `identify` answers 503 in place of 502.

### Fixed

- `features.segments` gives the zone count on `lan` for the H6022 and the
  H61A0, and `segment` paints there.

## [0.1.0] — 2026-11-23

### Added

- `govee-server` serves Studio: the API under `/api` and the web UI that the
  binary carries, on `127.0.0.1:4080`. `--web <directory>` serves another copy.
- `GET /api/devices` lists the devices of `config.yaml`, and `PUT
  /api/devices` adds, renames or removes them. `GET /api/scan` scans `lan`.
- `GET /api/devices/{id}/status` reads the state of a device, its
  `brightness_range` and its `features`.
- `POST /api/devices/{id}/identify` runs `govee identify` on one device.
- `POST /api/apply` changes a list of devices in one call: power, brightness,
  color, white, zones and gradient. A level out of the bounds is an error.
- `GET` and `POST /api/share` open the server to the network. Sharing is off
  by default, and only a loopback client can switch it.
- `GET` and `PUT /api/settings` read and change the settings of Studio and its
  `favorites`, in `studio.json`. `/api/rooms` keeps the rooms in `rooms.json`.
- `/api/backup` exports and imports the files and the API key in one JSON
  file. `/api/backup/restore` undoes the last import.
- `POST /api/reset` restores the defaults. Only a loopback client can export,
  import, restore or reset.
- `serve` takes a `std::net::TcpListener` and `Options`. `Options::storage`
  and `Storage` choose the folder of the files.
- `govee-server` warns on stderr while `~/.config/govee-toolkit` is in use or
  ignored, on macOS and Windows.
