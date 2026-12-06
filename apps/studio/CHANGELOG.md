# Changelog

Changes to Studio, the web UI in `apps/studio`. It has no release of its
own: `govee-server` and the desktop app carry it, and their changelogs name
the Studio version that each release carries. Settings shows the version.
The policy is [`../../docs/versioning.md`](../../docs/versioning.md).

## [Unreleased]

### Added

- On a computer, the rail keeps Stage and the mobile page at every width
  above the phone. A window that is too narrow for the page shows a card
  in the middle of the view that asks for more room. A touch tablet leaves
  the two pages out of the rail.
- A scene card of the Library has a star at the top left: a click adds the
  scene to the favorites or takes it out. A favorite shows a solid star, and
  the other scenes an outline star.
- In Edit mode, the panel of Live lists four actions first: On and Off
  for every light, Pause and Stop for the player. A pad holds an action as
  it holds a scene. As the power button of Home, On and Off skip a light
  that does not answer. While the player waits, the Pause pad shows Play
  and resumes it.
- The + button of Stage opens the form of a new scene, and has the round
  border of the tools of Live. The Library has no Import button, and its
  empty page asks for a scene from Home or Stage.
- A scene card of Stage has the star of the favorites. A favorite scene of
  Stage shows on Home and in the menu bar panel, after the scenes of Home:
  a click plays it, and a second click pauses or resumes it. On Home, its
  card shows the Stage icon, and a note when the scene has music.
- The menu bar panel of the desktop app lists the favorite scenes under the
  brightness, two per row: a click plays the scene, and a second click on a
  scene with music pauses or resumes its track. The player shows at the top
  while music plays or is paused. The panel takes the height of its content.
- A scene of Stage has a mode, picked with two buttons when it is created:
  "Commands and scenes" or "Real-time effects". A new scene is named
  "Scene #n" and starts with no music. A scene card shows its mode. In a scene
  of commands, the timeline has one row per light of the room, and each
  row holds the cues of its light: each cue is a block from its time to
  the next cue of the row, with a swatch of its look. Two cues of a light
  never share a time: a cue moves between its neighbours. Drag a cue to
  move it, click a row to add one, and delete, copy, paste, undo and redo
  as with clips. The inspector of a cue gives its name, its light, its
  time, and the controls of Home that the light takes: power, brightness,
  color, white, zones or drawing, the scenes of the device with their hue
  turn, and the gradient.
- The Scenes tab shows the color choices of the scene that plays, at the
  bottom of the panel: 12 choices, each with its colors. A press plays the
  scene in those colors. The panel opens on the choice that plays, and
  the swatch of the light card shows its colors.
- The panel of a light has a Music tab: the effects of its model, by name,
  in the language of Studio, or numbered when the model has no list. The
  effect that plays shows its controls at the bottom of the panel, in view
  however long the list of effects: the sensitivity, then the colors, then
  the rest. A frame effect gets the color picker of the Color tab, with a
  round "auto" button that lets the light pick the colors, and "Dynamic" or
  "Soft". An effect of the chunked transfer shows its own controls instead
  (a number of keys, a direction, a gradient and others) and a list of 1 to
  8 colors. A press on a color opens the picker in a bubble under it. An
  effect with a color control of its own, such as a background color,
  shows that control and no list. Each effect keeps its settings while the
  panel is open.
- The panel of a light marks one thing at a time: a color, the white, a
  drawing, a scene or a music effect. A pick in one tab clears the mark in
  the others.
- Setup opens on a "Lights on Bluetooth" section. Its search starts at once
  and lists the lights in Bluetooth range that support LAN Control and are
  not on the network yet. "Connect to Wi-Fi" gives a light the saved
  network, asks for it the first time, and reports whether the light
  answers on the network. Each section has its own "Scan again". A
  light card has an identify button that lights it over Bluetooth.
- Settings shows the Wi-Fi network for lights, with an Edit button.
  The reset can clear it.
- "Update lights" in Settings opens a page in two steps that gives the
  lights a new Wi-Fi network. The first step shows the fields of the
  network name and the password, and saves what changed. The second lists
  the lights of the configuration and selects the ones in Bluetooth range,
  with an identify button on each and an "All" switch. "Update Wi-Fi"
  sends the network to each light in turn, and two icons beside its name
  show each step: sent, then connected. At the end, "Done" goes back to
  Settings and "Retry" runs the lights that failed again. The second step
  opens the first when no network is saved.
- The panel of a light has a Scenes tab: the scenes of its model, by
  category, with a filter field. A click plays the scene.
- The panel of a light opens on the tab of what the light shows, and the
  Scenes tab marks the scene that plays. The tab shows while its list loads,
  and the last list of the light shows at once.
- The Scenes tab folds each category, by name. Each scene shows its icon.
  The bar of a light that plays a scene takes the colors of its icon.
- A scene unmarks the color of the Color tab, and a color or a drawing
  unmarks the scene. The color that the light shows has an orange ring.
- Live plays the Library from a grid of pads. A pad plays a basic scene, a
  Stage scene or a track, with a click or a key of the first four rows of
  the keyboard. A second press pauses a scene with music or a track. A tab
  per grid switches between them, the pencil opens Edit mode and "+" adds
  a grid. Edit mode changes a draft: the name in the title, the size, and
  each cell from a panel of the items that the grid does not hold yet, by
  a click or a drag. The trash of a pad empties its cell. Save writes the
  draft. With no grid, an intro shows a
  preview of a grid and the Add button. On a tablet or a phone, a wide grid
  wraps its pads onto more rows. A Stage scene with no music plays over
  the track that plays, and a track plays under such a scene.
- The timeline of a Stage scene has the keys of a video editor. Cmd or
  Ctrl and S saves, C copies, X cuts, V pastes at the playhead, D
  duplicates and B splits at the playhead. Alt and a drag moves a copy of a
  clip. Esc deselects. The arrow keys move the playhead by one frame, by
  one second with Shift, or to the previous or next edge of a clip or a
  section. Home and End go to the start and the end. Cmd or Ctrl and = or -
  zooms, and Shift and Z shows the whole scene.
- A magnet holds a dragged clip on a beat, the start of a section, the edge
  of another clip or the playhead. N or the magnet button turns it on or
  off, and Cmd or Ctrl during the drag moves the clip free.
- A double click on the name of a row of the timeline renames the row. A
  drag of the name moves the row up or down.
- A help button in the title of Stage, or the "?" key, shows the keyboard
  shortcuts of the page.
- Cmd or Ctrl and S saves the layout of a room in Stage.

- The player bar shows the name of a scene that it did not know at its
  first read.
- A Stage scene can play with no music: pick "No music" and a duration in
  Create a scene. The inspector changes the duration. The timeline shows no
  parts and no audio.
- The player bar has a knob: drag it to move in the track. Space plays or
  pauses the track of the player bar, out of a text field. It presses no
  button, scrolls nothing and takes the focus off the element.
- The card of a track that plays alone is active, like the card of a scene:
  a click pauses the track, and a second click resumes it. In Stage, the
  card of the scene that the player holds is active. When a Stage scene
  plays, the basic scene is not active, and the reverse.
- The Library lists your scenes, your presets and your tracks, with All,
  Scenes, Presets and Tracks segments. Each item
  is a card. All shows one row of each category, as many cards as the width
  holds, and a See all card opens the segment of that category. A click on
  a scene card plays the scene, and a click on a track card plays its audio
  alone, with no light. On hover, a light follows the pointer across the
  cards, and the icon turns to Play. The scenes of Stage show in Stage alone.
- Home: the bookmark button of the bar saves the lights shown (the room or
  All) as a scene, with their power, brightness, color, white and drawing.
  A light that does not answer goes in too. The scene takes a name, a track
  of the Library or an audio file to add, and Once or Loop. A button
  beside the music plays it in the browser. The Library
  plays it: the track starts, each light that answers gets its state, and
  the lights keep it when the track ends. The menu of its card edits the
  name and the music, and deletes it.
- A scene can be a favorite: switch "Favorite" in the save window, or pick
  "Add to favorites" in the menu of its card. Home shows these scenes as
  the cards of the Library, under a Favorite scenes label above the Lights
  label, and a click plays one. A star marks them in the Library.
- The card of a scene shows a picture made of the colors of its lights,
  as blurred spots. On hover, the Play icon shows over the picture.
- The scene played last has a border on its card, on every page and every
  device, and after a reload. A click on it while its track plays pauses
  the track, and a click again resumes it: the lights keep their state.
  Pause shows on the card while the track waits, and on hover while it
  plays. A music note after the name marks a scene with a track, and
  Home shows no star on its cards.
- The card of a preset shows its colors, larger than the card and blurred,
  and its SKU at the right of the name. A track card shows no duration:
  it shows a white note over blurred spots of neighbor hues, which its
  ID fixes, and Play on hover.
- The Play and Pause icons of the cards, the player bar and the scene form
  have round corners.
- The menu button of a card sits at its foot, on the right, and shows on
  hover in the place of the SKU or the music note. The name stops before
  it. The menu opens above the button when it fits there. On a touch
  screen, a long press on a card opens its menu.
- Stage lists the effect modules under the scenes, as cards that export
  or delete a module. An effect card shows its name alone.
- Stage: the + button imports files, or creates a scene with its name, its
  room and its music, and opens it. The menu of a scene card renames,
  duplicates or deletes it. The menu of a room card renames the room.
- Import takes an audio file (MP3, WAV, FLAC, OGG or M4A), with its
  `music.json` for the scenes of Stage, or a folder that holds them and
  their scenes. A `.luau` script adds an effect module. A module exports to
  its `.luau` file, and a track or a module goes to the trash.
- A player bar at the foot of every page shows the scene or the track that
  plays, its time, and Play, Pause and Stop. On a phone it sits above the tab bar.
- Stage, `/stage/<room>`: place the lights of a room in 3D, with blocks for the
  furniture, the joints of a strip and the turn of a lamp. The tools sit in
  the title row, beside a Save button. A leave with changes that are not
  saved asks first. The player bar hides on this page.
  A model of the LAN list in the `LED Bulbs` category draws as a bulb.
- Stage Live, `/stage-live/<room>`: edit a scene on a timeline over the
  music while the room view plays it. A select at the top picks the scene.
  See [`docs/stage.md`](../../docs/stage.md). The player bar plays it, and
  Space plays or pauses it. Drag the playhead, or the ruler,
  the parts or the audio, to move it. The wheel zooms the timeline about
  the pointer, and Shift with the wheel scrolls it.
- Stage Live: a leave of the page, or a close of the tab, stops the scene.
- Stage Live: the menu of the title holds "Send to the lights". When it is off,
  a scene plays in the room view only, also after a pause.
- Stage opens on the stages, one for each room, the scenes and the effect
  modules, as the cards of the Library: All, Stages, Scenes and Effects
  segments, one row of each in All, and a See all card. A click on a
  stage card opens `/stage/<room>`, and a scene card opens
  `/stage-live/<room>?track=..&scene=..`. A link keeps its query.

### Fixed

- A stop ends the scene: the player bar hides, and the scene that played
  loses its active mark on Home, in the Library and in the menu bar panel.
  This holds for a Stage scene and for a scene of Home with music.
- The menu of a scene card on the Stage page opens in full. The card cut
  it at its edge.
- The player names the scene of Home that plays, with the title of its
  track under it, as for a scene of Stage. It showed "Audio only".
- A scene of Home with music keeps its track where it is when the player
  already plays that track: a scene with no music in between leaves the
  music going, and the return to the first scene does not start it again.
- On and Off in the menu bar panel answer as fast as on Home: they go to
  the lights that answered, as on Home.
- The form that saves a scene from Home opens at once, also while Home
  reads the status of the lights. The music list fills when the library
  answers. The form read the scenes and the library first, and these reads
  waited behind the status reads, up to 5 seconds per light that does not
  answer.
- A basic scene with no music leaves a track that plays alone: it stops
  the player only when the player holds a Stage scene. It keeps a track
  that plays under a Stage scene too.

- Stop in the player bar works after a seek of a stopped player: the
  playhead of the timeline and the 3D view of Stage go back to 0. Stop was
  off as soon as the player was stopped.
- The lit view of Stage shows a strip as its line of pixels. It drew a
  strip bent at its ends as a filled white shape.
- The player bar follows Play, Pause and a seek from the Stage page.
- Stage: a bulb or a lamp in front of a strip draws in front of it.
- In the timeline of Stage Live, the playhead stays hidden under the
  names of the rows, on their borders too.
- In the timeline of Stage Live, a short clip takes the width of its time.
  It has no padding and no name, and it does not cover the next clip.
- A page opened after Home shows at once. Home stops the reads of the
  lights that do not answer when it closes, and these reads held the
  connections of the browser for seconds.
- A favorite scene played from Home changes the light cards below it to
  the state that each light took. Home showed the old state until a
  reload.

### Changed

- The scene button of Home and the preset button of the panel open their
  form in a bubble under the button, in place of a modal. On a phone, the
  bubble takes the width of the screen.
- The panel of a light opens as a drawer on the right, as the panel of
  Live: the page stays in view, a click outside closes it, and the card of
  its light takes a light orange border. The power button stays on the
  card, out of the head of the panel.
- A slider of the panel shows its label on the left and the slider on the
  right half of the row.
- The bookmark button in the head of the panel saves the look as a preset.
  It asks for the name in a bubble. Its icon, a bookmark with a plus, also
  marks the button of Home that saves the lights as a scene.
- A light card of Setup marks the selection with its border alone. The
  status dot is larger, the online dot takes the green of Home, and the
  offline dot is lighter.
- A modal dialog and a sheet blur the page behind them more.
- The Wi-Fi dialog has no description. The help badge of the password field
  says that the password travels unencrypted over Bluetooth.
- A card with a picture in the Library, in Stage and in the favorites of
  Home shows the colors over the whole card, as a pad of Live does. Its
  text is white.
- The Library shows the presets last, after the scenes and the tracks.
- Stage shows a spotlight in the navigation and on the pads of Live, in
  place of a strip of film. Live shows a grid of pads with one pad lit.

- The timeline of Stage Live shows each part of the music as an orange
  mark at the top of the audio row, in place of the Parts row. Hover a mark to
  see the start time and the name of the part.
- In the timeline of Stage Live, the wheel over the names of the rows
  scrolls the rows. It zooms only over the lanes.
- Stage Live saves a scene only on a click on Save, as the room editor
  does. Undo and redo are beside it, also with Cmd or Ctrl and Z. The page
  asks before it goes with changes that are not saved. An edit still
  reaches the player at once.
- In Stage Live, a click on the empty part of a row adds an empty clip and
  opens it in the inspector, to pick its effect. The edges of every clip
  show a grip to resize it.
- The title of Stage Live gives the name of the scene and the name of the
  room. The select of the scenes is gone: open a scene from Stage.
- In Stage Live, drag the bar between the room and the timeline to change
  their heights. A double click on it gives back the default heights. The
  room fits the new height.
- The audio row of the timeline is taller.
- In Stage Live, clips that overlap on a row show on levels, one under the
  other, and the row grows to hold them. The scrollbars of the timeline
  stay on the screen.
- In Stage Live, a drag of the edge between two clips that touch resizes
  both clips.
- In Stage Live, a bulb button before undo and redo switches the output to
  the lights: a lit bulb sends the scene to the lights, a struck bulb keeps
  the preview only. It takes the place of the options menu.
- Stage Live: the inspector shows a text field for a `text` parameter,
  and a "None" choice for a parameter that can be unset.
- Stage Live: the room view shows a dark room with its back walls, and each
  light as its LEDs, white when off. No light and no object shows its name.
- Stage Live: the color of the LEDs lights the floor, the walls and the
  objects, and the objects cast shadows.
- Stage Live: a lamp shows the LEDs of its near side and a closed top, as
  its diffuser shows them.
- Stage: a warning button in the title shows while the player
  has a fault. Its list names each light that does not answer and each
  effect that stopped, once. "More details" shows the error.

## [0.3.0] — 2026-11-29

### Added

- A full-screen welcome shows on the first start. In the desktop app, it runs
  the first scan and says how to answer the network dialog of the system.
- Five quick clicks on the version line of Settings show the welcome again.
  On macOS, a button of the welcome opens the Local Network settings.
- An error shows a plain sentence with what to do, and the text of the server
  under More details. A light that refuses a change says so in its own words.
- A failed action shows in a toast that names the light. An error toast stays
  until you close it, or until a new action on that light.
- `/panel` shows power and brightness for every light. The desktop app opens
  it from the macOS menu bar, with the material of macOS behind the page.

### Changed

- Every slider has the same knob, with the size of the native slider of
  macOS, on a track of the same height.
- A scan sends one request. After a scan that fails or finds nothing, the
  welcome and Setup scan again once when the window gets the focus back.
- In the desktop app, the welcome waits for the answer to the network dialog
  of the system before it shows a fault.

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
- A zone preset sends one request with a color per zone.
- Studio checks once a day for a new release of the server or of the
  desktop app, and shows it on Home. Settings > Updates checks at once.
- Settings > Reset can reset the presets.
- Studio speaks French, German, Spanish and Italian. It takes the browser
  language until the user picks one in Settings.

### Fixed

- Studio starts two commands to one light 100 ms apart at least, and sends
  the last value. A fast drag kept the last brightness from applying.
- The power button of the Home bar aligns with the cards.

## [0.1.0] — 2026-11-23

### Added

- Home shows one card per light of `config.yaml`, with its state, power,
  color and brightness. A light panel sets the color, the white, the
  segments and the gradient.
- Setup scans the network, then adds, renames and identifies the lights,
  and puts them in rooms.
- Settings holds the theme, the language, the network sharing, the backup
  and the reset.
