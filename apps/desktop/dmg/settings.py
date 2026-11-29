# dmgbuild settings for the macOS disk image. dmgbuild writes the window
# layout to .DS_Store itself: no Finder script, so the layout is the same on
# CI and on a desktop. Run it from apps/desktop with `-D app=<path to the .app>`.
# The names are the ones that dmgbuild reads. `defines` comes from dmgbuild.
import os.path

app = defines["app"]  # noqa: F821
name = os.path.basename(app)

format = "UDZO"
files = [app]
symlinks = {"Applications": "/Applications"}
icon = os.path.join(app, "Contents", "Resources", "icon.icns")
background = "dmg/background.tiff"

# The visible part of background.svg. The canvas is larger, so that a larger
# window shows the same color.
window_rect = ((200, 200), (660, 400))
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
default_view = "icon-view"
icon_size = 128
text_size = 13
# On the arrow of background.svg. A Finder that shows hidden files shows
# the two hidden items too: they go far from the window.
icon_locations = {
    name: (180, 170),
    "Applications": (480, 170),
    ".background.tiff": (1400, 1000),
    ".VolumeIcon.icns": (1500, 1000),
}
