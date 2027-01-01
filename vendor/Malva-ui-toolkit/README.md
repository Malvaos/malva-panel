# Malva UI Toolkit (`Malva-ui-toolkit`)

The [Malva OS](https://github.com/Malvaos) declarative UI toolkit for [Slint](https://slint.dev): Malva dark surfaces (`#161617`, `#1E1E1F`, `#2C2C2E`), **Malva plum (`#8C3274`), orchid (`#B84F9F`), and mallow (`#DC73C2`)** accents, and **82 reusable components across `slint/` and `ui/`**, showcased on a 48-tile (4×12) gallery grid. Every interactive control has hover / pressed / keyboard-focus / disabled states and an accessible role (see [Keyboard, focus & accessibility](#keyboard-focus--accessibility)); the list of fixes in this revision is in [`FIXES.md`](FIXES.md).

![gallery](previews/gallery.png)

## Repository Structure

```
Malva-ui-toolkit/
├── CMakeLists.txt             CMake build configuration for C++ / Slint targets
├── README.md                  Toolkit overview, token reference, and usage guide
├── FIXES.md                   What was fixed in the GUI audit, component by component
├── tokens/
│   ├── malva-tokens.json      Brand palette seeds (#8C3274 plum, #B84F9F orchid, #DC73C2 mallow)
│   ├── light.toml             Malva OS light theme design tokens
│   └── dark.toml              Malva OS dark theme design tokens
├── slint/
│   ├── malva.slint            Unified Slint entry point (re-exports tokens, icons, and all components)
│   ├── tokens.slint           Theme, Size, Radius, Space, Typo, and Motion globals
│   ├── icons.slint            24-grid stroked & filled vector icon library
│   └── components/            16 modular domain component bundles (base, button, dialog, feedback,
│                              inputs, layout, menu, nav, progress, scroll, slider, surface,
│                              toggle, tooltip, typography, window)
├── ui/
│   ├── global.slint           Theme global token definitions
│   ├── malva-style.slint      MalvaStyle + MalvaControlSize (regular, small, mini)
│   ├── malva-checkbox.slint   MalvaCheckbox (checked, indeterminate mixed dash, focus ring, 3 sizes)
│   ├── malva-radio.slint      MalvaRadio, MalvaRadioGroup (arrow-key navigation, focus ring, 3 sizes)
│   ├── demo-controls.slint    4-panel Light/Dark specimen window for MalvaCheckbox + MalvaRadio
│   ├── focus-ring.slint       FocusRing: the shared keyboard-focus halo
│   ├── pressable.slint        Pressable: the shared pointer + keyboard + hover/pressed/focus/disabled layer of every button-like control
│   ├── kit.slint              Public entry point re-exporting all 82 components
│   ├── malva.slint            Alias entry point for kit.slint
│   ├── gallery.slint          Full 48-tile (4x12) interactive component showcase
│   ├── new-gallery.slint      Focused 16-tile (4x4) desktop & mobile component showcase
│   └── *.slint                40+ granular single-family component files
├── gallery/
│   └── gallery.slint          Gallery entry point
├── tools/
│   ├── snapshot.cpp           Headless C++ snapshot renderer
│   ├── smoke-test.cpp         Automated synthetic pointer/keyboard interaction test suite
│   ├── smoke-expected.txt     What the smoke test must print
│   ├── smoke.sh               Builds + runs the smoke test and compares it with smoke-expected.txt
│   ├── check-all.sh           Compile-checks every .slint file
│   ├── test.sh                Runs all of the above plus the runtime tests
│   └── render.sh              Headless Skia build & screenshot generator (gallery | new-gallery)
├── tests/
│   ├── run_runtime_tests.py   124 scripted click / drag / scroll / key-press checks against small test windows
│   ├── mcp_harness.py         Tiny driver for the Slint viewer's built-in MCP server
│   ├── t_keys.slint           One small test window per control (hidden readouts the runner reads back)
│   ├── t_inputs.slint, t_states.slint, t_dims.slint   More specimens: inputs, keyboard-focus / disabled states, long text & odd sizes
│   └── all-components.slint   Instantiates every exported component, so one compile covers the whole kit
└── previews/                  Re-rendered with Slint 1.18.1 (femtovg, headless, 2x)
    ├── gallery.png            48-tile full toolkit showcase (3064x5464 @2x)
    ├── new-hig-components.png 16-tile expanded component showcase (3064x1880 @2x)
    ├── malva-hig-components.png  same sheet as new-hig-components.png
    ├── demo-controls.png      Light & Dark 4-panel control specimen sheet
    ├── demo-checkbox.png      Light & Dark checkbox specimen sheet
    └── demo-radio.png         Light & Dark radio button specimen sheet
```

## Quick Start

```slint
import { Switch, Slider, SegmentedControl, Button, ButtonKind, MalvaCheckbox, MalvaRadioGroup, Theme } from "slint/malva.slint";

export component App inherits Window {
    background: Theme.page;
    default-font-family: Theme.font-family;
    VerticalLayout {
        padding: Theme.space-5;
        spacing: Theme.space-4;
        Switch { on: true; }
        MalvaCheckbox { text: "Enable Malva compositor effects"; dark: true; checked: true; }
        MalvaRadioGroup { model: ["Automatic", "Light", "Dark"]; current-index: 2; dark: true; }
        Slider { value: 0.62; }
        SegmentedControl { options: ["Day", "Week", "Month"]; }
        Button { label: "Continue"; kind: ButtonKind.primary; }
    }
}
```

## Keyboard, focus & accessibility

Every control can be reached with **Tab** and works without a pointer:

| Control | Keys |
|---|---|
| Button, IconButton, CircleButton, Switch, Checkbox, RadioButton, ListRow, SidebarRow, DisclosureControl, … | Space / Return activates |
| Slider, VerticalSlider | ← → ↑ ↓ step, PageUp / PageDown ×10, Home / End |
| SegmentedControl, TabBar, PageDots, TabView, PathControl, RatingIndicator | ← → (Home / End) |
| Stepper | Tab to − or +, Space / Return |
| Combobox, PopupButton, PullDownButton, ContextMenu, MenuBar | ↑ ↓ move (jumping over separators and disabled items), Return chooses, Esc closes |
| OutlineView, ColumnView, CollectionView | arrows move, → / ← expand / collapse or change column, Home / End |
| SplitView dividers | ← → (Shift = bigger steps) |
| DigitEntry, VirtualKeyboard | type digits, Backspace deletes |

The keyboard-focus ring is the same everywhere (`FocusRing`, accent at 65 %) and shows only for keyboard focus, never for a click.
Controls that can be switched off take `enabled: false` (50 % opacity, no input). Roles, labels, values and default actions are exposed
to assistive technology (`accessible-role`, `accessible-label`, `accessible-value`, …), so screen readers and UI-automation tools can
see and operate them. Build your own clickable control on `Pressable` to get all of this for free:

```slint
import { Pressable, Theme } from "slint/malva.slint";

Rectangle {
    background: hit.pressed ? Theme.faint : (hit.hovered ? Theme.surface-hi : Theme.surface);
    hit := Pressable { ring-corner: 12px; accessible-label: "Add"; clicked => { root.add(); } }
}
```

## Using the toolkit in an application

Copy `vendor/Malva-ui-toolkit` (made by `tools/make_vendor.sh`) into the project, register it as the `malva` library in `build.rs`, and import from it:

```rust
// build.rs
let mut libraries = std::collections::HashMap::new();
libraries.insert("malva".to_string(), std::path::PathBuf::from("vendor/Malva-ui-toolkit/slint"));
let config = slint_build::CompilerConfiguration::new().with_library_paths(libraries);
slint_build::compile_with_config("ui/app.slint", config).unwrap();
```

```slint
import { Theme, Button, ToolButton, Glyph, ThemeIcon, Switch, SearchField } from "@malva/malva.slint";
```

Set `Theme.dark` once for light or dark. Icons are `Glyph { name: "search"; }` (one colour) and `ThemeIcon { name: "files"; }` (full colour); names are in `icons/ICONS.md`.
A control that should not keep its own state takes `auto-toggle: false` / `auto-select: false`. What was added for the Malva apps is listed at the end of [`FIXES.md`](FIXES.md).

## Testing

```sh
SLINT_VIEWER=/path/to/slint-viewer \
SLINT_SDK=/path/to/Slint-cpp-1.18.1-Linux-x86_64 \
tools/test.sh
```

1. `tools/check-all.sh` compiles every `.slint` file (`tests/all-components.slint` instantiates every exported component).
2. `tests/run_runtime_tests.py` drives small test windows through the viewer's MCP server (needs `slint-viewer` 1.18+ and `xvfb-run` on a headless box).
3. `tools/smoke.sh` builds the C++ smoke test against the SDK and compares its output with `tools/smoke-expected.txt`.
