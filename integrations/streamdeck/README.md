# Stream Deck plugin

Keys for an Elgato Stream Deck that control your lights through Studio. The
plugin runs on macOS and Windows, and calls the API of `govee-server`
([`../../docs/server.md`](../../docs/server.md)). It holds no protocol logic
and no device data.

## Actions

| Action | A press |
| ------ | ------- |
| Lights On / Off | Turns off every light when one is on, else turns on every light. A setting keeps On alone or Off alone |
| Brightness Down, Brightness Up | Moves every light that is on to the next multiple of the step, 10% by default. The key shows the mean level |
| Play Scene | Plays a scene of the Library, basic or Stage. A second press pauses or resumes a scene that the player holds |
| Play / Pause | Pauses every player that plays. With none, resumes the paused ones, else starts what is loaded |
| Stop | Stops every player |

The keys follow the changes that Studio and its other clients make. A key
shows the alert of Stream Deck when a command fails. The reason is in the log
of the plugin.

While Live is on, Studio refuses the commands to the lights, and the key shows
the alert.

## Connect to Studio

With no address, the plugin looks on this computer: the desktop app (port
4090), then `govee-server` (port 4080). When another program holds port 4090,
the desktop app takes a free port, and the plugin does not find it.

For Studio on another computer, switch sharing on in its Mobile page. Then
open the settings of a key, open "Studio on another computer" and type the
address. When Studio has an access code, the settings ask for it. The plugin
keeps the access cookie in its Stream Deck settings, and not the code.

## Build and install

The plugin needs Stream Deck 7.1 or newer. The build needs Node.js 24 or
newer.

```sh
npm ci
npm run link
```

`npm run link` builds the plugin, links this folder into Stream Deck and
starts the plugin again. `npm run pack` writes the installer
`dist/com.gvetk.studio.streamDeckPlugin`.

## Test

```sh
npm run build
npm run lint
npm test
```

The tests start the built plugin against a fake Stream Deck and a fake Studio.
They reach no light. `tools/qa-streamdeck.sh` runs every check.

`GOVEE_CONFIG` moves `config.yaml` alone. To test against a real
`govee-server` without a change to your own rooms and scenes, start it with
another `HOME`.
