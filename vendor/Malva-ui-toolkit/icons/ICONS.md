# Malva icons in the toolkit

The plain one-colour glyphs are Google Material Symbols (190 names; style Rounded, weight 400, optical size 24; Apache License 2.0, the files
are in `tools/icons/material-symbols-rounded/`), the Malva icon system's rule: a glyph of the Malva icon theme is used only where Material has no honest
match (0 names now, plus `malva`, the Malva mark; `THEME` in `tools/icons/registry.py`). The full-colour icons are the Malva icon theme's.
Two components show them: `Glyph` (one colour, tinted) and `ThemeIcon` (full colour, from the Malva icon theme).

```slint
import { Glyph, ThemeIcon, Theme } from "slint/malva.slint";

Glyph { name: "search"; tint: Theme.mute; size: 18px; }
ThemeIcon { name: "folder-download"; size: 56px; }
```

## The rules a glyph follows

24 x 24 grid, one colour. A Material glyph is Google's path for the symbol scaled onto the 24 unit grid, point for point
(`tools/icons/material.py`); a name marked "(filled)" is the FILL 1 file of that symbol. A glyph of the theme is stored as the filled outline
`tools/icons/outline.py` made of the theme's drawing (`tools/icons/outlined/<name>.svg`). A name listed with others (for example `view-grid`
with `grid`) is a plain second name for the same drawing. `python3 tools/icons/check_glyphs.py` measures the files in `icons/glyphs`.

## `Glyph` names

| Names | Drawing |
|---|---|
| `airplane` | Material Symbols `flight` |
| `alert` | Material Symbols `warning` |
| `arrow-down` | Material Symbols `arrow_downward` |
| `arrow-left` | Material Symbols `arrow_back` |
| `arrow-return` | Material Symbols `keyboard_return` |
| `arrow-right` | Material Symbols `arrow_forward` |
| `arrow-up` | Material Symbols `arrow_upward` |
| `attach` | Material Symbols `attach_file` |
| `back` | Material Symbols `chevron_left` |
| `ban` | Material Symbols `block` |
| `battery` | Material Symbols `battery_full` |
| `battery-half` | Material Symbols `battery_3_bar` |
| `bell` | Material Symbols `notifications` |
| `bell-off` | Material Symbols `notifications_off` |
| `bluetooth` | Material Symbols `bluetooth` |
| `bold` | Material Symbols `format_bold` |
| `bookmark` | Material Symbols `bookmark` |
| `bug` | Material Symbols `bug_report` |
| `calculator` | Material Symbols `calculate` |
| `calendar` | Material Symbols `calendar_month` |
| `camera` | Material Symbols `photo_camera` |
| `chart` | Material Symbols `show_chart` |
| `chat` | Material Symbols `chat` |
| `check` | Material Symbols `check` |
| `check-double` | Material Symbols `done_all` |
| `checkbox` | Material Symbols `check_box_outline_blank` |
| `checkbox-checked` | Material Symbols `check_box` |
| `checklist` | Material Symbols `checklist` |
| `chevron-down` | Material Symbols `keyboard_arrow_down` |
| `chevron-left` | Material Symbols `chevron_left` |
| `chevron-right` | Material Symbols `chevron_right` |
| `chevron-up` | Material Symbols `keyboard_arrow_up` |
| `circle-close` | Material Symbols `cancel` |
| `clear` | Material Symbols `cancel` (filled) |
| `clipboard` | Material Symbols `content_paste` |
| `clock` | Material Symbols `schedule` |
| `close` | Material Symbols `close` |
| `cloud` | Material Symbols `cloud_upload` |
| `compose` | Material Symbols `edit_square` |
| `compress` | Material Symbols `close_fullscreen` |
| `copy` | Material Symbols `content_copy` |
| `cpu` | Material Symbols `memory` |
| `cursor` | Material Symbols `arrow_selector_tool` |
| `cut` | Material Symbols `content_cut` |
| `dark-mode` | Material Symbols `dark_mode` |
| `desktop` | Material Symbols `desktop_windows` |
| `divider` | Material Symbols `horizontal_rule` |
| `download` | Material Symbols `download` |
| `drive` | Material Symbols `hard_drive` |
| `edit`, `pencil` | Material Symbols `edit` |
| `eject` | Material Symbols `eject` (filled) |
| `encrypted` | Material Symbols `encrypted` |
| `error` | Material Symbols `error` |
| `external` | Material Symbols `open_in_new` |
| `eye` | Material Symbols `visibility` |
| `eye-off` | Material Symbols `visibility_off` |
| `file` | Material Symbols `draft` (filled) |
| `file-archive`, `archive` | Material Symbols `folder_zip` (filled) |
| `file-audio` | Material Symbols `audio_file` (filled) |
| `file-code`, `code` | Material Symbols `code` |
| `file-document` | Material Symbols `description` (filled) |
| `file-image` | Material Symbols `image` (filled) |
| `file-pdf` | Material Symbols `picture_as_pdf` (filled) |
| `file-spreadsheet` | Material Symbols `table_chart` (filled) |
| `file-text`, `text` | Material Symbols `article` (filled) |
| `file-video` | Material Symbols `video_file` (filled) |
| `filter` | Material Symbols `filter_alt` |
| `fingerprint` | Material Symbols `fingerprint` |
| `folder` | Material Symbols `folder` (filled) |
| `folder-open` | Material Symbols `folder_open` (filled) |
| `folder-plus` | Material Symbols `create_new_folder` |
| `forward` | Material Symbols `chevron_right` |
| `fullscreen` | Material Symbols `fullscreen` |
| `gauge` | Material Symbols `speed` |
| `gear` | Material Symbols `settings` |
| `globe` | Material Symbols `language` |
| `grid`, `view-grid` | Material Symbols `grid_view` |
| `grip` | Material Symbols `drag_indicator` |
| `h1` | Material Symbols `format_h1` |
| `h2` | Material Symbols `format_h2` |
| `h3` | Material Symbols `format_h3` |
| `headphones` | Material Symbols `headphones` |
| `heart` | Material Symbols `favorite` (filled) |
| `help` | Material Symbols `help` |
| `home` | Material Symbols `home` |
| `image` | Material Symbols `image` |
| `indent` | Material Symbols `format_indent_increase` |
| `info` | Material Symbols `info` |
| `italic` | Material Symbols `format_italic` |
| `key` | Material Symbols `key` |
| `key-backspace` | Material Symbols `backspace` |
| `key-command` | Material Symbols `keyboard_command_key` |
| `key-control` | Material Symbols `keyboard_control_key` |
| `key-option` | Material Symbols `keyboard_option_key` |
| `key-return` | Material Symbols `keyboard_return` |
| `key-shift` | Material Symbols `shift` |
| `key-shift-fill` | Material Symbols `shift` (filled) |
| `key-tab` | Material Symbols `keyboard_tab` |
| `keyboard`, `keyboard-small` | Material Symbols `keyboard` |
| `layers` | Material Symbols `layers` |
| `leaf` | Material Symbols `eco` (filled) |
| `lightbulb` | Material Symbols `lightbulb` |
| `lightning` | Material Symbols `bolt` |
| `link` | Material Symbols `link` |
| `list` | Material Symbols `format_list_bulleted` |
| `location` | Material Symbols `location_on` |
| `lock` | Material Symbols `lock` |
| `logout` | Material Symbols `logout` |
| `mail` | Material Symbols `mail` |
| `malva` | `symbolic/apps/malva-symbolic`, converted by outline.py |
| `maximize` | Material Symbols `crop_square` |
| `memory` | Material Symbols `memory_alt` |
| `menu` | Material Symbols `menu` |
| `mic` | Material Symbols `mic` |
| `minimize` | Material Symbols `minimize` |
| `minus` | Material Symbols `remove` |
| `moon` | Material Symbols `bedtime` |
| `more` | Material Symbols `more_horiz` |
| `more-vertical` | Material Symbols `more_vert` |
| `mouse` | Material Symbols `mouse` |
| `move` | Material Symbols `open_with` |
| `music` | Material Symbols `music_note` |
| `network` | Material Symbols `lan` |
| `next` | Material Symbols `skip_next` (filled) |
| `night-light` | Material Symbols `nightlight` |
| `note`, `documents`, `notes` | Material Symbols `sticky_note_2` |
| `number-list` | Material Symbols `format_list_numbered` |
| `outdent` | Material Symbols `format_indent_decrease` |
| `palette` | Material Symbols `palette` |
| `paragraph` | Material Symbols `format_paragraph` |
| `pause` | Material Symbols `pause` (filled) |
| `phone` | Material Symbols `smartphone` |
| `pin` | Material Symbols `push_pin` |
| `play` | Material Symbols `play_arrow` (filled) |
| `plug` | Material Symbols `power` |
| `plus` | Material Symbols `add` |
| `plus-circle` | Material Symbols `add_circle` |
| `power` | Material Symbols `power_settings_new` |
| `previous` | Material Symbols `skip_previous` (filled) |
| `printer` | Material Symbols `print` |
| `quote` | Material Symbols `format_quote` |
| `recent` | Material Symbols `history` |
| `record` | Material Symbols `radio_button_checked` |
| `redo` | Material Symbols `redo` |
| `refresh` | Material Symbols `sync` |
| `restart` | Material Symbols `refresh` |
| `restore` | Material Symbols `settings_backup_restore` |
| `rocket` | Material Symbols `rocket_launch` |
| `save` | Material Symbols `save` |
| `screenshot` | Material Symbols `screenshot_region` |
| `search` | Material Symbols `search` |
| `server` | Material Symbols `dns` |
| `share` | Material Symbols `share` |
| `shield` | Material Symbols `verified_user` |
| `sidebar` | Material Symbols `left_panel_open` |
| `signal` | Material Symbols `signal_cellular_alt` |
| `sliders` | Material Symbols `tune` |
| `sort` | Material Symbols `unfold_more` |
| `sort-new` | Material Symbols `sort` |
| `sparkle` | Material Symbols `auto_awesome` |
| `speaker` | Material Symbols `speaker` |
| `star` | Material Symbols `star` |
| `star-fill` | Material Symbols `star` (filled) |
| `stop` | Material Symbols `stop_circle` |
| `strike` | Material Symbols `strikethrough_s` |
| `success` | Material Symbols `check_circle` |
| `sun` | Material Symbols `light_mode` |
| `table` | Material Symbols `table` |
| `tag` | Material Symbols `sell` |
| `terminal` | Material Symbols `terminal` |
| `trash` | Material Symbols `delete` |
| `undo` | Material Symbols `undo` |
| `upload` | Material Symbols `upload` |
| `usb` | Material Symbols `usb` |
| `user` | Material Symbols `person` |
| `users` | Material Symbols `group` |
| `video` | Material Symbols `videocam` |
| `view-list` | Material Symbols `view_list` |
| `volume-1` | Material Symbols `volume_mute` |
| `volume-2` | Material Symbols `volume_down` |
| `volume-3` | Material Symbols `volume_up` |
| `volume-mute` | Material Symbols `volume_off` |
| `wifi` | Material Symbols `wifi` |
| `wifi-1` | Material Symbols `network_wifi_1_bar` |
| `wifi-2` | Material Symbols `network_wifi_2_bar` |
| `wifi-3` | Material Symbols `network_wifi_3_bar` |
| `wifi-off` | Material Symbols `wifi_off` |
| `wind` | Material Symbols `air` |
| `window` | Material Symbols `web_asset` |
| `zoom-in` | Material Symbols `zoom_in` |
| `zoom-out` | Material Symbols `zoom_out` |

## `ThemeIcon` names

* **apps**: `app-store`, `camera`, `document-viewer`, `files`, `image-viewer`, `launcher`, `malva`, `music`, `passwords`, `photos`, `screenshot`, `settings`, `terminal`, `text-editor`, `updater`, `video`
* **brand**: `malva-app-icon-dusk`, `malva-app-icon-leaf`, `malva-app-icon-lilac`, `malva-app-icon-mono`, `malva-app-icon-plum`, `malva-app-icon-small`
* **categories**: `applications-internet`, `preferences-desktop-font`, `preferences-desktop-keyboard`
* **designed**: `calculator`, `calendar`, `mail`, `notes`, `tile`, `weather`
* **devices**: `cloud-storage`, `drive-encrypted`, `drive-harddisk`, `drive-harddisk-usb`, `drive-removable-media-usb`, `media-flash`, `media-optical`, `network-server`
* **mimetypes**: `application-certificate`, `application-epub+zip`, `application-pdf`, `application-rss+xml`, `application-x-addon`, `application-x-appliance`, `application-x-cd-image`, `application-x-executable`, `application-x-firmware`, `application-x-generic`, `application-x-sharedlib`, `application-x-shellscript`, `audio-x-generic`, `font-x-generic`, `image-x-generic`, `package-x-generic`, `text-html`, `text-x-generic`, `text-x-script`, `video-x-generic`, `x-office-address-book`, `x-office-calendar`, `x-office-document`, `x-office-drawing`, `x-office-presentation`, `x-office-spreadsheet`
* **places**: `folder`, `folder-documents`, `folder-download`, `folder-drag-accept`, `folder-locked`, `folder-music`, `folder-open`, `folder-pictures`, `folder-projects`, `folder-publicshare`, `folder-remote`, `folder-saved-search`, `folder-templates`, `folder-videos`, `user-desktop`, `user-home`, `user-trash`, `user-trash-full`

Short names: `browser` = `applications-internet`, `default` = `application-x-executable`, `editor` = `text-editor`, `settings-tile` = `settings`, `store` = `app-store`, `weather-partly` = `weather`. `calculator`, `notes`, `mail`, `weather` and `calendar` are drawn here
(`tools/icons/design_tiles.py`) in the theme's app-icon format.
