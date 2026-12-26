# Studio

The web UI of Studio, the app that controls the lights, in TypeScript with no framework. Two hosts serve
the same build:

- `govee-server` (`packages/rust/crates/server`), in a browser;
- the desktop app (`../desktop/`), in its webview.

The server that serves the page also serves the API, so the UI calls `/api`
on its own origin.

## Run

```sh
npm install
npm run serve
```

`serve` builds `dist/` and starts `govee-server` on <http://127.0.0.1:4080>.

`npm run dev` is the same page with a reload on every change in `src/`:

- A stylesheet change replaces the stylesheet in the page, without a reload.
- A change in `src/assets/locales/` loads the text again, without a reload.
- Any other change rebuilds `dist/` and reloads the page.

The dev server listens on `PORT` (4080). It starts `govee-server` on
`API_PORT` (4081) and passes every request to it.
The dev server stops when either port is in use, so only one dev server runs
at a time. It stops `govee-server` when it stops.

The fonts and the icon are in `src/assets/`. The build copies them to `dist/`.

## Layout

`src/` puts each file in a folder that gives its role:

| Folder | Content |
| ------ | ------- |
| `core/` | The modules that draw nothing: the API, the text, the preferences, the router, the theme. |
| `shell/` | The frame that `main.ts` mounts once: the rail, the navigation and the splash. |
| `components/` | The parts that two views or more use. Each part has a folder. |
| `pages/` | One folder per view. A part that only one view uses stays in the folder of that view. |
| `styles/` | The global stylesheets: the fonts, the tokens, the base rules, the logo and the controls that have no module. |
| `assets/` | The files that the page fetches: the text of the UI. |

A stylesheet sits beside the module that uses it, and the module imports it.
esbuild puts every imported stylesheet in `dist/app.css`, in the order of the
imports. `main.ts` imports `styles/` first. A page does not import another
page: move the shared code to `components/`, `shell/` or `core/`.
A rule that two pages apply has one source, which both pages call:

- The mark of a scene or a track: `core/marks.ts`.
- The reload of a page after an event: `core/reload.ts`.
- The lights that a change goes to: `reachableIds()` in `core/api.ts`.
- One change for many lights, with one request for each group of equal
  changes: `applyEach()` in `core/control.ts`.
- One color or one white for many lights: `core/look-all.ts`.
- The colors, the white, the zones and the scenes of a light:
  `components/look/`.
- The cards of a scene, a track, an effect and a preset: `components/cards/`.
- The form of a scene: `components/scene-form/`.
- The 3D view of a room, and its edit: `components/room-view/`.
- The toasts of the lights that failed a change: `failedToasts()` in
  `components/toast/toast.ts`.

## UI

- A splash screen stays until the server answers `/api/settings`. If the
  server does not answer, the splash stays and gives the reason.
- On the first start, the welcome covers the shell (`shell/welcome.ts`). It
  shows once in each browser, and once in the desktop app. In the desktop
  app, a step runs the first scan, which makes the system ask for the local
  network. Then Studio sends `POST /api/welcomed`. Five fast clicks on the
  version line of Settings show the welcome again.
- `/panel` is the menu bar panel of the desktop app, with no shell
  (`pages/panel/`): the player bar, power, brightness and color for every
  light, and the favorite scenes of Home and of Stage (`scenes.ts`). The page
  writes the height of its content as its title, and the desktop app sizes the
  panel to it. A link to `/open` shows the main window. The event
  `studio:panel` closes the colors and reads the lights again.
- The shell has a rail, with the logo above the navigation, and one view per
  space: Home, Library (scenes), Live and Stage (rooms in 3D, the scene
  timeline and the grids of pads). After a gap come Autopilot, Remote and
  Mobile. Settings is at the foot of the rail. The title of a view that shows its own name starts
  with the icon of the view.
- Each view has a path: `/`, `/settings`, `/setup`. `router.ts` routes the
  links with the history of the browser, so the back button and a reload
  keep the view. `govee-server` answers `index.html` for a path with no dot
  outside `/api`. The files of the build have absolute paths for this
  reason.
- Home shows the lights of `config.yaml` (`/api/devices`):
  - One card per light (`card.ts`). Each card asks its light for its state
    (`/api/devices/{id}/status`). A dot on the icon is green when the light
    answers and gray when it does not.
  - When the light answers, the card shows a power button and the color.
    When the device file gives a range, the card also shows a brightness
    slider on the color bar, which sends the level while the knob moves. A
    light turned on is read again for its color. The bar of a light that
    plays a scene takes the colors of its color choice from the kept list
    of scenes, else the vivid colors of the icon of the scene
    (`pages/home/swatch.ts`).
  - Every change goes through `/api/apply`. A change goes to the light at
    once, with one request in flight at most (`core/latest.ts`). A change to
    a light that is off turns it on in the same request.
  - Home reads `/api/events` (`core/events.ts`), so a change that another
    Studio sends to the same server shows on the cards. A change to the
    rooms reads the rooms again, a change to the presets reads the
    presets, and a change to the device list reads Home again. Each write
    carries `X-Studio-Client`, so that a page skips its own events. The Refresh
    button sends `X-Studio-Share`, so the state that it reads shows on every
    page. A read when a card opens does not: just after power on, a light
    can still answer `on: false`. The open panel does not follow these
    events.
  - A card after the lights opens the setup. With no light, Home and Live
    show the block of `components/setup-first/`, which opens the setup. Settings also
    opens the setup.
- A click on a light that answers opens its panel (`panel/`), on the right of
  the page, or full screen on a phone (`components/sheet/`):
  - The head holds the power button. The body holds icon tabs: Color, Draw
    (or Segments), Scenes and Presets. The panel shows each part that
    `features` of the status gives for the mode that answered. The panel
    opens on the tab of what the light shows: the drawing, the scene or the
    color, from `drawing` and `scene` of the status.
  - Scenes lists the scenes of the library of the model that the light plays
    (`/api/devices/{id}/scenes`), in one fold per category, by name. The
    fold of the scene that plays opens, and a search opens every fold that
    matches. A field filters a long list. Each scene shows its icon
    (`/api/devices/{id}/scenes/{code}/icon`), and an icon that does not load
    goes away. The scene that the light shows is pressed. The browser keeps
    the last list of each light and shows it at once. The list of the server
    replaces it when it differs. With no kept list, the tab shows the
    loading dots until the list comes. An empty list, or a list that does
    not load, shows a card that asks for a connection to the internet.
  - Color and Draw each hold a brightness slider. A move of one moves the
    other.
  - Color holds the base colors and a chip that shows a color wheel. A
    second row holds the current color when no swatch has it, and the
    favorites. The white swatch sends the white temperature where the mode
    has one, and shows its slider.
  - The favorite button shows with the wheel, for a color that is not a base
    color or a favorite. A cross on a favorite removes it. The favorites are
    a setting of the server, so every client shows the same list.
  - Draw holds the LEDs or the segments, and the gradient. A color becomes
    the brush, and a cell that the selection takes gets the brush at once.
    With Shift, Ctrl or Cmd held, the selection stays, and a new color
    repaints it.
  - The status gives the last drawing and the last paint of the segments
    that the server sent, with the gradient.
- The bookmark button of the Home bar saves the lights shown as a basic
  scene (`save-scene.ts`, `components/scene-form/`, `core/basic-scenes.ts`). The
  scene keeps the power, the brightness, and what each light shows: the
  drawing on the screen, the paint of the segments, the scene of the device,
  the music effect with its settings, or the color or white. It also keeps
  an optional track, and Once or Loop.
  `govee-server` keeps it in `basic-scenes.json`:
  - A light that does not answer goes in with no state.
  - A scene with `favorite` shows as a card of the Library above the lights
    of Home (`favorites.ts`). The Library sets it from the menu of a card.
  - A play starts the track, then sends each light its state. A light that
    does not answer then gets nothing. The lights keep the state when the
    track ends.
  - The cards mark the scene played last, which `govee-server` keeps as
    `active`. A click on that scene while the player holds its track
    pauses or resumes the track. The card shows Pause while the track
    waits, and on hover while it plays.
- "Add preset" under Color and Draw saves the look of the tab and the
  brightness as a preset (`components/look/presets.ts`, `preset-ui.ts`, `preset-list.ts`).
  `govee-server` keeps it in `presets.json`:
  - The Presets tab shows while the light can apply a preset: a drawing or a
    segment paint of its SKU, and every color and white that its mode takes.
    A drawing applies only to a light with as many LEDs.
  - A click applies the preset. Its menu edits it or deletes it after a
    confirmation. An edit applies the preset and opens its tab with its
    values, and "Update preset" saves into it.
- The bar of Home (`bar.ts`) holds the rooms, then a search button, the
  save button, a transition button, a color button, a brightness button, a
  refresh button and a power button:
  - On a phone, a dropdown replaces the tabs of the rooms.
  - The search button opens a field for the name or the SKU (`tools.ts`).
  - The color button opens the colors, the favorites and the white of the
    light panel (`color-all.ts`). A pick goes to the lights shown that
    answer, and turns on the ones that are off. Each light takes the nearest
    white of its range. A light with color and no white temperature takes
    `#ffffff` for a white. A light with white alone ignores a color. A light
    that does not answer goes gray, with no error, as for the brightness.
  - The brightness button opens a slider in percent. The slider sends the
    level to the lights shown that are on, each in the range of its device
    file.
  - The transition button opens a slider from none to 3 s, which
    `govee-server` keeps in `server.json`. Each change that Home, the
    Library and the panel of the desktop app send carries `transition`.
    Pads and Stage send it off.
  - The refresh button reads the status of every light again.
  - The power button turns off the lights shown that are on, then turns back
    on these lights only. Studio keeps that list until a reload, or until
    the user turns a light on from its card or its panel. With no light on
    and no such list, it turns on every light shown that answers.
- Live (`pages/dreamview/`) is the page of DreamView, at `/live`. It sends
  the colors of a display, or a music effect, to the lights.
  [`docs/dreamview.md`](../../docs/dreamview.md) gives the server side.
  While DreamView holds the lights, `shell/dreamview.ts` covers the views
  that send to them.
- Pads (`pages/pads/`, at `/stage-pads` under Stage) shows a grid of pads. A pad plays a basic scene, a
  Stage scene or a track, or runs an action: On or Off for every light,
  Pause or Stop for the player. The server keeps the grids (`/api/pads`), so
  every client shows the same ones.
  - With no grid, an intro shows a small preview of a grid, a title and
    an Add button (`intro.ts`). Add makes a grid of 4 × 3 cells
    with a default name, and opens it in Edit mode.
  - In Play mode, the title is the name of the grid. The right of the title
    row holds a tab per grid, a pencil that opens Edit mode and a "+" that
    adds a grid. A click on a pad or its key plays it. A second press
    pauses a scene with music or a track, as in the Library. A Stage
    scene with no music plays over the track that plays alone, and a track
    plays under such a scene (`play.ts`). The keys are
    the first four rows of the keyboard, by the place of the key
    (`keys.ts`).
  - Edit mode changes a draft of the grid. The title becomes a field for
    the name. The right of the title row holds Size, Delete, Cancel and
    Save. Delete asks first. Save writes the draft, and Cancel drops it.
    The page asks before it leaves a draft with changes.
  - In Edit mode, a panel on the right of the grid lists the items that no
    other pad of the grid plays (`panel.ts`). A click on a cell selects it,
    and a click on an item puts the item there, or in the first empty cell
    with no selection. The selection then moves to the next empty cell. An
    item dragged onto a cell goes there, a pad dragged onto a cell swaps
    the two cells, and a pad dragged onto the panel leaves its cell
    (`drag.ts`). The trash of a pad empties its cell. On a phone, the panel goes under the grid.
  - A pad whose scene or track the Library holds no more shows as missing.
  - A tablet shows 5 columns at most, and a phone 3. A wider grid wraps its
    cells onto more rows, in their order. The keys stay those of the grid.
- `/setup` has no entry in the navigation. Its first step shows the
  lights of `config.yaml` at once (`/api/devices`), and runs a `lan` scan
  in the background (`/api/scan`). It shows one card per light
  (`components/light/card.ts`), in two groups: the new lights, and the lights of
  `config.yaml`. While the scan runs, a light of `config.yaml` shows a
  wait mark. Then a light that did not answer shows as offline. A card shows the
  icon of its family, and its name or its SKU. A card selects the light,
  renames it and identifies it (the walk of `govee identify`: green for
  some seconds, then off). A rename stays in the page until Continue
  (`find.ts`). Continue writes every entry in one `PUT /api/devices`:
  `config.yaml` keeps each selected light and loses each light of
  `config.yaml` that is not selected. Then it goes to the second step,
  `/setup/rooms` (`rooms.ts`). A scan that finds no light and
  a `config.yaml` with no device show how to make a light answer. On a
  phone, the steps show as "1 / 3". A done step links to its page.
- The second step reads the lights of `config.yaml` (`/api/devices`,
  with no scan) and the rooms (`/api/rooms`). It shows every light on the left and one card per room
  (`room.ts`). A room shows its number of lights in a badge, and a menu
  renames or deletes it. A light goes into a room with a drag (`drag.ts`), or with a
  click on the light and then on the room. Enter and Esc do the same from
  the keyboard. A drag from the light list adds the light, and a drag from
  a room moves it. A light can be in more than one room, and a room can be
  empty. The card at the end adds a room. Continue writes every room in one `PUT /api/rooms` and goes
  to the third step.
  Delete in the menu of a saved room asks first, with the counts of `GET /api/rooms/{id}/links`, and
  sends `DELETE /api/rooms/{id}` at once (`deleteRoom()` of `components/room-delete/`). A new room leaves
  the page with no question.
  The drag uses the pointer events, so that a mouse and a touch use one
  path.
- The third step, `/setup/access` (`protect.ts`), offers an access code of
  6 digits (`PUT /api/access`). The user types it twice (`code/pair.ts`), and
  Finish stays disabled until the two match. Skip keeps the code that the
  server has, or no code. Settings > Access code changes or removes it
  (`settings/access.ts`), with the same two fields and no old code.
- When the server asks this client for the code (`GET /api/access`), the boot
  shows the screen of `shell/lock.ts` in place of the app. The right code
  loads the page again. An answer 401 with `access_code`, after a change of
  the code, also loads the page again (`http.ts`).
- The shared parts of a view:
  - `title.ts`: the head of a view. It holds an optional back link, the
    title, and content on the right.
  - `loading.ts`: the three dots of the logo in a wave, in three sizes,
    with an optional text on the right. `block` puts them in a card in the
    center of the free space, for a view that waits for its content.
  - `alert.ts`: a line in the flow of a view, with a tone: success,
    info, warning or error. The tone sets the color and the icon.
  - `notice.ts`: a centered card with an icon, a title, a text and
    actions. An empty result uses it.
  - `empty.ts`: the view of a page that has nothing to show yet. The page
    shows its title and this block, and no other content: Home and Live with
    no light, the Library with no scene, Stage with no room, Autopilot with no
    program, and Remote before the link.
  - `help.ts`: a "?" badge with a tooltip, on hover, on focus and on a
    tap. A view puts its hints there, not in a paragraph.
  - `menu.ts`: a button with three dots that opens a list of actions.
    The arrow keys move in the list. Esc, a click elsewhere and a scroll
    close it.
  - `tooltip.ts`: a tooltip on hover and on focus of a control. An icon
    button names its action there, not in a `title`.
  - `fault.ts`: the "More details" toggle of an error.
  - `toast.ts`: a message at the bottom of the screen. An error toast stays
    until the user closes it.
  - `range.ts`: a slider with the knob and the track that every slider shares.
  - `seg.ts`: a row of segments that picks one value. A phone shows a
    select in its place. With `again`, a click on the segment that is
    checked picks that value.
  - `button.ts`: a button with a text. The default size is the small one,
    `large` gives the larger padding and text.
  - `family.ts`: the icon of a device family. `build.ts` reads the icons
    from `src/icons/family/`.
- A view is full width. A view with `width: "narrow"` in `nav.ts`
  (Settings) centers its content at `--page-narrow` (720 px).
- On a wide screen, the button next to the logo sets the rail to icons
  only, and back. On a tablet, the rail always shows icons only. On a
  phone, the logo goes and the navigation is a tab bar with every view
  that a phone shows, except a page with `tab: false`. A click on the entry
  of the view on the screen runs its `reset` in `nav.ts`: Library goes
  back to All.
- A view can need a larger screen (`min` in `main.ts`): Remote needs a
  tablet, and Live, Stage and Mobile need a computer. A smaller screen leaves the view
  out of the navigation, and the view shows a note in place of its content.
- Mobile, on a wide screen only, shares Studio on the network and shows its
  address as a QR code for a phone or a tablet. The server keeps the
  choice.
- On a phone, "Add to Home Screen" opens Studio without the browser bars
  (`manifest.webmanifest`).
- Settings shows the versions of Studio, of `govee-server` and of the SDK
  below its rows. The server gives its two with the settings
  (`/api/settings`). `build.ts` reads the version of Studio from
  `package.json`.
- Settings sets the theme and the language. The theme is dark by default.
  "Auto" follows the system. The server keeps both choices (`/api/settings`),
  so every browser and the desktop app show the same ones. `localStorage`
  keeps a copy of the theme, which the script in `index.html` applies
  before the first paint, and the state of the rail of this screen.
- Settings > Data exports one zip file with the devices, the settings, the
  files of the work folder and the API key of the cloud mode when one is
  set, and imports it again. The file is
  `govee-toolkit-studio-<date>-<time>.zip`, in local time. A
  modal asks before an import replaces the files. While the server keeps the
  copies from before an import, Restore shows on the same row and puts back
  that configuration.
- Settings > Updates asks for the latest release at once (`update.ts` in
  `core/` and `shell/`). The source is the tags of the repository on
  GitHub: `desktop-vYY.M.N` in the desktop app, `server-vX.Y.Z` with
  `govee-server`. A modal gives the download for the system of the server,
  the `cargo install` command, or a link to the site when the request
  fails. Studio also asks once a day, keeps the answer in `localStorage`,
  and shows a newer release on Home, between the bar and the lights. A
  failure of the daily check shows nothing. The menu of the desktop app
  on macOS sends `studio:update` to open the same check.
- Settings > Reset opens a modal with a checkbox for the preferences, the
  device list, the presets, the saved Wi-Fi network and remote access, and
  All, which checks them all. A second modal asks for a confirmation. The
  page reloads after the reset.
- Settings > Anonymous statistics switches the statistics of
  [`docs/stats.md`](../../docs/stats.md) (`sts.ts`).
- `modal.ts` shows a modal dialog with a title, an optional text, an
  optional form and buttons, and answers the button that the user picks.
  An optional icon above the title centers the dialog.
  The caller reads the form after the answer. `ready` keeps the primary
  button disabled until the form holds a valid choice.
- An error shows as a plain sentence (`explain()` in `core/i18n.ts`). The
  technical text goes under "More details" (`more()` in `fault.ts`). A
  failed action shows in a toast (`toast.ts`).
- The text of the UI is in `src/assets/locales/<code>.json`. `en.json` is the
  reference: it gives the keys. A key that another file does not have, an
  empty text and a file that does not load show in English. A change of
  language shows the splash while the new file loads. Studio speaks
  English, French, German, Spanish, Italian, Dutch, Polish and Greek.
- Until the user picks a language in Settings, Studio takes the first
  language of `navigator.languages` that has a file, else English. In the
  desktop app, that list is the language of the system. A reset of the
  preferences goes back to it.

A view gets its content when the content works against the server, `lan`
first.

## Engines

The desktop app shows this UI in the webview of the system: WebView2
(Chromium) on Windows and WebKit on macOS. On Linux, and on a phone or a
tablet, the UI runs in a browser. Use only the CSS and JavaScript that
Chromium, WebKit and Firefox all support. Test in Safari as well as in a
Chromium browser: WebKit is the engine of the macOS app and of every browser
on iOS.
