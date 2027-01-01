# Malva UI Toolkit — GUI audit: what was found and fixed

The name (**Malva**) and the palette (plum `#8C3274`, orchid `#B84F9F`, mallow `#DC73C2`, the dark surfaces) are unchanged.
Every dark value in `ui/global.slint` is the one it always had; the light mode and the additions listed under
"Added so the Malva apps can use the toolkit" below are new. `ui/malva-style.slint` and `tokens/` are byte-identical to the originals.

How it was checked: every component was read, then rendered (gallery before / after, per-tile pixel diff), stress-rendered at other sizes
with long text and more data (`tests/t_dims.slint`), driven with scripted clicks, drags, scrolls and key presses (124 runtime checks,
`tests/run_runtime_tests.py`), and the author's own C++ smoke test still prints exactly what it printed before. The five most visible bugs
were reproduced on the original code first.

## Bugs fixed

### Wrong behaviour (reproduced on the original)
| Component | Bug | Fix |
|---|---|---|
| VirtualKeyboard | ⌫ wiped the whole number | removes one digit; `max-length`, `type()` / `erase()`, `backspace` callback |
| Popover | a tap on empty space *inside* the bubble dismissed it | the bubble swallows its own taps |
| PanelWindow | the close dot toggled `open` but the panel stayed on screen | it fades out and is inert; `closed` fires |
| OutlineView | one click on a folder both selected it **and** collapsed it; data was hard-coded | triangle toggles, row selects, double-click toggles; rows are a model |
| Wheel / TimePicker | every touchpad scroll event moved a row (7 → 12 in ten events) | scroll deltas are accumulated: one row per 24 px |
| TokenField, Combobox | a hidden wrapper `FocusScope` was an extra Tab stop that silently swallowed typing | removed; Tab goes straight into the input |
| SplitView | dividers stopped working as soon as you put content in the panes (the content covered the hit area) | thin grab strips on top of the content; keyboard resize |
| RatingIndicator | a half star was drawn shifted left (a clipped `Path` is auto-centred) | pinned to the clip window's origin |
| ContextMenu | ⏎ on a submenu row fired the previous pick; only two separators were skipped; submenu always at the top | opens the submenu; any run of separators / disabled items is skipped; submenu sits beside its row |
| Sheet | Cancel and Done were indistinguishable | `cancelled` and `done` callbacks (`dismissed` still fires), targets of at least 44 × 36 px |
| ListRow | an interrupted swipe left the row half-open; recycled rows stayed "deleted" | pointer-cancel handled; state resets when the item changes; Delete key |
| TextField, SearchField | clicking the padding did not focus; SearchField's inner layout ignored its width; no `edited` / `accepted` | click anywhere focuses; layout follows the width; callbacks added |
| DigitEntry | no keyboard input; the "1" key looked permanently pressed | type digits / Backspace; highlight only for keyboard focus or press |
| CollectionView | fake scroll indicator, fixed 8 items | real scrolling grid (`count`, columns from the width), live `scroll-pos`, keyboard |
| ColorWell | opened by default, RGB readout needed a parallel `rgb-labels` array, taps between swatches fell through | starts closed, readout derived from the colour, keyboard, popup is inert while closed |
| AppShortcuts, LiveActivity | `labels` and `expanded` were declared but ignored | wired up (plus the other hard-coded strings became properties) |
| Compiler | `slint-viewer --check` / `slint-compiler` **panicked** on `apple-checkbox.slint`, `apple-radio.slint`, `slint/components/toggle.slint` (one component exported under two names) | aliases are thin wrapper components |

### Drawing / sizing
* Combobox, PopupButton, DisclosureControl: the panel unrolled from its middle and floated while the spring overshot (missing `y: 0`).
* ImageView / ImageWell: the mountain path was stretched to the box and left a hairline at the bottom; now uniformly scaled.
* Text never ran into its neighbours: elision in Button, SegmentedControl, TabBar, MenuList, ListRow, Sidebar, Window title, chips, path segments…
* Alert and ActionSheet grow with their text / number of actions instead of overlapping their buttons.
* Gauge, ProgressBar, ActivityRings clamp out-of-range values; Arc works on non-square boxes; SegmentedControl, BarChart and SplitView survive empty / tiny data.
* BarChart, PathControl, TabView, ColumnView, GroupBox, OutlineView, SearchField follow their width / data instead of hard-coded 3-segment, 5-row, 272 px layouts.
* OutlineView: folder rows kept grey text on the selected (orchid) row.

### The 16 new components
ActionSheet, AppShortcuts, ColorWell, DigitEntry, ColumnView, OutlineView, PathControl, TabView + PanelWindow, CollectionView, ImageView / ImageWell
(now takes a `source` image and accepts drops), GroupBox / Lockup, VirtualKeyboard, LiveActivity, WatchComplications, HomeWidgets,
StandaloneDisclosure / CheckboxTree (now MalvaCheckbox, not the Apple alias): all are data-driven now (no hard-coded strings or
counts), have `enabled` where it makes sense, keyboard operation and accessible roles, and keep their default look.

## New: states, keyboard and accessibility
`FocusRing` and `Pressable` (`ui/focus-ring.slint`, `ui/pressable.slint`) give every button-like control hover, pressed, keyboard-focus
and disabled states plus a role / label / default action. Slider, SegmentedControl, Stepper, TabBar, PageDots, RatingIndicator,
Wheel, BarChart, menus, lists and the grids got arrow-key navigation. MalvaCheckbox / MalvaRadio announce themselves too. See the README.

## Things to know when upgrading
* `ColorWell.open`, `VirtualKeyboard.dialed` now default to closed / empty (the gallery passes `open: true` and types 941 itself).
* `OutlineView.expanded` is now an `out` property; the data is `rows`. `CollectionView.scroll-pos` is now `out` (it follows the content).
* Tapping a submenu row in `ContextMenu` opens the submenu; it no longer fires `activated`.
* `LiveActivity` / `WatchComplications` demo taps can be turned off with `tappable: false`; tapping the island pill collapses the card.
* The `Apple*` names remain as compatibility aliases; the gallery and smoke test now use the Malva names (`malva-check-count`, …).
* Every file in `previews/` was re-rendered with Slint 1.18.1 against this version of the kit (`gallery.png`, `new-hig-components.png` and
  `malva-hig-components.png`, `demo-controls.png`, `demo-checkbox.png`, `demo-radio.png`). The older sheets `malva-controls.png`, `edit-menu-bar.png`,
  `window-split.png`, `lists.png`, `spacing-audit.png` and `new-components.png` were deleted: they had no source in the repo and several were drawn
  before the Malva palette (blue accent), so they could not be re-rendered. The same controls and menus are in `gallery.png`.

## Known limits
* Popups (Combobox, PopupButton, PullDownButton, ColorWell, MenuBar) are drawn inside their control, so they close on Esc / focus loss
  but cannot detect a click on empty space elsewhere, and a sibling drawn later can paint over them.
* Slint strings cannot be sliced, so `VirtualKeyboard` remembers earlier values to implement ⌫; if you assign `dialed` yourself, the first ⌫ after that clears it.
* `slint/tokens.slint` and `ui/global.slint` export `easing` properties; the compiler prints a harmless "not exposed to host code" warning for them.

## Added so the Malva apps can use the toolkit
The nine Slint apps of Malva OS (backup, files, notes, taskmanager, apps, launcher, widgets, osk, dock) now draw every shared part
with this toolkit instead of their own copies. What that needed:

* **Light and dark.** `Theme.dark` (the same switch as `MalvaStyle.dark`) turns every colour token at once. The semantic set of
  `tokens/{light,dark}.toml` (`bg`, `panel`, `raised`, `text`, `text-2`, `accent-hover`, `danger-*`, `success-*`, `warning-*`, `info-*`, `focus`,
  `glass`, `scrim`, `on-accent`, ...) is on `Theme`. `Elevation` and the extra `Size`/`Typo`/`Motion` tokens are in `slint/tokens.slint`.
  The fonts (Inter, JetBrains Mono) are registered by `ui/global.slint`.
* **Icons.** `Glyph` (one colour, tinted) and `ThemeIcon` (full colour) in `ui/malva-icons.slint`, generated from
  `tools/icons/registry.py`. Where the Malva icon theme had no drawing, it was drawn by the theme's own glyph rules
  (`tools/icons/design_glyphs.py`, checked by `check_glyphs.py`): `bug`, `calendar`, `chart`, `check-double`, `cpu`, `cursor`, `divider`, `globe`, `h1`-`h3`,
  `leaf`, `lightbulb`, `lightning`, `memory`, `move`, `paragraph`, `plus-circle`, `quote`, `rocket`, `success`, `table`, `circle-close`, and the key
  legends `key-shift`, `key-shift-fill`, `key-backspace`, `key-return`, `key-tab`, `key-command`, `key-option`, `key-control`. The full-colour app icons
  `calculator`, `notes`, `mail`, `weather`, `calendar` and the plain `tile` are drawn by `design_tiles.py` in the theme's app-icon format. `icons/ICONS.md` lists every name.
* **New components.** `ToolButton`, `Banner`, `Toast`, `MenuPanel` / `MenuEntry`, `ScrollArea`, `ButtonGroup`, `Tone`.
* **New properties on existing ones.**
  `Button`: `compact`, `busy`, `force-hover` / `force-pressed` / `force-focus`.
  `Switch`: `auto-toggle`, `compact`, `force-*`.
  `SegmentedControl`: `auto-select`, `label-size`.
  `Slider`: `bubble`, `steps`, `dragging`, `force-drag` / `force-focus`.
  `TextField`: `leading-icon`, `suffix`, `trailing-icon` / `trailing-label` / `trailing-clicked`, `multiline`, `force-focus`.
  `SearchField`: `font-size`, `intercept-key`.
  `Spinner`: `size`, `ink`, `stroke`.
  `Pressable`: `force-hover` / `force-pressed` / `force-focus`.
  `force-*` only draw a state without a pointer (spec sheets, screenshots); real apps leave them off. `auto-toggle: false` / `auto-select: false` let an app
  own the state and set it back from the callback.
* **Vendoring.** `tools/make_vendor.sh` copies what an app needs (`slint`, `ui`, `fonts`, `icons`, `tokens`) to `vendor/Malva-ui-toolkit`; the app's `build.rs`
  registers it as the `malva` library and the .slint files import `from "@malva/malva.slint"`.
* **Checked with Slint 1.18.1.** `slint-compiler` 1.18.1 compiles `tests/all-components.slint`, `tests/t_*.slint`, `gallery/gallery.slint` and all nine
  apps without errors, and the apps' screens were rendered with the Slint 1.18.1 interpreter on the femtovg renderer (in light and
  dark). What that found and fixed:
  * `Toast`: `accessible-role: text` collided with the `text` property; it is now `AccessibleRole.text`.
  * `SegmentedControl`: in light mode the selected text was white on a white thumb and the track was too close to the page; the colours now follow `Theme.dark`.
  * `SearchField`: the clear button's cross was white on a white disc in light mode; the disc is now `Theme.track` and the cross `Theme.ink`.
  * `Switch`: the off track used `Theme.surface-hi`, which is almost the colour of a dark list row; it now uses `Theme.toggle-off`.
  * `TextField` and `SearchField`: in light mode a field is white and so is a dialog, so an unfocused field had no edge at all; it now has a `Theme.field-border` outline in light (dark is unchanged).
  * `MalvaRadio` and `MalvaCheckbox`: the edge was a 0.5 px hairline, which a 1x screen draws at half strength, so an unselected radio or checkbox on a white card was nearly invisible; it is 1 px now.
  * `BarChart` (value bubble), `PopupButton` (arrows) and `PathControl` (page glyph) had the same white-on-white problem in light mode.
  * Eight key legends (`key-shift`, `key-backspace`, ...) were missing from the icon set and are drawn now.
  Not rendered: the rest of the gallery in light mode, and any interaction (hover, drag, keys) beyond what `force-*` draws.
