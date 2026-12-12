# Remote access

Remote access lets a web page outside the LAN run an action of Studio. The
server opens a WebSocket link to a relay. The web page sends a request to the
relay, and the relay passes it to the server. The relay knows no action: the
server decides, and answers.

The relay of the repository is `wss://lv.gvetk.com/v1/studio`. A connection
to it needs a studio ID and a key, which the operator of the relay gives on
request at contact@gvetk.com. With no ID or no key, the server opens no link.

## The parts

| Part | What it does |
| ---- | ------------ |
| `govee-server` | Opens the link, keeps the actions and their limits, runs an action. |
| The relay | Checks the studio ID and the key, passes a request to the linked server, sends the answer back as a stream. |
| The web page | Sends the studio ID and the ID of an action, and shows the answer. |

The server sends an action through its own API in process, as a Studio tab
does. The checks, the player and the events of `/api/events` are the same.
Remote access adds no work to the send path of `lan`.

## Settings

The Remote access page of Studio changes them. They are in the `remote`
part of `server.json`:

| Key | Value |
| --- | ----- |
| `enabled` | The switch of the link. Off by default. |
| `studio_id` | `st_` and 16 to 64 lowercase letters or digits. Public. |
| `key` | `sk_` and 32 to 128 lowercase letters or digits. Secret. |
| `relay` | Optional. A `wss://` address, or `ws://` on a loopback host for a test. |
| `actions` | The actions, 64 at most. |
| `single` | Default `true`. While a show plays, no other action starts: see the limits below. |
| `pause` | Default 0, 0 to 1440. The minutes from the start of any run to the next start of any action. |
| `verified` | The server sets it when the relay welcomes the link, and clears it on a refusal or a change of the studio ID or the key. Studio shows the actions only when it is set. |

No route answers the key. A backup holds it. With a key saved, the server
writes `server.json` with the permissions `0600`. Only a client on the
computer of the server can read or change remote access: the ID of an action
is enough to run it.

## Actions

An action has an `id`, a `run`, `single` and `pause`:

```json
{
  "id": "8f4e55c8-0aeb-452f-8ec6-8dde81d91bd0",
  "run": { "kind": "stage_scene", "track": "rain", "scene": "storm" },
  "single": true,
  "pause": 5
}
```

The server gives the `id`, a random UUID (version 4). A web page sends it to
run the action. Delete the action to cut off a page that holds its ID.

| `run.kind` | Fields | What it does |
| ---------- | ------ | ------------ |
| `basic_scene` | `scene` | Plays the basic scene, as a click on its card does. |
| `stage_scene` | `scene`, optional `track` | Loads and plays the Stage scene. |
| `track` | `track`, `repeat`, optional `room` | Plays the track alone on the player of `room`, or of the default audio output. |
| `stop` | optional `room` | Stops each player, or the player of `room`. |
| `pause` | optional `room` | Pauses each show that plays, or the show of the player of `room`. When no show plays or pauses there, the run fails with `idle`. |
| `power` | `on`, optional `room` | Turns on or off each light that answers, or each light of `room`. |
| `brightness` | `level`, 1 to 100, optional `room` | Sets the brightness of each light that answers, or of each light of `room`. |

A light that does not answer gets nothing. The firmware value range of a
light applies: a level out of its range is a failure of that light. A
`room` that is gone fails the run with `missing`. The player of a room is
the player of its audio output: the rooms on one output share it.

While an Autopilot program runs, an action takes what it changes, as a
change from Studio does: see
[`autopilot.md`](autopilot.md#users-and-the-program). A basic scene leaves
the Stage scene of the program on the other lights.

The limits of an action:

- `single` (default `true`): the server refuses a run while the last run
  plays. It applies to a timed action: a Stage scene, a track, and a basic
  scene with a track. On any action, `false` also sets aside the `single`
  setting of remote access. Studio shows the switch on a timed action, on
  `stop` and on `pause`, and adds `stop` and `pause` with `single` off.
- `pause` (default 0): the minutes from the start of a run to the next
  start, 0 to 1440.

The `single` setting of remote access (default `true`) adds a limit for all
the actions. The server refuses an action while one of these is true:

- A timed action starts.
- The player plays or pauses a show, whatever started it.

The reason is `busy` in both cases, for every kind of action with `single`
on, `stop` and `pause` included. Two actions that are not timed do not hold
each other.

The `pause` setting of remote access (default 0) applies to every action,
timed or not. It counts from the start of the last run of any action. A
request before the end gets `cooldown` with the longer of the two waits.
An action with a `pause` of 1 minute or more, and less than the setting of
remote access, keeps its own pause only. A `pause` of 0 keeps the setting.

The server keeps the limits in memory. A restart clears them.

## The link

The server opens the link when `enabled` is on and the studio ID and the key
are set. After a fault, it opens it again after 1 s, then a delay that
doubles up to 60 s. The relay sends a ping every 30 s. A link with no frame
for 75 s is dead.

1. The server sends `{"type":"hello","studio_id":"...","key":"...","version":"<server version>"}`.
2. The relay answers `{"type":"welcome"}` within 10 s, or closes the link.
3. The relay sends `{"type":"run","id":"<request id>","action":"<action id>"}`.
4. The server sends zero or more `{"type":"event","id":"...","data":{...}}`,
   then one `{"type":"end","id":"...","data":{...}}`.

The close codes of the relay:

| Code | Meaning | The server |
| ---- | ------- | ---------- |
| 4001 | The studio ID or the key is not valid. | Stays closed until the settings change. |
| 4002 | A newer link of the same studio ID replaced this one. | Stays closed until the settings change. |
| 4003 | The relay did not understand a message. | Stays closed until the settings change. |
| 4004 | The relay revoked the studio ID. | Stays closed until the settings change. |
| other | | Opens the link again after the delay. |

## The answer

The `data` values carry a state, counts and reasons. They carry no name,
address or error text of a light.

| `state` | Fields | When |
| ------- | ------ | ---- |
| `started` | | The server admitted the run. |
| `progress` | `done`, `total` | A light of a basic scene, `power` or `brightness` answered. |
| `done` | `ok`, and for lights `lights`, `applied`, `offline`, `failed` | The run ended. `ok` is `false` when a light failed, or when no light answered. |
| `refused` | `reason`: `unknown`, `busy`, `cooldown`. With `cooldown`, `retry_after` in seconds. | The server did not start the run. |
| `failed` | `reason`: `missing`, `unavailable`, `error`, `idle` | The scene or the track does not exist, the player refused, or `pause` found no show. |

The relay adds its own states, for example `offline` when no server is
linked. The documentation of the relay gives them.

## Routes

`/api/remote` answers a client on the computer of the server only. A client
from the network gets 403.

| Route | What it does |
| ----- | ------------ |
| `GET /api/remote` | `{ "enabled", "single", "pause", "studio_id", "key_saved", "key_end", "relay", "verified", "status", "actions" }`. `key_end` is the last 4 characters of the key. `status` is `{ "state" }`, with `error` for `offline` and `rejected`. |
| `PUT /api/remote` | `{ "enabled", "single", "pause", "studio_id", "key", "relay" }`, each optional. An absent key keeps the value, `null` clears it. Opens the link again, and answers as `GET`. A value of another shape gets 400. |
| `POST /api/remote/actions` | `{ "run", "single", "pause" }`. The server gives the `id`. Answers as `GET`. |
| `PUT /api/remote/actions/{id}` | Replaces the action and keeps its `id`. |
| `DELETE /api/remote/actions/{id}` | Deletes the action. |

`status.state` is `off`, `connecting`, `online`, `offline`, `refused`,
`replaced` or `rejected`. `GET /api/events` sends `remote` with `status` at
each change, and `changed` with `what: "remote"` after a write and after a
change of `verified`.
