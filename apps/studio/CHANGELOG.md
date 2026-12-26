# Changelog

Changes to Studio, the web UI in `apps/studio`. It has no release of its
own: `govee-server` and the desktop app carry it, and their changelogs name
the Studio version that each release carries. Settings shows the version.
The policy is [`../../docs/versioning.md`](../../docs/versioning.md).

## [26.12.2] — 2026-12-27

### Added

- The bar of Home has a color button. It gives one color or one white to the
  lights shown, and turns on the ones that are off.
- On macOS, the menu bar panel has the same color button, for every light.

### Changed

- The brightness and the power of every light, on Home and in the menu bar
  panel, show no error for a light that does not answer.

### Fixed

- In the menu bar panel, a click on a favorite Stage scene shows an error only
  when the scene does not play.
- Some lights at rest missed the color of a change that also sets the
  brightness. They now take both.

## [26.12.1] — 2026-12-26

### Fixed

- In the desktop app on macOS, a pointer over a scene card no longer shows a
  shadow inside the other cards.
- An error report replaces the ID that macOS gives a Bluetooth light with
  `<uuid>`.

## [26.12.0] — 2026-12-20

### Added

- In the room editor, the foliage of a tree takes a shape: round, cone,
  cylinder or square, and a type: leaves or pine needles. The foliage fills
  that shape, and the branches reach it. A tree grows a tapered trunk and
  branches that climb, bend up and fork. The panel of a tree shows the
  trunk first, then the size of the foliage, its shape, its type and the
  leaves. The shape and the type show the chosen item, as the type of a
  block does.
- Studio speaks Dutch, Polish and Greek. Settings lists them, and a system
  in one of these languages opens Studio in it.
- In the room editor, a strip or a neon rope is drawn by hand: each click
  adds a line, up to the length of the light, and the LEDs spread over the
  part that is drawn. A point lands on the face under the pointer: the top
  or a side of a block, a wall or the floor. "Straight", the default, keeps
  each line along the width, the depth or the height of the room, and
  "Free" lets it run in any direction. A drag moves the view and adds no
  point. The drawing shows over the room, in a thick line with large
  points. The panel of the light shows the drawing, and an icon takes back
  the last point. The old shape of the light leaves the view while the user
  draws, and comes back when the drawing ends with no line.
- "Trace from a photo" in the panel of a strip or a neon rope gives the
  light its real shape, in three steps: Photo, Room and Light. "Draw by
  hand" and "Trace from a photo" show as two tiles under the light in the
  list to place, and in the panel of the light. On the Photo step, the
  light shows a rainbow with a white mark every 20 LEDs, and the user
  uploads one photo taken from a camera block of the room. A light that
  does not answer shows a warning with "Try again", and the user can go on
  with a photo taken earlier. On the Room step, the user drags 4 corners of
  the room onto the photo, and a dashed line shows how far each corner is
  from the fit. A corner close to another one shows when the zoom pulls
  them apart. On the Light step, "Shape" traces the light from the plug to
  its far end, and "White dots" places each white mark with a click on the
  line. The marks take their numbers from their order along the line, and
  the 3D frame and the line of the light fade under them. A neon rope takes
  the shape alone: its LEDs sit at one pitch along the cable. Each point
  lands on the block, the wall or the floor behind it. The LEDs between two
  known places fill the line between them, so the light keeps its full
  length. The photo takes the full width, and the view zooms and moves past
  its edges, so a corner outside the photo can be pinned. The app opens a
  JPEG or a HEIC photo in every browser, and keeps no photo after the window
  closes. The HEIC decoder is libheif (LGPL-3.0), served apart as
  `heif/libheif.js` with its license, and loaded on the first HEIC photo.
- The panel of a strip or a neon rope on the 25 cm grid swaps its ends.
- The view tabs over a 3D view of a room take the background of the view,
  in the room editor and in a scene.
- In the room editor, a drag on a joint of a selected strip or neon rope
  that was drawn by hand or traced moves that joint alone. Shift moves it
  up and down. A click picks a joint, and Delete takes it away. A right
  click on a joint takes it away too.
- A traced light keeps its shape off the 25 cm grid. Its panel turns and
  tips it by 15°, swaps its ends, scales a light of unknown length, and
  takes it back to a straight line on the grid.
- The iso view of a room, in the room editor and in the preview of a
  scene, shows an arrow and the name of the front side on the floor.
- In the live editor of a scene, the frame and the lens of a camera view
  stay with the scene. The scene keeps them at once, without Save, and
  without the other changes of the page. A drag that turns the camera
  stays on the page.
- Stage and Library keep their tab in the address (`?tab=`), so a reload
  shows the same tab.
- Stage and Library have a room select. Stage then shows the room, its pads
  and its scenes, and leaves out the effects. Library shows the Home scenes
  of the room, and leaves out the tracks and the presets. Home, Library and
  Stage share the room that the user picked last, and `?room=` keeps it in
  the address.
- The form of a Home scene sets its room.
- The edit mode of a pad grid sets its room. The room is optional.
- A Stage block has a type: a plain block, a TV, a shelf, a chair, a sofa or
  a tree. A tile with an icon picks each type. "Add a block", the first item
  of the To place list, or the block tool, shows the type of the next block
  alone in the side panel, with the shelf count of a shelf and the leaves of
  a tree. The TV is one of these types and takes the place of the screen
  section.
- A Stage tree takes the height of its trunk, and the width and the height
  of its foliage or of its branches. The foliage is a stack of flat
  cylinders that fills that size.
- A plain Stage block can be a box, a cylinder or a sphere, picked from a
  tile with an icon. A cylinder can be hollow, with the thickness of its
  wall.
- Stage draws every strip and neon rope with a known length as a chain to
  bend, also a model of the LAN list.
- Every strip and neon rope shows the icon of a strip, also a model of the
  LAN list.
- Stage draws a pack of flood lights as one flat case per light, with the
  color of the light on its front. Each light moves on its own, within the
  cable length of its neighbours.
- Flood lights show the icon of a flood light.
- In the rooms step, each light of the list shows a green dot when it
  answers, and a button to identify it.
- A Stage room can be outdoors: the 3D views, the lit view included, draw
  the ground and no walls.
- In Stage, the selected light shows a handle above it that sets its height.
  A pack of flood lights shows one handle per light, and the side panel
  gives the position of each light.
- A lamp takes any orientation. The panel gives its turn, tilt and spin in
  degrees, next to the buttons that turn it by 90°. Its icon stays flat to the
  viewer, and its arrow shows where it faces.
- Each flood light has a front that the panel sets in degrees, and two
  buttons turn or tilt every light of the pack. The lit view lights only
  what is in front of a flood light.
- A drag on the arrow of a lamp or of a flood light turns it about the
  vertical, by steps of 15°. With Shift, the drag tilts it, and Alt turns
  the steps off.
- Every 3D view of a room, the layout and the lit view included, shows the
  room from above or in perspective from the front, the right, the back or
  the left. Each of these views edits the layout. A drag in a side view
  moves a block across the screen and keeps its depth.
- The group tool of the Stage layout (G) selects several blocks and lights,
  by a click on each or by a frame, and a drag moves them together.
- A Stage block can be a camera, with an aim. Stage draws it as a body and a
  lens turned to its aim, with short lines that show its field of view. The
  view picker shows the room as each camera sees it. A drag in that view
  turns the camera, and the wheel changes its focal length. The bar of that
  view sets the frame of the camera, 16:9 or 9:16, and its lens: a zoom of
  0.5×, 1× or 2×, or a focal length in mm as a phone gives it. A new camera
  stands 1.4 m high with the 1× zoom, and a camera keeps its aim when it
  moves.
- In the Stage room editor, the panel of a selected light identifies it, and
  swaps it with another light of the same model. A light of the room takes
  the place of the other one. A light from outside the room joins it, and
  the old light leaves the room. The menu sorts the lights by name, and a
  check marks the lights of the room.
- The Room section of the Stage editor picks the floor: flat, gravel or
  grass. Gravel and grass are stones and blades in 3D, so the light of
  each pixel shows them from its own side.

### Changed

- On the home page, the brightness bar of a light that is off stays
  active. A move of the bar turns the light on at that level.
- The page names Autopilot, Stage and Live are translated in every
  language, and French addresses the user as "vous" everywhere.
- In the room editor, a room with no light shows "Choose lights" after
  "Add a block", in place of the line that asked to choose the lights.
- The version number gives the year and the month of the release:
  `26.12.0` follows `0.7.0`. See
  [`versioning.md`](../../docs/versioning.md#calendar-versioning).
- The help of the anonymous statistics in Settings says that the app
  sends the pages you open.
- In the room editor, the swap menu of a light lists first the lights of
  the same model that the room places, each with a check. A pick swaps the
  two places.
- In the 3D view, a tree with leaves shows a crown of real leaves in place
  of a stack of discs. The light of a lamp goes through the gaps between
  the leaves, and the shadow of the crown keeps those gaps.
- In the lit view, each head of a flood light throws its own cone of light,
  much stronger than a strip, in the direction it faces. Two heads that sit
  close together and face apart both light the room, and the flood lights
  keep their shadows when the room holds many lights. The lens on the face
  of each case glows in the color of the head, and the light starts there.
- On a computer, the rooms step fills the window. Each room is a column as
  high as the list of lights. The rooms scroll across, and the card that adds
  a room stays on the right.
- The rooms step lists the lights that answer first, then the others. Each
  group is in the order of the names.
- The list of lights in the rooms step leaves out the number of rooms of each
  light.
- Stage draws the room with WebGL. The faces of the blocks hide each other
  exactly, and in the lit view each light throws its color and its shadows
  on the room.
- The turn and straighten buttons of a Stage item are icons in the title of
  its Placement group, with their names in a tooltip.
- Each setting of the Stage side panel takes one line: the name on the left,
  the fields on the right. A number field shows its axis letter or an icon
  inside it, and its value on the right.
- The panel of a Stage block shows the name first, then a Block group with
  the type, the shape and the color, then the placement, then the options
  of the type. The type and the shape show the current choice alone, and a
  pencil opens the tiles.
- Each light of a chain of flood lights has a group of its own in the side
  panel. The angles show one decimal.
- The 3D view of Stage builds again only the part that changed. A move of
  the pointer with the block or the place tool redraws the draft alone,
  and the grass, the gravel and the foliage stay.

### Fixed

- A new room or a new pad grid that the user leaves before a change leaves
  at once. Save stays on, so the empty room or grid can be saved.
- In the room editor, a click on another block or light shows it in the
  panel, also while a field of the panel holds the cursor.
- In the room editor, a click on a tile of a folded choice, such as the
  type or the shape of a block, applies the tile before the choice folds.
- A language file that does not load, or that holds an empty or a wrong
  value, shows the English text in its place. Studio starts.
- The view from above of Stage shows the room as it is. It showed the room
  in a mirror.
- The identify button shows a cross when the light does not answer, and the
  message asks to check that the light is on and connected.
- DreamView and the search for lights work in the desktop app on macOS before
  14.4.
- The anonymous statistics skip the resize warning of the browser.

## [0.7.0] — 2026-12-15

### Added

- When the computer blocks the connection to the lights, the message says to
  close the other light apps or to restart the computer.
- When Bluetooth reads as off, the search for lights over Bluetooth says so
  and asks to turn it on, or off and on again.

### Changed

- Stage lists the favorite scenes first. In each group, the scenes played
  last come first, then the others by name.
- The scene view of Stage shows the room without its TV. The room editor
  shows it.

### Fixed

- In the desktop app, Live Screen offers the screens of the computer only.
  A browser screen saved in the web version becomes the default screen.

## [0.6.0] — 2026-12-13

### Added

- Live (`/live`) sends the colors of the screen or of the sound to the
  lights. See [`docs/dreamview.md`](../../docs/dreamview.md).
- Live Screen maps a display on a grid of zones, or on a room of Stage with
  its TV. It can also read the screen of the browser, over https.
- Live Music runs one of fifteen effects on the beats of the system audio or
  a microphone, per light or across the 3D room, with ready-made palettes.
- While Live runs, the pages that send to the lights show a cover with Stop.
- The room editor of Stage takes a TV, the screen that Live maps.
- Autopilot (`/autopilot`) runs a program on the lights of a room, by hand
  or on a schedule. See [`docs/autopilot.md`](../../docs/autopilot.md).
- Autopilot: programs in different rooms run at the same time. Lights taken
  by hand or by remote access show on the page of the program, with Give back.
- Home shows an alert with Stop while an Autopilot program runs.
- Remote (`/remote`) lets a web page outside the network run actions of
  Studio. See [`docs/remote.md`](../../docs/remote.md).
- Setup ends with an optional access code of 6 digits. A device on the
  network asks for it once. Settings > Access code changes it.
- Stage: a room takes an audio output. A room with its own output plays at
  the same time as the others.
- The player bar shows one line per player that plays, each with its room.
- Stage: Delete removes a room with its scenes, programs and pads, after a
  question. The Rooms step of Setup does the same.
- Stage: the plus of the title creates a room or a scene.
- Home: the form of a new scene picks the lights that the scene holds.
- Home: a transition button sets a fade from none to 3 s for a change from
  Home, the Library or the tray panel.
- Home: while a scene of the room is active, the save button offers to
  update it.
- Studio sends anonymous statistics. The switch is in Settings: see
  [`stats.md`](../../docs/stats.md).
- Settings has a contact line and a page title.
- A server built with `GOVEE_NO_UPDATE_CHECK` shows the versions with no
  update button.

### Changed

- **Breaking:** the grids of pads are now Pads, in Stage. A grid opens at
  `/stage-pads/<grid>`, and `/live` opens the new Live page.
- Settings > Data: Export asks what goes in the zip file, the work folder
  included. Import replaces only what the file holds.
- Every action works from every device that opens Studio, also Wi-Fi,
  export, import and reset.
- A computer on the network gets the welcome and the setup while no light is
  set up. A phone goes straight to Home.
- A Stage scene from Home, Pads or remote access goes from the look of each
  light and back, with no black. The editor keeps the black.
- One empty block for every page with nothing to show yet.
- Shorter and plainer texts across the app.
- The rail, the buttons, the fields and the sliders take one size and one
  look on every page. Each page shows the icon of its entry in its title.
- On a phone, a row of tabs is a select, and the tab bar shows Home,
  Library, Autopilot and Settings.
- On a phone, Home and the Library show the scenes in rows that scroll
  sideways, and the tools of the Home bar go under Options.
- Stage, Remote and Mobile show at any window width on a computer.
- A switch shows before its label. The main button of a modal comes last.
- The links to the site from an update carry UTM parameters.

### Fixed

- A basic scene starts faster: the server plays it in one request, and a
  light that it does not reach holds back no other light.
- A basic scene keeps the scene, the music effect and the zones of each
  light. Save again a scene saved before.
- A page that opens after Pads shows at once.
- A failed change from the On and Off pads or from the tray panel gives a
  toast, as on Home.
- Library, Home, Pads and the tray panel mark a scene or a track active
  with the same rules.
- A second press on a pad or on a scene of the tray panel waits for the
  first.
- The tray panel shows each light as it answers.
- Stage shows the scenes that another window adds, renames or stars.
- On a touch screen, one tap plays a card of the Library.
- A tooltip near the edge of the window keeps its full width, and its text
  wraps inside it.
- The color of a slider stops at the center of its knob.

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
