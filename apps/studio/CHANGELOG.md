# Changelog

Changes to Studio, the web UI in `apps/studio`. It has no release of its
own: `govee-server` and the desktop app carry it, and their changelogs name
the Studio version that each release carries. Settings shows the version.
The policy is [`../../docs/versioning.md`](../../docs/versioning.md).

## [Unreleased]

### Added

- Live: Screen can read the screen of this browser, for a server with no
  screen. Start asks for a screen, a window or a tab, and a stop of the
  share in the browser stops Live. The browser shares a screen only over
  https or on the computer of the server: on a page over http, a dialog
  explains it, and opens the page over https when the server has an HTTPS
  listener.
- Live: when the server cannot read its own screens, a warning beside the
  Screen picker says so in a tooltip, in place of an alert over the page.
- A server built with `GOVEE_NO_UPDATE_CHECK` turns off the update check:
  Studio asks GitHub nothing, and Settings shows the versions with no update
  button.
- Setup ends with an optional access code of 6 digits, typed twice so that a
  typo does not lock anyone out. A phone or a computer on the network then
  asks for the code once, on a lock screen, and keeps it. Settings > Access
  code changes or removes it, with the same two fields. The computer of the
  server never asks for it.
- Live: Music has a Mapping block, as Screen has. Per light keeps one effect
  on each light. Room runs the effect across the 3D room of Stage and
  links to the room in Stage. With Room, the view shows the 3D room
  without its screen, with the bands under it while Live runs, and
  Settings has a Direction select after Effect: Auto, Width, Depth,
  Height, From the center, Around or Random. While Live runs, the lights
  of the 3D room show the colors that they receive, as in the Scene view
  of Stage.
- Live: three effects of Music step once per beat, from light to light in
  Room: Chase, Ping-pong and Rotate.
- Live: the colors under the view show the light of each zone, not its
  byte. A dim zone that the light shows reads dim on the screen, and not
  black.
- Live, a new page in the sidebar above Stage at `/live`, with an icon of
  waves around a point, sends the colors of
  the screen or of the sound to the lights over `lan`. The view is on the
  left, and the settings and the lights in a panel on the right. Each
  block of the panel opens and closes by its title. Lights is closed at
  first, and its title gives the lights that answer over the lights
  that Live can take. Before the start, the page reads the state of
  each light, as Home does, and a green or gray dot on the right shows if it answers. The
  tooltip of the dot gives the state. The first block picks the
  room: all rooms, or one room whose lights Live takes. The room
  mapping of Screen uses this room, and all rooms keeps the grid. Each light shows its SKU.
  A Settings block holds the effect, the palette, sensitivity, speed and
  brightness in Music, and saturation, smoothing,
  brightness and black borders in Screen. The title stays Live in
  both modes. Large Music and Screen tabs sit
  above the panel, with a round play button that turns to stop. Music takes the system
  audio, listed once, or a microphone, one of twelve effects (Pulse,
  Level, Flash, Keys, Sweep, Bloom, Glide, Mosaic, Orbit, Sparks, Ripple,
  Bounce), a palette of 1 to 8 colors, sensitivity and speed, and shows
  the bands that it hears while it runs
  (before the start, a block says where they show).
  Screen takes a display and maps it with a grid over a live thumbnail,
  or with a room of
  Stage and the TV placed in it. A room with no TV shows a button that
  opens the room in Stage. The room, the audio source, the mapping and
  the display sit on the line of their block title. Edit opens the room
  in Stage, and the back arrow there returns to Live. Saturation, smoothing and black
  borders tune the colors. Each light shows its state, and a light that
  takes power and brightness alone over the network shows No color. Before
  the start, a box beside each light adds it to the run or takes it out,
  and the grid shows the lights picked. A change of room picks every light
  of the room. While Live
  runs, a card for each light shows its live colors and its SKU under
  the view on the left. While Live is on, the pages
  that send to the lights show a cover with Stop, and a refused change
  gives a toast with Stop.
- A palette button beside the colors of Live Music opens ready-made
  palettes: seasons, holidays, themes and shades of one hue, with a choice
  of 2 to 8 colors for each. The colors come in a mixed order, so that two
  neighbors differ. Apply replaces the palette, and each color stays editable. The
  pills of the modal take the look of the scene color choices of Home.
- The grid of Live Screen follows the theme: white with dark lines and
  numbers in the light theme, dark in the dark theme.
- The tools and the list of the lights under the grid of Live Screen
  sit in a card.
- The grid of Live Screen lists the lights under the screen, each
  with a color of its own and a strip of its zones that shows the zones
  placed. A click on a light picks it with all its zones, and a drag on
  its strip picks part of them. While a light is picked, its cells show
  on top with their zone numbers, the cells of the other lights show
  faded with no number, and Erase erases its cells alone. A second click
  on the light shows every light again. The grid and the list of the
  lights fill the width of the view and the height of the window: the
  grid takes the space that the window gives, and the list keeps a
  minimum height and scrolls. Each light takes one line: its name, its
  strip and its count of zones placed.
  Each cell shows its zone numbers. The arrows and
  Reverse show while a light is picked. A drag on the screen spreads the zones
  over a box, and a second box moves them. Four arrows place the light
  along a side of the screen, clockwise, and Reverse
  runs its zones the other way. The pointer on a cell frames its zones
  on the strip, and the pointer on a zone frames its cells. Undo and Redo, also with Cmd+Z and
  Shift+Cmd+Z, take back each change of the grid. Clear all empties the
  grid. These tools sit centered under the grid. While Live runs, the
  grid shows the screen alone, with the cards of the lights right under
  it. The grid size sits in the Mapping block of the panel while Grid
  is the mapping.
- The room editor of Stage takes a TV: a black block with its screen on
  one side. Its size is a diagonal in inches and a ratio, its depth is
  fixed, and a turn moves its front a quarter of a turn.
- The desktop app on macOS asks for Screen Recording, System audio
  recording and Microphone at the first visit of Live, one step
  each, and the page shows a line when the mode needs a permission
  that is off.
- Studio sends anonymous statistics: the screens opened and the errors met.
  The switch is in Settings: see [`stats.md`](../../docs/stats.md).
  When the statistics are off, or the server does not send them, the page
  posts no event. The route is `/api/sts`.
- Settings has a contact line, under the cards and above the versions.
  The address opens the mail app.
- Stage: the room editor has an Audio output section, after Room, with a
  select that lists the audio outputs of the computer. A room
  with its own output plays its show at the same time as the other
  rooms. The rooms on the default output take turns.
- Autopilot: programs in different rooms run at the same time. The list
  shows one line per program that runs, each with its own Stop, and the
  page of a program acts on that program alone: Play of a scene, Give
  back and the Room level. A line shows the lights that a program started
  later holds, and when another program holds the shared audio output.
  Home shows one alert per program that runs, under the rooms and the
  actions. Start on a program asks first when another program runs in
  its room, and names the program that stops.
- The player bar shows one line per player that plays or pauses, each
  with its own buttons. With more than one line, each line names its
  room. Space plays or pauses the player that changed last. The Stage
  editor, Home scenes with music, Stage favorites and pads play on the
  player of the room of the scene.
- Stage: the page of a room has a Delete button, before Save. It asks
  first and lists what goes with the room: its Stage scenes, its Home
  scenes, its Autopilot programs and the pads of those scenes. A program
  or a scene of the room that plays stops. Delete in the menu of a room
  on the Rooms step of Setup does the same, at once.
- Autopilot: a page that lists the programs, with New program in the
  title, a card for the switch of the schedules, and one line for the
  program that runs, with what shows now and Stop. Play, on the right of
  a program, starts it with the switch on or off, and a click on the
  program opens its page, at the full width of the view. That page shows
  the name, the room, the base scene and the transition in a card, then
  the schedules, the random scenes, each field with a help badge, and the
  timed scenes. Each scene has Remove, which asks first, and Play, which
  plays it to test it: while the program runs, the program shows it for
  the length of the row and goes on, also before a save. An alert with Stop says when the program runs. Delete is in
  the title.
  While the program runs, its page lists what was taken over, by hand or
  by remote access, with its lights and Give back, and a Room level
  slider. The program goes on with the other lights. The line of the
  program that runs shows how many changes hold lights.
- A basic scene from Home, Pads or remote access leaves the Stage scene of
  an Autopilot program on the other lights.
- Remote: the card of an On, Off, Brightness, Track, Stop or Pause action
  has a Room select, beside Pause. All rooms is the default. A track with
  no room plays on the default output.
- Remote: on a narrow card, the ID and the trash go to a line under the
  name of the action.
- Home: the form of a new scene lists the lights shown that answer, with
  their SKU, each checked, so a scene can hold some of the lights only.
  Update opens the same form, with the lights of the scene checked. A light of the scene
  that does not answer keeps its saved state. A play changes the checked
  lights only.
- Home shows an alert while an Autopilot program plays, with a link to
  Autopilot and Stop.
- Remote, a full-width page of the navigation, for remote access. Until
  the relay accepts the studio ID and the key, the page says what remote access is for, how to ask for early
  access, and takes the ID and the key. Then it shows the switch of the
  link on one line, with Edit, Cancel and Reset for the ID and the key, its
  state, and one card for each action that a web page can run, two to a
  row on a wider screen. A modal
  adds an action. Each card shows the end of the ID to copy, one run at a
  time, and a pause in minutes.
- Remote access: an action can pause the player. It works while a track
  or a scene plays. Stop and Pause show "One at a time",
  off by default.
- Remote access: "All actions" holds "One action at a time", on by
  default, and a pause in minutes. The limits of an action win over them.
- Settings > Reset also resets remote access: the studio ID, the key and
  the actions.
- On Home, a transition button after the save button opens a slider from
  none to 3 s. A change of a scene, of the brightness of the lights shown,
  of the power, or of a light from Home, the Library or the panel of the
  desktop app runs over that time. Pads and Stage stay at once.
- On Home, while a basic scene of the room shown is active, the save button
  asks whether to update that scene with the lights shown or to save a new
  scene. A new scene opens the form.

### Changed

- Settings > Data exports one zip file with everything: the lights, the
  settings, the basic scenes, the pads, and the tracks, scenes and effects
  of Stage. An import of it brings back that exact state, and Restore
  undoes it. The JSON file of an older version still imports.
- Every action works from every device that opens Studio: Wi-Fi of the
  lights, statistics, catalog updates, export, import, reset and Remote. No
  button stays disabled on a device that is not the computer of the server.
- One empty block for every page with nothing to show yet: Home and Live with
  no light, the Library with no scene, Stage with no room, Autopilot with no
  program, Remote before the link. The page shows its title and the block,
  and nothing else. Each block says in two short sentences what the page
  gives and how to start. The block has the same width on every page, and
  the same gap under the title.
- Mobile shows its card under the title, with the gap of the empty block.
- A computer that opens Studio from the network gets the welcome and then
  the setup while the server knows no light, as a server with no screen
  has. A phone still goes straight to Home.
- Shorter and plainer texts: the errors, the hints of the light panel, the
  setup, Stage and Autopilot, the status of Remote, and the search field of
  Home. "relay" and "SKU" leave the screens, and "govee-server" stays only
  in the update command.
- The rooms step of the setup ends with Continue, which opens the new access
  step.
- A basic scene plays in one request to the server, which runs the music
  and the lights. A light that the server does not reach shows a failure,
  and the other lights take the scene at once.
- The player bar follows each command of the page through the events of
  the server.
- Home shows the zones of a paint from the event, with no read of each
  light.
- The Autopilot card reads from the server which program holds a shared
  player.
- The Live preview keeps the last screen when a message carries none.
- The player bar reads the names of the tracks and the scenes once for
  every line, and Live draws a frame of the screen once, and not at each
  move of the pointer over the grid.
- The links to the Studio page of the site from an update (no file to
  download, or a check that failed) carry
  `utm_source=studio&utm_medium=app&utm_campaign=update`, so that the
  stats of the site count the visits from the app. The direct download of
  the desktop app does not change.
- The filled part of every slider, and a switch that is on, take a
  softer tone of the accent color. A switch and its label share one
  line on every page, the Live settings included.
- Every select, field of one line and button is 34 px high, on every
  page. The fields of Remote and Autopilot are smaller, and the selects
  are taller. Selects and fields have no fill, only their border, like
  the buttons.
- The room editor of Stage draws the dashed line down to the floor for
  the selected light or block only.
- Pads moves into Stage and leaves the sidebar. The Stage list shows the
  grids in a Pads section, between Stages and Scenes, and the plus of the
  title adds a grid. A grid opens at `/stage-pads/<grid>`, and its back
  link goes to Stage.
- Stage: in the room editor, a selected light or block shows a back
  arrow on the left of its name in place of To place. Its actions are on
  the right of its name, and the fields of Position and Size are under
  their title.
  The side panel is wider.
- Stage, Remote and Mobile show at any window width on a computer. On a
  phone, and for Stage and Mobile on a touch tablet, the page says that
  it is not available on mobile.
- Settings has a page title with its icon, as the other screens do.
- Every switch with a label shows the switch first and the label after
  it: the forms, the panel of a light, Autopilot, Remote, Mobile and the
  rejoin page.
- Stage: the plus of the title opens a menu with New scene and New room.
  New room opens an empty room, and Save creates it. In the editor of a
  room, the plus of To place opens the list of the lights of the room in
  the card, and the name in the title is a field, as in Pads. Save
  keeps the name, the lights and the layout together. The cards of the
  rooms lose their menu.
- The question before a leave with changes that are not saved is one for
  every page, and Stay is its main button.
- The title of a page shows the same icon as its entry in the navigation.
  The cards of the Pads list show it too.
- The title of a page shows at once and keeps its place while the page
  loads, with or without buttons.
- In every modal and every bubble, the main button comes last. With no
  field, the focus goes to the button that Esc answers.
- The Live page is now Pads, at `/pads`. Its grids stay.
- Pads lists the grids as cards, and a click opens one at `/pads/<grid>`.
  The page of a grid has a back link and Edit in place of the tabs. Add
  opens a new grid in Edit mode, and Save creates it. Delete goes back to
  the list.
- A Stage scene shows black at its start and at its stop only in the editor
  of the scene. From Home, Pads or remote access, the lights go from their
  look to the scene and back. With a transition set on Home, the scene
  comes in from the look of each light over that time, and at the stop the
  lights go back to it over the same time.
- The track of every slider has the height of its knob.
- On Home, the search comes before the save button in the bar.
- On Home, the banner of a new version sits under the bar, before the
  favorite scenes.
- The rail has larger icons and labels. After Stage, a gap comes before
  Autopilot, Remote and Mobile. Settings stays at the foot. The tab bar
  of a phone shows Home, Library, Autopilot and Settings, with no More
  menu. Pads still opens on a phone from its address. The title of a
  page that shows its own name starts with the icon of the page, and
  Mobile has a title.
- Every button has the small size. A button that needs more weight takes
  the new large size.
- On a phone, every row of tabs is a select: the rooms of Home, the
  sections of the Library and of Stage, the grids of Pads, the theme, the
  choices of a music effect and the tabs of the panel of a light.
- A click on the tab of the Library section that is shown, or on Library
  in the navigation, goes back to All.
- Pads shows the columns of the grid on every screen. On a phone, upright
  or on its side, the grid takes the width of the screen, and a pad shows
  its art and the badge of its kind, without its name.
- On a phone, Home shows the favorite scenes in one row that scrolls
  sideways, and the Library shows one such row for each section, with
  6 cards before See all. A play keeps the scroll of the row. The tools
  of the bar go to a list under an Options button, beside the power
  button, with short names and no tooltip. In that list, the search
  field and the sliders open under their row, with no frame of their
  own.
- The tools of the Home bar show the short names in their tooltips
  ("Save as scene", "Brightness", "Refresh"). The search field and the
  sliders of Brightness and Transition open in one kind of bubble, and
  the Search button stays lit while a search filters the lights. The
  form of a new scene opens in a modal.
- On a phone, Settings shows the name of the Wi-Fi network beside its
  title, and the buttons on a line of their own, on the right.

### Fixed

- The text of a help tooltip wraps inside the tooltip. In a label cut
  on one line, as in the panel of Live, it ran out of the box.
- Remote: in French, the name of an action puts a space before the colon.
- A tooltip near the right edge of the window no longer shows as a
  narrow column: it takes its full width and moves left.
- A page that opens after Pads shows at once. Pads reads no state of
  the lights: a light that did not answer held up the next page for
  about two seconds. The On and Off pads ask the server in one request
  which lights it reaches, and send to those, as fast as Home.
- A basic scene starts faster from every page. The lights that take the
  same change share one request, and a light that the server does not
  reach waits for no read of its state.
- The tray panel shows each light as it answers, and a new opening
  cancels the reads of the last one.
- A light that fails a change from the Pads On and Off pads, or from the
  power and brightness of the tray panel, gets a toast, as on Home.
- Library, Home, Pads and the tray panel mark a scene or a track with the
  same rules. A Pads scene with music stops being active when its track
  stops. A track under a Stage scene with no music is active in the
  Library too, and a press pauses it. The tray panel shows Pause on a
  scene that waits.
- A second press on a pad or on a scene of the tray panel waits for the
  first, as on a card of the Library.
- A failed reload keeps Remote and Autopilot on the screen, as the
  Library. The next change reads them again.
- Stage shows the scenes that another window adds, renames or stars.
- A basic scene from Pads changes the lights at once, with no
  transition, as the On and Off pads.
- On a touch screen, one tap plays a card of the Library or of the
  favorites, and one tap searches a light in the setup. The play icon and
  the menu of a card show on hover only. A card that plays shows Pause.
- A phone or another computer that opens Studio from `govee-server` goes
  straight to Home. The welcome shows only on the computer that runs the
  server, as with the desktop app.
- The color of a slider stops at the center of its knob at every value.
- A basic scene keeps the scene of the device, the music effect with its
  settings, and the paint of zones that each light shows at the save, and
  plays them again. A scene saved before keeps the color of the light only:
  save it again.

## [0.5.0] — 2026-12-08

### Added

- In the desktop app on macOS, the welcome asks for the Documents folder
  and for Bluetooth in two steps of its own, before the first use. Each
  step has a button that opens the page of System Settings.

### Fixed

- A phone that connects to the desktop app opens Home, not the welcome.

## [0.4.0] — 2026-12-07

### Added

- Stage (`/stage/<room>`): place the lights of a room in 3D, with furniture,
  the joints of a strip and the turn of a lamp.
- Stage Live (`/stage-live/<room>`): edit a scene on a timeline over the
  music while the room view plays it. See
  [`docs/stage.md`](../../docs/stage.md).
- The timeline of Stage Live has the keys of a video editor and a magnet.
  The "?" key lists the shortcuts.
- A Stage scene plays with music or with a duration of its own, in one of
  two modes: "Real-time effects" or "Commands and scenes".
- A scene of commands has one row per light, with cues that set its power,
  color, drawing or scene.
- Stage lists the effect modules. Import takes MP3, WAV, FLAC, OGG, M4A,
  `music.json` and `.luau` files.
- Stage shows a warning button while a light does not answer or an effect
  stops.
- Live plays the Library from a grid of pads, by click or by keyboard. A pad
  holds a scene, a track or an action: On, Off, Pause or Stop.
- The Library lists your scenes, presets and tracks as cards. A click plays
  the item.
- Home saves the lights shown as a scene, with a track if you want one.
- A scene can be a favorite: it shows on Home and in the menu bar panel.
- The last scene played keeps a border on every device. A second click
  pauses or resumes its music.
- A player bar at the foot of every page shows what plays, with a knob to
  seek. Space plays or pauses.
- The panel of a light has a Scenes tab: the scenes of its model by
  category, with icons, a filter and 12 color choices.
- The panel of a light has a Music tab: the effects of its model by name,
  with the controls of the effect that plays.
- Setup finds the lights in Bluetooth range and connects them to Wi-Fi.
- Settings keeps the Wi-Fi network of the lights, and "Update lights" gives
  them a new one.

### Changed

- The panel of a light opens as a drawer on the right, and marks one thing
  at a time: a color, the white, a drawing, a scene or a music effect.
- The scene form of Home and the preset form of the panel open in a bubble
  under their button.
- A card with a picture shows its colors over the whole card.

### Fixed

- A stop ends the scene: the player bar hides and no card stays active.
- Pages opened after Home show at once, and so does the save form of Home.
- On and Off in the menu bar panel answer as fast as on Home.

## [0.3.0] — 2026-11-29

### Added

- A full-screen welcome shows on the first start, and after five quick clicks
  on the version in Settings. On macOS, it opens the Local Network settings.
- In the desktop app, the welcome runs the first scan and waits for the answer
  to the network dialog of the system.
- An error shows a plain sentence with what to do, and the details under More
  details. A light that refuses a change says so in its own words.
- A failed action shows in a toast that names the light. An error toast stays
  until you close it, or until a new action on that light.
- `/panel` shows power and brightness for every light. The desktop app opens
  it from the macOS menu bar.

### Changed

- Every slider has the same knob, with the size of the native slider of macOS.
- After a scan that fails or finds nothing, the welcome and Setup scan again
  once when the window gets the focus back.

## [0.2.0] — 2026-11-28

### Added

- The light panel has a Draw tab. It paints the LEDs on the grid of the
  device, or on a strip folded into rows. Black leaves a LED unlit.
- The light panel saves the Color or Draw tab as a preset. A Presets tab
  applies, edits and deletes the presets of the light.
- Home follows the changes that another Studio makes on the same server:
  lights, rooms and presets. Refresh updates every Studio.
- The bar of Home has refresh, a global brightness in percent and a card
  that opens the setup. On a phone, a dropdown replaces the room tabs.
- On Home, with no light on, the power button turns on every light shown
  that answers.
- A zone preset sets every zone at once.
- Studio checks once a day for a new release of the server or of the
  desktop app, and shows it on Home. Settings > Updates checks at once.
- Settings > Reset can reset the presets.
- Studio speaks French, German, Spanish and Italian. It takes the browser
  language until the user picks one in Settings.

### Fixed

- A fast drag of the brightness slider applies the last value.

## [0.1.0] — 2026-11-23

### Added

- Home shows one card per light of `config.yaml`, with its state, power,
  color and brightness. A light panel sets the color, the white, the
  segments and the gradient.
- Setup scans the network, then adds, renames and identifies the lights,
  and puts them in rooms.
- Settings holds the theme, the language, the network sharing, the backup
  and the reset.
