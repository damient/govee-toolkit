# dmgbuild reads this file (`npm run dmg`) and gives it `defines`.
import os.path

app = defines["app"]  # noqa: F821
name = os.path.basename(app)

format = "UDZO"
files = [app]
symlinks = {"Applications": "/Applications"}
icon = os.path.join(app, "Contents", "Resources", "icon.icns")
background = "dmg/background.tiff"

window_rect = ((200, 200), (660, 400))
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
default_view = "icon-view"
icon_size = 128
text_size = 13
# A Finder that shows hidden files shows the two hidden items: they go far away.
icon_locations = {
    name: (180, 170),
    "Applications": (480, 170),
    ".background.tiff": (1400, 1000),
    ".VolumeIcon.icns": (1500, 1000),
}
