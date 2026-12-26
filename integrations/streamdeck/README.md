# Stream Deck plugin

Keys for an Elgato Stream Deck that control your lights through Studio. The
plugin runs on macOS and Windows, and calls the API of `govee-server`
([`../../docs/server.md`](../../docs/server.md)). It holds no protocol logic
and no device data.

## Actions

| Action | A press |
| ------ | ------- |
| Lights On / Off | Turns off every light when one is on, else turns on every light that answers. The settings keep On alone or Off alone, and take one room in place of the home |
| Brightness Down, Brightness Up | Moves every light that is on to the next multiple of the step, 10% by default. The key shows the mean level |
| Color / White | Turns on the lights of the home or of a room, with one color or one white. A light takes the white of its range that is nearest, and a light with colors alone takes white as a color. A light with no such look stays as it is |
| Play Scene | Plays a scene of the Library, basic or Stage. A second press pauses or resumes a scene that the player holds |
| Play / Pause | Pauses every player that plays. With none, resumes the paused ones, else starts what is loaded. With nothing loaded, does nothing |
| Stop | Stops every player |
| DreamView | Starts Live on the screen or on the music, and stops it. A press while Live runs in the other mode changes the mode. The settings keep On alone, or Off alone, which stops both modes. The lights and the source of the sound are the ones of the Live page. A start stops the player of Studio: the music mode needs a sound from another app, or the microphone |
| Autopilot | Starts or stops a program. With no program chosen, the key takes the only program, and its Off stops every program |

A press shows the new state before the lights take it. When they do not, the
key shows the real state again. The keys also follow the changes that Studio
and its other clients make. A key shows the alert of Stream Deck when a
command fails. The reason is in the log of the plugin.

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

## Languages

The keys and the settings follow the language of Stream Deck: English, French,
German and Spanish. `<language>.json` in the plugin folder holds the texts,
by their English text for the settings. The build writes `en.json` from the
manifest. In another language, the keys and the settings show in English.

## Build and install

The plugin needs Stream Deck 7.1 or newer. The build needs Node.js 24 or
newer.

```sh
npm ci
npm run link
```

`npm run link` builds the plugin and links this folder into Stream Deck. Quit
and open Stream Deck after the first link. After a later change, the command
restarts the plugin only when the developer mode of Stream Deck is on
(`npx streamdeck dev`). Without it, quit and open Stream Deck again.

`npm run pack` writes the installer
`dist/com.gvetk.studio.streamDeckPlugin`.

`npm run build` draws the images of the keys in `icons.ts`, from the icons of
Studio (`icon.ts` and `pages.ts` in `apps/studio/src/components/icon/`). The
bundle takes the tint of a white from
`apps/studio/src/components/light/white.ts`, and `clamp` from
`apps/studio/src/core/math.ts`.

## Test

```sh
npm run build
npm run lint
npm test
```

The tests run the commands against a fake Studio, and the built plugin against
a fake Stream Deck too. They reach no light. `tools/qa-streamdeck.sh` runs every check.

`GOVEE_CONFIG` moves `config.yaml` alone. To test against a real
`govee-server` without a change to your own rooms and scenes, start it with
another `HOME`.
