# Studio server

`govee-server` is the local HTTP server of Studio. This page is its
reference: how to run it from the repository, the files that it keeps, its
routes and its errors. The
[README](../packages/rust/crates/server/README.md) gives the install.

## Run from the repository

`build.rs` compiles `apps/studio/dist` into the binary. Build the UI
first, or the binary serves the API alone:

```sh
npm --prefix apps/studio install
npm --prefix apps/studio run build
cargo run -p govee-toolkit-server
```

`--web <directory>` serves the UI from a directory and not from the binary.
`npm --prefix apps/studio run serve` uses it on `dist/`, so a rebuild of
the UI shows on a reload.

`--listen` sets the address. The default is `127.0.0.1:4080`, the loopback
alone. Two ways open Studio to a phone or a tablet:

- The Mobile page of Studio, or `POST /api/share`, adds a listener on the
  network address of this machine, on the same port when it is free.
  Sharing is off by default. The server keeps the switch and shares again
  at its next start. When the network is not up yet, as at boot, it tries
  again every 5 s. When sharing stops, the server refuses the network
  again.
- `--listen 0.0.0.0:4080` opens the server to the network for as long as it
  runs.

### Access code

Without an access code, a device that reaches the server can control the
lights. The last step of the setup in Studio, or `PUT /api/access`, sets a
code of 6 digits:

- A client on the network gives the code once, in `POST /api/access/login`.
  The server answers the cookie `studio_access`, which the client keeps. Each
  `GET /api/access` sends the cookie again, so it does not expire.
- A new code makes every cookie invalid.
- A client on this machine, and a request of remote access, need no code.
- Without the cookie, each route of `/api` answers 401 and
  `{ "error", "code": "access_code" }`, except `GET /api/access` and
  `POST /api/access/login`. The files of the web UI need no cookie.
- To change or remove the code, a client on the network must hold the
  cookie of the code in force.
- After 5 wrong codes, a client waits 30 s, then twice as long after each
  new wrong code, 15 min at most.

`server.json` keeps a hash of the code, and a backup carries it.

### Build without the update check

Studio asks GitHub once a day for a newer release, and Settings has a
button that asks now. To build a server that never asks, set
`GOVEE_NO_UPDATE_CHECK` when you build it:

```sh
GOVEE_NO_UPDATE_CHECK=true cargo build --release -p govee-toolkit-server
```

A value other than empty, `0` or `false` turns the check off. Settings
then shows the versions and no update button. Use it for a build that
another channel updates, such as a system image.

### Serve HTTPS too

A browser shares its screen with Live only over https, or on the computer
of the server (see [`dreamview.md`](dreamview.md#browser-screen)). To open
a second listener over HTTPS, set `GOVEE_HTTPS_PORT` when you build the
server:

```sh
GOVEE_HTTPS_PORT=443 cargo build --release -p govee-toolkit-server
```

- The listener of `--listen` stays plain HTTP, and stays the address of
  the Mobile page.
- The HTTPS listener takes the IP address of `--listen` and the port of the
  variable. An empty value turns it off. A value that is not a port stops
  the server at the start.
- At the first start, the server makes a self-signed certificate and keeps
  it in the `tls` folder of the configuration folder, with its key readable
  by the owner alone. It covers `localhost`, `127.0.0.1`, `::1`, the IP
  address of `--listen` when it is not `0.0.0.0`, the address of this
  machine on the network and the host of `GOVEE_SHARE_URL`. When
  that list changes, the server makes a new certificate.
- A browser warns at the first visit over HTTPS, and the user accepts the
  certificate. A new certificate makes it warn again.
- `GET /api/settings` gives the port as `server.https`. Live uses it to
  offer the HTTPS address when the user picks the screen of the browser.

### Set the address of the Mobile page

The Mobile page shows the address of the server on the network, and a QR
code of it. To show a name instead, set `GOVEE_SHARE_URL` when you build the
server:

```sh
GOVEE_SHARE_URL=http://govee.local/ cargo build --release -p govee-toolkit-server
```

The server gives the value as it is, while sharing is on. It does not check
that the URL reaches it: the name must resolve on the network, for example
through mDNS. An empty value keeps the address.

### Render a scene offline

The example `stage-render` renders a scene of Stage to raw frames, with no
socket and no audio. Use it to test effect scripts against a reference.

```sh
cargo run -p govee-toolkit-server --no-default-features --features lan \
  --example stage-render -- --scene scene.json --music music.json \
  --pixels pixels.json --effects <folder> --from 30 --to 40 --fps 30 > frames.rgb
```

`--pixels` takes the answer of `GET /api/stages/{room}/pixels`. Each frame
is 3 bytes per pixel, in the order of that list. The faults of the layers go
to stderr as one JSON record.

## Files

The server keeps its files in the configuration folder of the system, which
[`docs/modes.md`](modes.md#where-the-files-are) gives.

- `studio.json`: the preferences of the interface, in a `studio` part
  with a `version` and `settings`: the theme, the language, the `advanced`
  switch and the favorite colors. Each write goes to a temporary file, then
  a rename replaces the file. A file that does not parse stops the start.
- `server.json`: the settings of the server, with a `version` and
  `settings`: the share switch, `work_folder`, `wifi`, the network that
  the server puts a light on, `catalog_updates`, the daily check of the
  catalog (on by default), `remote`, remote access
  ([`remote.md`](remote.md)), `transition_ms`, the length of a
  transition of `POST /api/apply` (0 by default), `autopilot`, the
  switch of [Autopilot](autopilot.md) (off by default), `stats`, the
  anonymous statistics ([`stats.md`](stats.md), on by default), and
  `access`, the hash of the [access code](#access-code). Every client that
  the server admits can change them. With a network or a remote access key
  saved, the server writes the file with the permissions `0600`. At start,
  the server moves the `server` part of a
  `studio.json` from server 0.3.0 or earlier to `server.json`, unless
  `server.json` exists. A file that does not parse stops the start.
- `stats.json`: the events of the anonymous statistics that wait for the
  next send: [`stats.md`](stats.md#the-queue). A file that does not parse
  gives an empty queue.
- `stats-id`: the visitor ID of the anonymous statistics:
  [`stats.md`](stats.md#the-visitor-id). The server makes a new one when
  the file is missing or does not hold an ID.
- `rooms.json`: the rooms of the lights, with its own `version`. A room
  has an `id`, a `name`, the IDs of its `devices`, and an optional
  `audio`, the id of the audio output that plays its music. A room can be empty,
  and a device can be in more than one room. A file that does not parse
  stops the start.
- `presets.json`: the presets of Studio, with its own `version`. A preset
  has an `id`, a `name`, the `sku` that it was saved on, one of `color`,
  `kelvin` and `cells`, and an optional `brightness` in percent. A file that
  does not parse stops the start.
- `basic-scenes.json`: the basic scenes of Studio, with its own `version`.
  A basic scene has an `id`, a `name`, an optional `room`, an optional
  `track` with `repeat`, `favorite`, and the state of each light. A file that does not
  parse stops the start.
- `pads.json`: the grids of Pads, with its own `version`. A grid has an
  `id`, a `name`, a size in `columns` and `rows`, and its `pads`. A file
  that does not parse stops the start. The server moves the `live.json` of an
  older server to `pads.json` at the start.
- `stages.json`: the 3D layout of each room, with its own `version`, as
  [`docs/stage.md`](stage.md) gives it. A file that does
  not parse stops the start.
- `autopilot.json`: the programs of [Autopilot](autopilot.md), with its
  own `version`, the programs that run (`active`, one per room, each with
  its start time and its seed) and the time of the last start or stop of
  each room (`stops`). A file that
  does not parse stops the start.
- `dreamview.json`: the settings of [DreamView](dreamview.md#settings),
  with its own `version`. A file that does not parse stops the start.
- `config.yaml`: the configuration of the SDK, which `GOVEE_CONFIG` can
  name. The server reads it, and writes its device entries on
  `PUT /api/devices`, a reset and an import.
- `credentials.env`: the API key, written on an import with the
  permissions `0600`.

A backup from `GET /api/backup` holds all of them, and the work folder, or
the groups that `content` names. It holds the API key when one is set. Keep
the file private.

The tracks, the scenes and the effect modules of Stage are in the work
folder, `Govee Studio` in the documents folder by default. The setting
`work_folder` changes it. A deletion there moves the item to the trash of
the system.

## Compatibility

`studio.json`, `server.json` and a backup carry two versions:

- `studio.version`: the Studio release that gave the Studio settings their
  shape, such as `0.1.0`.
- `server.version`, or `version` in `server.json`: the `govee-server` that
  wrote the file.

An import accepts a Studio version that this table holds, and `packages/rust/crates/server/src/compat.rs`
holds the same table. A file from a newer Studio or a newer server gets an
answer that says to update `govee-server`. A Studio release that changes the
shape of the settings adds a row.

| Studio settings | Read by `govee-server` |
| --------------- | ---------------------- |
| 0.1.0           | 0.1.0 and later        |

## Routes

| Route | Answer |
| ----- | ------ |
| `GET /api/devices` | `{ "devices": [{ "id", "sku", "name", "family", "length_m", "reachable" }] }`: the devices of `config.yaml` that enable `lan`, at once, with no scan. An entry that enables `ble` or `cloud` alone, which the CLI can write, stays out. `sku` and `family` are `null` when the entry gives no SKU. `length_m` is `geometry.length_m` of the device file, the length of a strip in metres, or `null`. `reachable` is `true` when the server heard from the device over `lan` and would send a command to it now, from the state that it recorded: it sends nothing to find out. A change to a device at `false` waits for a scan. The other devices of the change take it at once. An error answers as [Errors](#errors) says |
| `GET /api/scan` | `{ "devices": [...] }`: the devices that answer a `lan` scan, in the record of `govee list --json`. Each record adds `family`, `name` (from `config.yaml`) and `configured` (`config.yaml` has an entry). The call takes one scan window, 2 s by default. An error answers as [Errors](#errors) says |
| `GET /api/scan/ble` | `{ "devices": [{ "endpoint", "sku", "name", "family", "category", "advertised", "identify" }] }`: the lights that a `ble` scan hears, that the setup can put on Wi-Fi, and that are neither in `config.yaml` nor on `lan`. The server reads the Wi-Fi MAC of each light over `ble`. It drops a light whose MAC the address table of the host gives to the IP of a `lan` device, or that ends a `lan` identity. `endpoint` is the handle of the platform for the light, `category` the category of Govee's LAN list or `null`, `advertised` the name that the light advertises, `identify` whether the device file gives power and color over `ble`. An error answers as [Errors](#errors) says |
| `GET /api/scan/ble/added` | `{ "devices": [{ "id", "endpoint", "identify" }] }`: the lights of `config.yaml` that a `ble` scan hears and that the setup can put on Wi-Fi, to give them a new network. A light matches by its endpoint, by its advertised name and SKU, or by its Wi-Fi MAC. `identify` says whether `POST /api/ble/{endpoint}/identify` can light it. An error answers as [Errors](#errors) says |
| `GET /api/scan/lan/{id}` | `{ "reachable" }`: `true` when the light answers a `lan` scan, `false` after 60 s. The server scans every 2 s |
| `POST /api/provision/{endpoint}` | `{ "network", "password", "save", "search" }`, each key optional. Puts the light on the network of the body, or on the saved one: with neither, 409 and `"code": "wifi_missing"`. `save` keeps the network of the body. The server waits for the join report, 60 s at most, and turns LAN Control on where the device file declares them, then looks for the light on `lan` for 60 s, unless `search` is `false`: the device whose IP has the Wi-Fi MAC in the address table of the host, else an identity that ends with that MAC, else an identity of the same SKU that did not answer `lan` before the setup. The answer is `{ "id", "joined", "lan_control", "reachable" }`: `id` the `lan` identity or `null`, `joined` `yes`, `no` or `unknown`, `lan_control` `on` or `manual`, `reachable` when `lan` found the light. A second request during a setup gets 409 and `"code": "busy"`. Another error answers as [Errors](#errors) says |
| `POST /api/ble/{endpoint}/identify` | runs the walk of `govee identify` over `ble` on a light of `GET /api/scan/ble`: off, the color, then off. The answer comes at the end of the walk, `{}`. During a setup, 409. A light that refused a step gives 503 and `"code": "unreachable"`. Another error answers as [Errors](#errors) says |
| `PUT /api/devices` | `{ "keep": [{ "id", "sku", "name" }], "remove": ["id"] }`, written to `config.yaml` in one go. An entry with no `sku` gets the one of the request, and a new entry also gets `modes: [lan]`. A blank `name` removes the name. A name is 64 characters at most, or 400. A removed device leaves its rooms. A request that changes no entry writes nothing. The SDK takes the new entries and keeps the devices that it knows. The other keys stay, without their comments |
| `POST /api/devices/{id}/identify` | the walk of `govee identify` over `lan` for one device: off, green, then off. The answer comes when the walk ends: `{}`, or 503 and `{ "error", "code": "unreachable" }` when the device does not answer a status request |
| `GET /api/devices/{id}/scenes` | `{ "scenes": [{ "name", "category", "code", "tones" }] }`: the scenes of the library of the model that the device plays over `lan` (`Supported::plays`), in the order of the library. `POST /api/apply` takes `code` as `scene`, as a string. `tones` is the list of the color choices of the scene (`scene_tones`), each `{ "hue", "colors" }` with up to 5 `"#rrggbb"`. The first one keeps the colors of the library. `tones` is left out for a scene that has no color choice. The server reads the cache of `govee scenes fetch`. Without a cache, the request waits for the fetch. A cache older than 7 days answers at once, and a fetch runs in the background. A fetch that fails keeps the cache: the list is empty only when no library was ever fetched |
| `GET /api/devices/{id}/scenes/{code}/icon` | the icon of the scene `code` of the model, as a PNG, JPEG or WebP image: the dark icon of the library, or the normal one when the scene has no dark icon. The server reads the cache of `scenes::fetch_icon`, and fetches an icon that the cache does not hold. The answer carries `Cache-Control: max-age=604800`. A scene with no icon, and an icon that cannot load, get 404 |
| `GET /api/devices/{id}/status` | `{ "id", "on", "brightness", "color", "color_temp_kelvin", "raw", "brightness_range", "features", "drawing", "scene", "hue", "music", "music_change", "zones" }`: the record of `govee status --json`, asked over `lan`. `brightness_range` is `[min, max]` from the device file for the mode that answered, or `null`. `features` is `{ "color", "color_temp", "segments", "gradient", "draw", "scene", "music" }` for that mode: `color` when it has an entry `role: color`, `color_temp` the bounds in kelvin of its entry `role: color_temp` or `null`, `segments` the zone count of its entry `role: segment_color_masked` or `null`, `gradient` when it also has an entry `role: segment_gradient`, `draw` `{ "cells", "grid" }` for an entry `role: draw` with a `count:` on its cells or `null`. `cells` is the LED count, and `grid` is `[columns, rows]` from `Supported::grid`: `measurements.segment_grid` of the device file when it holds that many cells, or `null` for a strip. `scene` when it has an entry `role: scene` or `role: scene_builtin`. `music` is `null` without an entry `role: music`, else `{ "effects", "sensitivity", "color" }`: `sensitivity` the bounds of that entry or `null`, `color` when it takes a color. Each effect is `{ "code", "effect", "names", "controls" }`, in the order of the table of `devices/music/tables.yaml` for the model. `controls` is `{ "kind": "frame", "color", "soft" }` for an effect of the single frame (`soft` the labels of the choice, or `null`), or `{ "kind": "transfer", "colors": { "range", "default" }, "params" }` for an effect that needs the chunked transfer. Each param is `{ "control", "kind", "names", "options", "min", "max", "default" }`, with the bounds worked out for the LED count of the entry `role: draw`. An effect that needs the transfer is listed only on a mode with an entry `role: music_transfer` and that LED count. `drawing` is the last `draw` that this server sent to the device, one `"#rrggbb"` per LED, or `null`. `scene` is the last `scene` that this server sent to the device, as the request gave it, or `null`. `hue` is the `hue` of that request, 0 when it had none, and `null` with no `scene`. `music_change` is the last `music` that this server sent, with the keys of the request, and `music` its `effect`, or `null`. `zones` is `{ "colors", "gradient" }` after a `segment`: one `"#rrggbb"` per zone, `null` for a zone that no `segment` reached since the last other change, and the `gradient` of the last `segment`. Each of `draw`, `scene`, `music` and `segment` sets the others back to `null`, and so does a `color` or a `color_temp` that the device takes. The server keeps them in memory, and another controller can change the light without the server knowing. The first call for a device that the SDK does not know scans until the device answers. The record adds `"online": true`. A device that does not answer gets 200 and `{ "online": false, "reason", "code" }`: `code` is the one of [Errors](#errors). Another error answers as [Errors](#errors) says |
| `POST /api/apply` | `{ "ids": ["id"], "power", "brightness", "color", "color_temp", "segment", "gradient", "scene", "hue", "draw", "music" }`: each key but `ids` is optional, and one at least must be there. `power` is `true` or `false`, `brightness` a level in the bounds of `brightness_range`, `color` `"#rrggbb"` over the whole device, `color_temp` a white temperature in kelvin in the bounds of `features.color_temp`, `segment` `{ "zones": [0, 1], "color": "#rrggbb" }` over the zero-based zones of the list (the other zones keep their color), or `{ "colors": ["#rrggbb"] }` with one color for each of the `features.segments` zones, `gradient` `true` or `false`, `scene` a name or a code (as text) of the scene library that `govee scenes fetch <SKU>` caches for each model, `hue` with `scene` the `hue` of one of its `tones` (a `hue` with no `scene` gets 400), `draw` one `"#rrggbb"` per LED of `features.draw`, sent after the other changes. `transition` `true` runs the change over the `transition_ms` of `server.json` (see [Transitions](#transitions)), and a number of milliseconds from 0 to 3000 runs it over that time. `music` is `{ "effect", "sensitivity", "color", "soft", "colors", "params" }` with a `code` of `features.music.effects` as `effect`, and the other keys optional: `color` `"#rrggbb"` and `soft` for an effect of the single frame, `colors` a list of `"#rrggbb"` and `params` an object of `control` to value (a color packed as `0xRRGGBB`) for an effect that needs the transfer. A control that is left out takes its default. The device keeps the drawing after the request. Every change goes over `lan`. A `segment` carries `gradient`, and a `segment` with no `gradient` sets it off. Power on goes first and power off last. A device that fails takes no later step. The answer is `{ "devices": [{ "id", "ok", "error" }] }` in the order of `ids`, with the first error of each device. When a device fails, the others go ahead. `error` is `{ "code", "message", "offline" }` or `null`. `offline` is `true` for a device that does not answer now. An empty `ids`, an empty `zones` or `colors`, an empty `draw` and a request with no change get 400. An optional `X-Studio-Origin` header names what the change comes from, as `basic:<id>`, and the `applied` event carries it as `origin`. While an Autopilot program runs, a change takes its lights out of the show of the player first, or their brightness alone for a change of `brightness` only: see [`autopilot.md`](autopilot.md#users-and-the-program) |
| `GET /api/events` | server-sent events. The stream opens with a comment line, so that a proxy sends the head of the answer at once. Each `data:` line is one JSON object with `"v": 1`, `kind` and `client`, the `X-Studio-Client` header of the request that caused it, or `null`. `applied` comes after `POST /api/apply`: `ids`, the lights that took the change, and the keys of the request. It adds `drawing`, `scene`, `hue`, `music`, `music_change` and `zones` when the change replaces what the light shows: the colors of a `draw`, the `scene` and the `hue`, or the `music` of the request, and `null` for the others, or all `null` for a solid change. After a `segment`, `zones` is an object of device ID to the `zones` of the status of that light, and the others are `null`: each light keeps its own zones. `changed` comes after a write that changes a file, once for each `what`: `devices`, `rooms`, `presets`, `basic-scenes`, `pads`, `stages`, `wifi`, `remote`, `autopilot`, `dreamview` or `library` (the work folder, or the setting `work_folder`). `player` comes after each change of state of a player: the record of `GET /api/player`, with its `device`. A reset sends one for each part that it clears, and a backup import or a restore sends `all`. A write that changes nothing sends no event. `remote` comes after each change of state of the link of remote access: `status`, as [`remote.md`](remote.md#routes) gives it. `autopilot` comes after each change of the `status` of Autopilot. After a stop, it adds `stopped`, why the program stopped (`stopped`, `end`, `off`), and `program`. Its `client` is `null`. `dreamview` comes after each change of the status of DreamView: the record of `GET /api/dreamview`, as [`dreamview.md`](dreamview.md#api) gives it. Its `client` is `null`. `status` comes after a `GET /api/devices/{id}/status` with the `X-Studio-Share` header, for a device that answers: the record of the route, with `id`. A reader that falls 64 events behind gets `changed` with `all`. The server sends the state that a request asked for: a `lan` device does not confirm a change |
| `GET /api/rooms` | `{ "rooms": [{ "id", "name", "devices", "audio" }] }`, in the order of `rooms.json`. `audio` is the id of the audio output of the room, and is missing for the default output |
| `PUT /api/rooms` | `{ "rooms": [{ "id", "name", "devices", "audio" }] }` replaces every room, and answers as `GET`. `audio` is optional. A room with no `id` gets `room-<n>`. A device ID is kept in upper case, as the SDK gives it. A blank name, a name longer than 64 characters, a name or an `id` that two rooms share, and a device that a room lists twice get 400 and change nothing |
| `GET /api/rooms/{id}/links` | `{ "scenes", "basic_scenes", "programs", "pads" }`: the number of each item that a `DELETE` of the room deletes with it. 404 for an unknown room |
| `DELETE /api/rooms/{id}` | Deletes the room and what names it: its layout, its Stage scenes (to the trash), the basic scenes saved from it, its Autopilot programs, and the pads that play one of those scenes. The lights stay. A program of the room that runs stops, and the player unloads a scene of the room. Answers `{ "deleted": id, "with": <the numbers of links> }`. After a failure, the room stays and a new try deletes what is left. 404 for an unknown room |
| `GET /api/presets` | `{ "presets": [{ "id", "name", "sku", "color", "kelvin", "cells", "brightness" }] }`, in the order of `presets.json`. A preset holds one of `color` (`"#rrggbb"`), `kelvin` (1000 to 12000) and `cells` (1 to 1024 `"#rrggbb"`, one per zone or LED). `brightness` is a percent, or is missing |
| `POST /api/presets` | one preset with no `id`, which the server adds to the end of its list. The preset gets `preset-<n>`, and the answer is the one of `GET`. A blank name, a name longer than 64 characters, a `sku` that is not a model name, a preset with no look or more than one, and a 257th preset get 400 and change nothing |
| `PUT /api/presets/{id}` | one preset, which replaces the preset `id` in its place and keeps its `id`. The answer is the one of `GET`. An unknown `id` gets 404, and a preset that `POST` refuses gets 400 |
| `DELETE /api/presets/{id}` | deletes the preset `id`, and answers as `GET`. An unknown `id` gets 404 |
| `GET /api/basic-scenes` | `{ "scenes": [{ "id", "name", "room", "track", "repeat", "favorite", "lights" }], "active" }`, in the order of `basic-scenes.json`. `active` is the ID of the scene that a client played last, or `null`. `room` is the room of the scene, or missing for every light. `track` is a track ID, or missing. `repeat` starts the track again at its end. Home shows a scene with `favorite`. Each light is `{ "device", "on", "brightness", "color", "kelvin", "drawing", "zones", "scene", "hue", "music" }`: a light with no `on` did not answer at the save. `zones` is `{ "colors", "gradient" }`, sent as a `segment` with one color for each zone. `scene`, `hue` and `music` take the values of `POST /api/apply`. `POST /api/basic-scenes/{id}/play` plays a scene |
| `POST /api/basic-scenes` | one scene with no `id`, which the server adds to the end of its list. The scene gets `scene-<n>`, and the answer is the one of `GET`. A blank name, a name longer than 64 characters, no light or more than 512, a light twice, a `brightness` above 100, a `kelvin` outside 1000 to 12000, a `drawing` of no cell or more than 1024, `zones` with no color or more than 1024, a blank `scene` or one longer than 64 characters, a `hue` with no `scene`, `repeat` with no `track`, and a 257th scene get 400 and change nothing |
| `PUT /api/basic-scenes/active` | `{ "id" }` marks the scene `id` as active, and `{ "id": null }` clears the mark. The answer is the one of `GET`. An unknown `id` gets 404. A delete of the active scene clears the mark |
| `POST /api/basic-scenes/{id}/play` | `{ "transition" }`, optional, as the `transition` of `POST /api/apply` (`true` by default). Plays the scene `id` on the player of its `room`, or of the default output, and answers `{ "player", "devices" }`: the record of `GET /api/player` after the music step, and one item of the `devices` of `POST /api/apply` for each light that got a change. The scene becomes active. A scene with a track starts the track, or resumes it when the player holds it paused. A scene with no track stops a Stage scene, except while an Autopilot program plays one: the show goes on around the scene. The lights that take one change share one `POST /api/apply`, with `X-Studio-Origin: basic:<id>`. When the scene is active and the player holds its track alone, a press pauses or resumes the track, and `devices` is empty. An unknown `id` gets 404. Remote access and Autopilot send the same change to each light of a basic scene |
| `PUT /api/basic-scenes/{id}` | one scene, which replaces the scene `id` in its place and keeps its `id`. The answer is the one of `GET`. An unknown `id` gets 404, and a scene that `POST` refuses gets 400 |
| `DELETE /api/basic-scenes/{id}` | deletes the scene `id`, and answers as `GET`. An unknown `id` gets 404 |
| `GET /api/pads` | `{ "grids": [{ "id", "name", "room", "columns", "rows", "pads" }] }`, in the order of `pads.json`. `room` is the room of the grid, or missing. A `DELETE` of that room removes the `room` of the grid and keeps the grid. Each pad is `{ "at", "kind", "scene", "track", "action" }`. `at` is the cell, row by row from the top left. `kind` is `basic` (`scene` is a basic scene ID), `stage` (`scene` is a Stage scene ID, and `track` its track, or missing for a scene with no track), `track` (`track` plays alone) or `action` (`action` is `on` or `off` for every light, or `pause` or `stop` for the player). The server does not check that the scene or the track exists. Studio plays a pad: the server keeps the grids |
| `POST /api/pads/grids` | one grid with no `id`, which the server adds to the end of its list. The grid gets `grid-<n>`, and the answer is the one of `GET`. A blank name, a name longer than 64 characters, a `room` that is not an ID, `columns` or `rows` outside 1 to 8, a pad outside the grid, two pads in one cell, a pad with the wrong keys for its `kind`, and a 65th grid get 400 and change nothing |
| `PUT /api/pads/grids/{id}` | one grid, which replaces the grid `id` in its place and keeps its `id`. The answer is the one of `GET`. An unknown `id` gets 404, and a grid that `POST` refuses gets 400 |
| `DELETE /api/pads/grids/{id}` | deletes the grid `id`, and answers as `GET`. An unknown `id` gets 404 |
| `GET /api/share` | `{ "fixed", "shared", "url", "control", "local" }`: `fixed` when `--listen` opens the network already, `url` while sharing is on (`GOVEE_SHARE_URL` at build time replaces the address), `control` when the caller can switch sharing, `local` when the caller is on this machine |
| `POST /api/share` | `{ "shared": true \| false }` opens or closes the network, keeps the choice in `server.json`, and answers as `GET`. A server started with a network `--listen` gets 409 |
| `GET /api/settings` | `{ "theme", "language", "advanced", "favorites", "work_folder", "transition_ms", "server" }`: `transition_ms` is the length of a transition in milliseconds, 0 to 3000, kept in `server.json`. `work_folder` is the path of the work folder of Stage, or `null` for a server that keeps no files. `theme` is `dark`, `light` or `auto`, `language` a code or `null`, `favorites` a list of at most 32 colors as `#rrggbb`, with no color twice. `server` is `{ "version", "sdk", "desktop", "os", "local", "updates", "https" }`: the version of `govee-server`, of the `govee-toolkit` crate in it and of the desktop app that runs it (`null` for `govee-server`), the operating system (`macos`, `windows`, `linux`), `local` when the caller is on this machine, `updates`, `false` when the server was built with `GOVEE_NO_UPDATE_CHECK`, and `https`, the port of `GOVEE_HTTPS_PORT` or `null`. A client can read it only |
| `PUT /api/settings` | the keys to change, such as `{ "theme": "light" }`, and the answer of `GET`. A value that is not valid gets 400 and `{ "error" }`. `work_folder` takes an absolute path, or `null` for the default (`Govee Studio` in the documents folder). The server keeps it in `server.json` and creates the folder at the first write |
| `GET /api/access` | `{ "set", "granted" }`: `set` when the server has an access code, `granted` when the caller can use the API. A caller with a valid cookie gets the cookie again |
| `PUT /api/access` | `{ "code": "<6 digits>" }` sets the code, `{ "code": null }` removes it. The answer is the one of `GET`, with the new cookie for the caller. Another value gets 400 |
| `POST /api/access/login` | `{ "code" }`. The right code gets the answer of `GET` and the cookie. A wrong code gets 401 and `"code": "access_wrong"`, and a client that must wait gets 429, `"code": "access_wait"` and `wait_s` |
| `POST /api/welcomed` | `{ "welcomed": true }`. Studio sends it when it is past its welcome. The desktop app waits for it before it shows the menu bar icon. The server keeps it until it stops |
| `GET /api/stages/{room}/pixels` | `{ "pixels": [{ "pos", "u", "h", "angle", "ring", "col", "kind", "light", "seed" }] }`: the pixels of the room as the engine renders them, in the order of a preview frame. A light of the room with no placement has none. The SKU of each light comes from `config.yaml`. A room that is not there, or that has no layout, gets 404 |
| `GET /api/stages` | `{ "stages": [{ "room", "size", "objects", "lights" }] }`: the layouts of `stages.json`, as `docs/stage.md` gives them |
| `PUT /api/stages/{room}` | one layout `{ "size", "objects", "lights" }`, which replaces the layout of the room, and the answer of `GET`. A `room` key must match the path. A room that `rooms.json` does not hold gets 404. A light with no `position` and no `path`, a path of fewer than 2 joints, a device placed twice, an object id that two objects share and a size that is not above 0 get 400 and change nothing. A room that leaves `rooms.json` takes its layout with it |
| `DELETE /api/stages/{room}` | removes the layout of the room, and answers as `GET`. A room with no layout gets 404 |
| `POST /api/trace/light` | `{ "device", "every" }` shows the hue scale of a trace on the light, over the `lan` stream, and answers `{ "zones", "leds", "every" }`: the hue count, one per LED where the stream reaches each LED, the LED count of the unit, and the gap of the white marks. `every` (optional, 0 by default) makes LED `k` white when `k` is a multiple of it. It closes the scale of another light first. A light with no stream over `lan` gets 409 with `"code": "trace_no_stream"`. A light that does not answer gets 503 with `"code": "unreachable"`. See [`stage.md`](stage.md#trace-from-a-photo) |
| `DELETE /api/trace/light` | closes the scale and puts the light back as it was. Answers 204 |
| `GET /api/trace/scale?device=` | answers `{ "zones", "leds" }` from the catalog, without the light: the hue count that `POST /api/trace/light` tries first, and the LED count of the unit. Studio reads it when the light does not answer, for a photo taken earlier. A light with no stream over `lan` gets 409 with `"code": "trace_no_stream"` |
| `POST /api/trace/solve` | `{ "size", "focal_35mm", "camera": { "eye", "forward" }, "anchors" }`. `anchors` is optional. An anchor is `{ "room", "px" }`: a point of the room and its place on the photo, in pixels. Answers `{ "camera", "error_px", "focal_35mm" }`: the fitted pose, the mean anchor error in pixels, and the focal length of the fit (6 anchors or more fit it). Fewer than 4 anchors keep the pose of `camera`. A value out of range gets 400 with `"code": "invalid"` |
| `GET /api/library` | `{ "folder", "tracks", "scenes", "effects" }`. `tracks` is `[{ "id", "title", "audio", "duration", "scenes": [{ "id", "name", "room", "mode", "favorite", "played", "error" }], "error" }]`, `scenes` the scenes with no track, `[{ "id", "name", "room", "mode", "favorite", "played", "duration", "error" }]`. `mode` is `stream` or `cues`. `played` is the time of the last load in the player, in milliseconds since the Unix epoch, or `null`, and `effects` is `[{ "id", "manifest", "error" }]`, sorted by id. An item that does not read gives `null` values and `error`. A server that keeps no files gets 404, and so do the other routes of the library |
| `POST /api/library/tracks` | multipart: `audio` (a file `.mp3`, `.wav`, `.flac`, `.ogg` or `.m4a`), an optional `music` (`music.json`), an optional `title` (the name of the audio file by default) and any count of `scene` files. Without `music`, the server reads the duration from the audio, and the track plays alone: a Stage scene of it gets 409. The answer is 201 and `{ "track" }`, the record of `GET /api/library`. A missing `audio`, a format that the player does not read, a `music.json` without its required keys and a scene that the check refuses get 400 and leave nothing. 1 GiB at most |
| `GET /api/library/tracks/{track}/audio` | the audio file. It answers range requests |
| `GET /api/library/tracks/{track}/music` | `music.json`. A track with no music data gets 409 |
| `DELETE /api/library/tracks/{track}` | moves the folder of the track to the trash of the system, and answers `{ "deleted" }` |
| `GET /api/library/tracks/{track}/scenes/{scene}` | the scene |
| `PUT /api/library/tracks/{track}/scenes/{scene}` | a scene, which replaces the scene after a check, and the scene back. A scene that is not there gets 404, a scene that the check refuses 400, and a scene with another `mode` than the file 409. The check of a `cues` scene also refuses a light of `only` that is not in the room, a value that a light of the cue does not take on `lan` (from its device file, as `POST /api/apply` reads it), and an `at` after the end of the track. When the player holds that scene, it renders the new one from now |
| `POST /api/library/tracks/{track}/scenes` | a scene, or `{ "name", "room", "mode" }` for an empty scene (`mode` is `stream` or `cues`, `stream` when left out), or `{ "from": "<scene id>", "name" }` for a copy (`name` optional). The answer is 201 and `{ "id", "scene" }`. The id comes from the name |
| `DELETE /api/library/tracks/{track}/scenes/{scene}` | moves the scene to the trash, and answers `{ "deleted" }` |
| `GET`, `PUT`, `DELETE /api/library/scenes/{scene}`, `POST /api/library/scenes` | the same routes for a scene with no track, in `scenes/` of the work folder. Such a scene must give `duration`, in seconds, and a new one is `{ "name", "room", "duration", "mode" }`. A scene of a track must give no `duration`. Either fault gets 400 |
| `POST /api/library/effects` | the text of the `.luau` script. The module id is the `id` of its manifest. The answer is 201 and `{ "id", "manifest" }`. A script that does not compile, fails when it runs, or returns no valid manifest gets 400. A module id that exists gets 409, and `?replace=true` replaces the module. 64 MiB at most |
| `GET /api/library/effects/{module}` | the `.luau` script, as an attachment |
| `DELETE /api/library/effects/{module}` | moves the module to the trash, and answers `{ "deleted" }` |
| `/api/dreamview` | The status, the settings, the start and the stop, the sources, the permissions and the preview of DreamView: [`dreamview.md`](dreamview.md#api). While DreamView is on, each route that sends to a light answers 409 and `"code": "dreamview"`: [`dreamview.md`](dreamview.md#ownership) gives the list |
| `GET /api/audio/outputs` | `{ "outputs": [{ "id", "name" }], "default" }`: the audio outputs of this computer, and the id of the default output or `null`. A build with no audio gives none |
| `GET /api/players` | `{ "players": [<state>] }`: the state of each player, as `GET /api/player`, the player of the default output first |
| `GET /api/player` | `{ "state", "t", "duration", "track", "scene", "room", "repeat", "output", "faults", "under", "device" }`: there is one player per audio output. Each route of `/api/player` takes `?room=<id>`, the player of the output of the room, or `?device=<id>`, the player of that output. With neither, the player of the default output. `device` is the id of the output of the player, or `null` for the default output. `under` is the track that plays alone under a scene with no track, or `null`. `state` is `empty` (nothing loaded), `stopped`, `playing` or `paused`, `t` the position of the audio in seconds, `output` `{ "lights", "audio" }`, `faults` `[{ "light", "effect", "error" }]` |
| `POST /api/player/load` | `{ "track", "scene" }`: a scene goes to the player of its room, and a track alone to the player that the query names. The route decodes the audio, builds the pixels of the room, creates the effects, opens no output, and answers as `GET`. An unknown track or scene gets 404, a room with no layout 409, and audio that does not decode 400. A layer whose effect fails shows in `faults` and renders nothing. Without `scene`, the track plays alone: the session decodes the audio, opens no light, sends frames of no pixel, and `scene` and `room` are `null`. `PUT /api/player/scene` then gets 400. `"repeat": true` starts the track again at its end, until a stop or another load. It takes a track alone: with `scene`, 400. `"blackout": true` makes a `stream` scene show black for the lead-in and at the stop. Without it, the lead-in shows the first frame of the scene, and with a `transition_ms` above 0 the scene comes in from the look of each light over that time. Without `track`, `scene` is a scene with no track: the session plays no audio, its clock runs for the `duration` of the scene, and `track` is `null`. A body with neither gets 400. `"mix": true` keeps a track that plays alone. A scene with no track goes over a track alone that plays or is paused, and a track alone goes under a scene with no track. The track goes on under the scene, and `under` names it. Play, pause and stop act on both, and seek on the scene. At the end of the scene, the track becomes what the player holds. With any other pair, `mix` changes nothing |
| `POST /api/player/press` | `{ "track", "scene" }`, as a click on the card of a Stage scene. `track` is `null` or missing for a scene with no track. When a player holds the scene and no basic scene is active, the press pauses or resumes that player. Else the route loads the scene in the player of its room, clears the active basic scene and plays. The answer is the one of `GET`, for that player. A scene that does not load gets the error of `POST /api/player/load`, and the active basic scene stays |
| `POST /api/player/lift` | stops the scene and keeps the track under it, as it was: the player then holds the track alone. With no track under the scene, the same as `stop` |
| `POST /api/player/play`, `/pause`, `/stop` | starts, holds, or stops and closes the streams. The answer is the one of `GET`. With nothing loaded, 409. With `output.lights`, `play` powers each light of the room over `lan`, sets the `brightness` of the scene, opens one stream per light with segments (the zones and `rate_hz` of the scene, capped by the clean rate of the device file, and `gradient`. Without `zones`, the count that `docs/stage.md` gives), and holds 1 s before the audio starts, in black with `blackout`. A bulb takes a color `bulbs.lead` of the scene (0.25 s by default) before each beat, one each 0.45 s at most. `stop` paints black with `blackout`, closes the streams and puts each light back as it was. Without `blackout` and with a `transition_ms` above 0, each light first goes back to its look before the scene over that time. A light that fails shows in `faults`, and the others go ahead. The audio plays on this computer. Its position, less the output delay that the system reports, is the clock, and a frame renders the music at that position minus `offset_ms`. A `cues` scene opens no stream: `play` reads the state of each light of the room, placed in the layout or not, sends it its state at `t`, and holds 1 s before the audio starts. Each frame then sends each cue that the clock passed, `lights.<id>.lead` early, one command per light, in the order of `at`. The preview paints the state at `t` on the placed lights, grey for a scene of the device or a look that no cue set. `stop` puts each light back as it was, with a native color for a light that showed a scene of the device or a drawing |
| `POST /api/player/seek` | `{ "t" }`, in seconds, from 0 to the duration, or 400. The engine renders the 1.5 s before `t` first, so that a frame held in a pause shows the colors of the scene. With the lights on, a `cues` scene sends each light its state at `t`, with no replay of the cues before it |
| `PUT /api/player/scene` | a scene of the room that is loaded, to render from now, on the player of that room. It writes nothing. A scene of another room, of another `mode`, or that the check refuses, gets 400. With the lights on, a `cues` scene sends each light whose state at the time changes |
| `PUT /api/player/output` | `{ "lights", "audio" }`, each optional. Both are on at start |
| `PUT /api/player/holds` | `{ "lights": { "<id>": "out" \| "level" } \| null, "level" }`: Autopilot sends it. A light `out` leaves the show: it closes its stream, takes no cue, and the stop does not put it back. A light `level` stays in the show and gets no brightness from it. `level` (1 to 100, 100 by default) scales each brightness of the show. A light that comes back opens again into the show at once. A light that `POST /api/apply` took out of the show stays out until `lights` names it. `null` ends the holds: the lights out of the show stay out. The answer, as `GET`, comes when each light that left the show closed its stream |
| `GET /api/player/ws` | a WebSocket: the state as a JSON text message at the start and at each change, and a binary message per preview frame, 30 a second at most: `GSF1`, `t` (f64), the pixel count (u32), then 3 bytes per pixel, little endian. A message from the client is ignored |
| `GET /api/catalog` | `{ "version", "source", "embedded", "refused", "held", "auto", "last_check" }`: the record of `govee catalog status --json`, with `auto` the setting `catalog_updates` and `last_check` `{ "at", "version", "error" }` of the last check, or `null`. `at` is in seconds since 1970 |
| `PUT /api/catalog` | `{ "auto": true \| false }` switches the daily check, and answers as `GET`. |
| `POST /api/catalog/update` | downloads the latest catalog release and applies it if it is newer, as [`catalog-updates.md`](catalog-updates.md#studio-and-the-server) says. The answer is the one of `GET`. A download or a bundle that fails gives 502 and `{ "error" }`, and the catalog in use does not change |
| `GET /api/sts` | `{ "on", "sending" }`: `on` is the setting `stats`, and `sending` is `true` when this build sends and the environment allows it ([`stats.md`](stats.md)) |
| `PUT /api/sts` | `{ "on": true \| false }` switches the statistics, and answers as `GET`. Off, the server deletes the queue and the visitor ID. |
| `POST /api/sts/events` | `{ "ua", "shell", "wd", "events" }`, with the events of [`stats.md`](stats.md), 50 at most. The answer is 204, also when the statistics are off |
| `GET /api/wifi` | `{ "network", "saved" }`: the saved network name or `null`. No route of the API answers the password. A backup holds it, as it holds the API key |
| `PUT /api/wifi` | `{ "network", "password" }` saves the network in `server.json`, which the server then writes with the permissions `0600`, and answers as `GET`. A name of 1 to 32 bytes and a password of 63 bytes at most, or 400. |
| `DELETE /api/wifi` | deletes the saved network, and answers as `GET`. |
| `GET /api/autopilot` | `{ "enabled", "programs", "active", "status" }`. `active` lists the programs that run, one per room at most. `status` is `{ "state", "running" }`: `state` is `off` (the switch is off and no program runs), `idle` or `running`, and `running` holds one record per program that runs, the oldest start first: `{ "room", "program", "scene", "ends", "forced", "waiting", "takeovers", "player", "lent", "level" }`. `scene` is the scene that shows or `null` for the base scene, `ends` its end in seconds since 1970, `waiting` the lights that wait for the change, `takeovers` what users hold, the oldest first, `player` `true` while the program holds the player of its room, `lent` the lights of the room that a program started later holds, and `level` the room level in percent. Each takeover is `{ "id", "client", "origin", "change", "lights", "player", "since" }`: `lights` gives the parts that it holds of each light (`power`, `brightness`, `look`), and `player` is `show`, `hold` or `null`. [`autopilot.md`](autopilot.md) gives the model |
| `PUT /api/autopilot` | `{ "enabled": true \| false }` keeps the switch of the schedules in `server.json` and answers as `GET` |
| `POST /api/autopilot/start` | `{ "program": "<id>" }` starts the program and stops the one that runs in its room, with the switch on or off. An unknown program gets 404 |
| `POST /api/autopilot/stop` | `{ "program": "<id>" }` stops that program, and an empty body stops every program. Answers as `GET`. A program that does not run gets 409 |
| `POST /api/autopilot/play` | `{ "program", "scene": <scene> \| null, "duration_s" }` shows a scene on the room of the program, and the program continues after it. `null` shows the base scene until the current slot ends. A scene plays for `duration_s` (1 to 86400), else for its length in the program, else, for a Stage scene, for its length in the library. `program` is optional while one program runs. With no program that runs, with a `program` that does not run, and with no `program` while two programs run, 409. A basic scene that the program does not play and that comes with no `duration_s` gets 400 |
| `POST /api/autopilot/release` | `{ "program", "id" }` gives what a takeover holds back to the program, and with no `id`, every takeover of the program. A show that a user started stops. `program` acts as for `play`, with the same 409. An unknown `id` gets 404 |
| `PUT /api/autopilot/level` | `{ "program", "level" }`, `level` 1 to 100: the room level, the percent of each brightness that the program sends, also in a Stage scene. Out of range, 400. `program` acts as for `play`, with the same 409 |
| `POST /api/autopilot/programs`, `PUT` or `DELETE /api/autopilot/programs/{id}` | adds, replaces or deletes a program. A program that is not valid gets 400 and `{ "error" }`. The deletion of the program that runs stops it |
| `/api/remote` | remote access: the link to a relay and the actions. [`remote.md`](remote.md#routes) gives the routes. |
| `GET /api/backup` | one zip file to download, which the server writes while the client reads it. `?content=devices,library` names the groups to export, all of them with no parameter: `devices` (`config`, `credentials`, `rooms`, the key `transition_ms` of `server.json`), `library` (`presets`, `basic_scenes`, `work/tracks`, `work/scenes`), `live` (`dreamview`), `stage` (`stages`, `pads`, `work/effects`), `autopilot` (`autopilot` and the key `autopilot` of `server.json`), `remote` (the key `remote` of `server.json`), `settings` (`studio` and the other keys of `server.json`, except `work_folder`). An unknown group or an empty list gets 400. `backup.json` lists the groups in `content`. A group out of the list is absent, or `null`, or holds its defaults in `server` and `studio`. `work/` holds the `tracks`, `scenes` and `effects` folders of the work folder, with no hidden file and no link. `backup.json` is `{ "format": "govee-toolkit-backup", "content", "server", "studio", "config", "credentials", "rooms", "presets", "stages", "autopilot", "dreamview", "basic_scenes", "pads" }`. `server` is the content of `server.json` and `studio` the `studio` part of `studio.json`, each with its `version` (see [Compatibility](#compatibility)). The answer names no file: Studio names it `govee-toolkit-studio-<date>-<time>.zip`. `config` is the text of `config.yaml` or `null`, `credentials` holds `GOVEE_API_KEY` or is `null`, `rooms` is the content of `rooms.json`, `presets` the content of `presets.json`, `stages` the content of `stages.json`, `autopilot` the programs of `autopilot.json`, with no program that runs, `dreamview` the content of `dreamview.json`, `basic_scenes` the content of `basic-scenes.json`, `pads` the content of `pads.json`. |
| `POST /api/backup` | that zip, or the `backup.json` alone of an older server, which keeps the work folder as it is. The server checks all of it, keeps a `.import.bak` copy of each file, writes the groups of `content` and gives them to the SDK. The other groups keep what they hold. A file with no `content` holds every group. An import keeps the setting `work_folder` of this server, because the path of another machine can be absent here. A zip replaces the folders of the work folder that its groups carry: the old ones move to `<work folder>/.import.bak`, and `work.import.bak` in the configuration folder holds the path of that folder. A file that is not valid, or a zip with a name outside `backup.json` and `work/`, gets 400 and changes nothing. A zip whose work folder is larger than 32 GiB gets 400. |
| `GET /api/backup/restore` | `{ "restorable": bool }`: `true` while a `.import.bak` copy of a file or of the work folder exists, so that `POST` can undo the last import. |
| `POST /api/backup/restore` | puts back the files and the work folder from the `.import.bak` copies of the last import, then deletes the copies. The imported folders of the work folder move to the trash. With no copy, 409. |
| `POST /api/reset` | `{ "prefs": true, "devices": true, "presets": true, "wifi": true, "remote": true, "autopilot": true }`, one key or more. `prefs` puts the settings of `GET /api/settings` back to the defaults. `devices` removes the `devices:` key of `config.yaml` and every room, and gives the change to the SDK. `presets` removes every preset. `devices` also removes every layout of `stages.json` and the settings of `dreamview.json`. `wifi` deletes the saved network. `remote` deletes the studio ID, the key and the actions of remote access, and closes the link. `autopilot` deletes every program and stops the one that runs. The other keys stay, without their comments. The API key and the sharing switch stay. With no key, 400. |
| any other path | a file of the web UI: the copy in the binary, or the directory that `--web` names. A file of the binary carries an `ETag` and `Cache-Control: no-cache`, and a request with a matching `If-None-Match` gets 304 |

## Transitions

The firmware fades nothing on `lan`. With `"transition": true` and a
`transition_ms` above 0, `POST /api/apply` reads the status of each light,
answers, and sends the change as steps in the background. A step sends one
command, 50 ms apart, or the command gap of the light when it is longer.
Each command to a light waits its command gap behind the last one:

- A brightness and a solid color ramp from the status to the change. Two
  whites ramp in kelvin. When the brightness and the color both move, the
  steps take turns between them.
- From a solid color to a scene, a drawing or a paint of zones: the color
  ramps to the main color of the look, and the light then takes the look.
  The main color is the color that most cells of the drawing or of the
  zones are near, or the palette of the scene in the cached library, turned
  by its `hue`.
- A music effect, a scene with no palette, a look after a look of its own,
  a change between a color and a white, or a solid color after a look: the
  light dims to its lowest level in half the time, takes the change, and
  comes back up in the other half.
- A power on sets the lowest level, turns the light on and ramps up. A
  power off ramps down to the lowest level and turns the light off.

Rules:

- The server keeps the level before a power off with a transition, in
  memory. The next power on from `POST /api/apply`, with or without a
  transition, comes back to it. A brightness in a change replaces it. The
  status of a light that is off gives that level.
- During a transition, `GET /api/devices/{id}/status` gives the target of
  the change, not a value in between.
- Each change of a light stops the transition that runs on it: a request of
  `POST /api/apply` and a Stage scene that takes the light.
- A light that does not answer its status, and a change that has nothing to
  ramp, go at once. A light that fails a step takes no later step, and the
  answer of the request does not report it.

## Errors

A route that fails on the SDK answers `{ "error", "code" }`. `code` is the
stable code of the SDK error, and the HTTP status follows it:

| `code` | Status |
| ------ | ------ |
| `no_mode_available`, `mode_unavailable`, `unreachable`, `unknown_device`, and `io` when the system finds no route to the device, or when the device goes silent while its `ble` link opens: the device does not answer now | 503 |
| `shut_down`, `stream_closed`, and `released`: a catalog update or a reload closed the SDK during the request | 503 |
| `no_radio`: the machine has no Bluetooth radio, the radio is off, or the Bluetooth service of the system does not answer | 503 |
| `port_forbidden`: the system forbids the reply port of `lan`, as in a port range that Windows reserves | 503 |
| `no_such_target` | 404 |
| `target_not_understood`, `ambiguous_target` | 400 |
| `out_of_range`, and the other codes of the `codec` category: the command cannot be built | 422 |
| `rate_limited` | 429 |
| `api`, `provision_refused`: the device or the API answered with a refusal | 502 |
| `config`, `env`, `local_devices`: a file cannot be read | 500 |
| the other codes of the `config` category: the configuration does not allow the request | 409 |
| any other code | 500 |

A client on the network with no valid cookie gets 401 and
`{ "error", "code": "access_code" }`: see [Access code](#access-code).

