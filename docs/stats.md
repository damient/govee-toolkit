# Anonymous statistics of Studio

Studio sends anonymous statistics: the screens that the user opens and the
errors that the app meets. The statistics have no cookie and no IP address.
They go to `https://sts.gvetk.com/v1/e`.

## What Studio sends

The web UI makes three kinds of events:

- `view`: a screen opened. `p` is the route of the screen. An ID of a room
  or of a light in the path becomes `:id`, for example `/stage/:id`.
- `focus`: the window or the tab is visible again.
- `error`: an error of the web UI (`src: "ui"`) or a fault of the server
  (`src: "server"`). A fault of the server is an answer 500 of the API.
  Each message counts once per run.

Each event carries:

| Field | Content |
| ----- | ------- |
| `sid` | A random session ID. The web UI keeps it in memory and makes a new one after 10 minutes with no event. The faults of the server carry an ID of their own, new at each start of the server |
| `uid` | A random visitor ID that the server adds when it sends the event. It links the sessions of one installation, and an error to the screens before it. See [The visitor ID](#the-visitor-id) |
| `t` | The time at which the event occurred, in ms since 1970 |
| `p` | The route of the screen |
| `lang` | The language of the interface |
| `err` | For an error: the message, the stack of the web UI, and the file and the line |

Each batch carries the version of `govee-server`, the operating system and
the architecture of the server, the user agent of the browser, `desktop`
or `browser` for the shell, and `navigator.webdriver`.

Before an event leaves the computer, the web UI and the server clean it:

- A path under a home folder starts with `~`.
- An IP address becomes `<ip>`.
- A MAC address, and the ID of a light, becomes `<mac>`.
- A UUID, such as the name that macOS gives a Bluetooth light, becomes
  `<uuid>`.

## The queue

At the start, the web UI reads `GET /api/sts`. When `on` and `sending`
are both `true`, it posts each event to `POST /api/sts/events` of the
server, and does not wait for the answer. Otherwise it posts nothing: a
debug build of the server answers `sending: false`. When the server does
not answer, the event is lost, and the user sees nothing.

The server keeps the events in `stats.json`, in its settings folder
([`modes.md`](modes.md#where-the-files-are)). The queue holds 500 events and
7 days at most. The oldest events go first. A task sends the queue in
batches every 2 minutes. The events of one batch come from one browser.

| Answer of the endpoint | What the server does |
| ---------------------- | -------------------- |
| 2xx | deletes the batch |
| 400, 413 or another 4xx | deletes the batch, with no new try |
| 429, 5xx, no answer in 10 s | keeps the batch, and tries again after 1 min, then 2, 4, up to 1 h |

A failed send stays silent.

## The visitor ID

The server makes a random UUID at the first send, and keeps it in
`stats-id`, in its settings folder. It puts that ID on each event of a
batch, the errors of the server included. The web UI does not see the ID,
and `stats.json` does not hold it. The server deletes `stats-id` when the
statistics are off: at the switch, and at a start with the statistics off.
The next send makes a new ID.

## Turn the statistics off

Each of these stops the statistics:

- The **Anonymous statistics** switch of Settings in Studio. The setting is
  `stats` in `server.json`. Off, the server deletes the queue, its file and
  `stats-id`, and keeps no new event.
- `GOVEE_STATS=off` (or `0`, `false`, `no`) in the environment of the server,
  for the run.
- `DO_NOT_TRACK=1` in the environment of the server, for the run.

A release build sends: the desktop app, and `govee-server` from
`cargo install`. A debug build keeps and sends nothing, so `cargo run` and
`npm run dev` stay out. `GOVEE_STATS_URL` at compile time replaces the
endpoint, and an empty value turns the statistics off for that build.
