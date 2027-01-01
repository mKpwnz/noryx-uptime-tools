# NORYX UI

Shared Rust/GPUI component library consumed by Uptime Tools and the independent Component Lab application. It has no dependency on Uptime Tools and contains no game/save discovery or migration code.

Agents: read [AGENTS.md](AGENTS.md) first. API recipes and ownership rules: [Component integration](docs/COMPONENTS.md).

## Ownership

- `theme.rs`, `tokens.rs`: System-compatible light/dark palettes, Blue/Lime accent roles and shared 12/14/15/16/18/22 px typography tokens.
- `components/`: one focused module per base renderer (button, select, navigation, heading, island, settings row, branding, window controls and related components). `components/mod.rs` is only the module index.
- `badge.rs`, `sidebar.rs`, `input.rs`, `text.rs`, `switch.rs`, `status_bar.rs`: their respective components and closely related types/helpers.
- `palette.rs`: shared semantic colors and control sizes; component renderers reuse these values.
- `input.rs`: reusable text input and keyboard/clipboard behavior.
- `motion/`, `scroll/`: actual hover, crossfade, smooth-wheel and draggable-scrollbar behavior.
- `header.rs`, `window_*`: shared header gestures and native window operations.
- `assets/`: canonical UI SVGs and bundled Exo 2 with its OFL license/provenance.

Both applications depend on this package by path. Update components here rather than copying styling into a consumer. Application-specific renderers live in `crates/noryx-uptime-ui`. Tools and the Lab application-specific gallery depend on that package; generic UI has no game-domain components.

```rust
use noryx_ui::{Accent, Theme};
let ui = Theme::new(true, Accent::Blue);
let action = ui.button("example", "Primary action", true, true);
let switch = ui.switch("previews", true, true);
```

Install bundled fonts through `noryx_ui::install_fonts(cx)`, register `Assets` with GPUI, and place the current Theme in GPUI globals. Consumers may select `Typography::Exo2` or `Typography::System`; no system font installation is required.

## Verification

The full repository build checks every workspace package and builds both applications. In-memory GPUI tests cover hover on Windows and Linux. Linux also checks layout, event dispatch and crossfade input ownership without opening desktop windows. Native window appearance remains a separate manual check.

Exo 2 is distributed under SIL OFL 1.1; see `assets/fonts/OFL.txt` and `provenance.json`. Its upstream source is [Google Fonts](https://github.com/google/fonts/tree/main/ofl/exo2). Input behavior retains its Apache-2.0 attribution to GPUI examples. Library code is MIT; included icon/font notices retain their own licenses.

Enabled controls show at least 80% of the hover tint on the first frame and fade out within 70 ms. Unselected select options use a transparent resting surface. The selected option uses the same neutral fill as hover and a checkmark. Neutral fill indicates mouse hover or keyboard focus on other options; use `select_option` rather than `selection` in dropdowns. Both applications consume this renderer.

Labels are flex columns all the way to the actual text leaf. Optional `text::TextAudit` records bounded in-memory evidence of text bounds, font sizes and soft wraps when explicitly enabled; it performs no recording in a normal app session and has no filesystem or capture access. Native window framing is shared by both consumers.

## Advanced catalog (optional)

Enable `noryx-ui = { path = ".../crates/noryx-ui", features = ["catalog"] }` to use `noryx_ui::catalog::controls`. This is a pinned GPUI 0.2.2-compatible `gpui-component` 0.5.1 facade using the internal Icons catalogue. No CPUI or WebView dependency is used. Tools intentionally enables this feature for the actual shared notification renderer; the Lab demonstrates the full catalog.

Call `catalog::init(cx)` once after creating the application. Use `catalog::Root` as the window root for focus traversal, dialogs, sheets and notifications. It does not install a titlebar. Include its dialog/sheet/notification layers in the consumer view, and call `catalog::apply_theme(ui, window, cx)` when appearance changes. This adapter shares NORYX colors, Exo 2, a 16 px rem grid (preserving 8 px layout gaps), 15 px body text and 4/8 px control/island radii. Register the normal `noryx_ui::Assets`; it also supplies catalog icons when the feature is enabled. No separate asset directory is needed at runtime.

`catalog::Kind::ALL` describes 33 additional routes. The optional controls cover checkboxes, radio groups, sliders/range sliders, number/multiline/password inputs, searchable comboboxes, calendars/date/date-range pickers, color pickers, tabs, accordions/collapsibles, breadcrumbs, avatars, alerts, progress, skeletons, tooltips/popovers, dialogs/sheets/toasts, context/dropdown menus, virtualized tables/trees, description lists, keycaps, tags and dividers. Each has a separate live Lab page. Synthetic table rows and input stepping are bounded; the Lab has no game/save dependency.

Existing NORYX components remain canonical for their current callers. New controls retain upstream interaction behavior and some internal geometry for the first review; this is not a claim that every CPUI control or appearance is reproduced. Theme changes belong in the adapter, not duplicate consumer implementations. The control base is Apache-2.0; complete Lucide ISC / Feather MIT icon notices are preserved in `NOTICE-LUCIDE` and included by the Lab license command. Full builds embed dependency notices in the executable (`--licenses`).

## Consistency and previews

`ControlSize::{XSmall, Small, Default, Large, XLarge}` uses 24/28/32/36/40 px control heights with matching fonts and insets for native and advanced controls. `ButtonVariant` and `PALETTE` centralize Primary, Secondary, Success, Warning, Danger, Info, Violet and Cyan. Disabled controls suppress interactive hover and actions. Badges fit content by default; `badge_stretched` is the explicit opt-in.

The Lab shows a single full-width preview. Its page-header Light/Dark toggle changes the normal application theme through `catalog::apply_theme`, preserving existing input and selection entities. Preview panels use 16 px padding and 12 px internal spacing; islands share 8 px gaps.

The compatible advanced base is maintained as an attributed Apache-2.0 path patch in `vendor/gpui-component`, rather than changes in a developer's Cargo cache. `NORYX_PATCHES.md` records its origin. The public integration stays behind `noryx-ui/catalog`.

`catalog::table_model` supports typed text, numeric, enum and array columns with combined filters and numeric sorting. `catalog::data_table::DataTable` supplies sorting/filter popovers; `catalog::color_editor` supplies Presets, HSV field and synchronized HEX/RGB/HSL editing. Invalid color/filter input preserves the last valid value.

`catalog::dialog::open` and `catalog::sheet::open` capture and blur only this process's own client surface on Windows, on a worker thread, in memory. The image is discarded when the corresponding overlay closes; it is never a desktop/cursor recording or written to disk. If capture is unavailable, including Linux with this GPUI version, the standard dim overlay is used. It is a static backdrop while a modal blocks interaction, not a live GPU blur. Keep the 64 px caption area usable. Sheets are inset islands spanning the available content height, with a scrollable body; notifications anchor at bottom right with borderless semantic surfaces. Settings rows use the island background token.


`tooltip::text(id, label, child)` wraps a core control with the shared 120 ms tooltip host. The optional catalog registers the same host for its button/switch tooltip metadata. Timing uses GPUI public prepaint/tooltip APIs, without modifying GPUI's Cargo-cache sources. Color-editor tabs use the shared segmented variant.


`catalog::notifications` also exposes the same Notification/NotificationList renderer and a bottom-right layer for an existing native application root. Tools uses this integration for license-export and editor feedback, with no second toast implementation. Initialize/apply the catalog theme before rendering these notifications.

## Icons

`noryx_ui::icons` provides the shared `Icon` component and typed `IconName` catalogue.
It is available without the optional advanced-catalog feature. Register the normal
`noryx_ui::Assets` once; all artwork and category metadata are embedded and work offline.
Cargo compresses the SVG pack at build time. The first icon lookup expands it
once in memory, retaining the original bytes and catalogue offsets.

```rust
use noryx_ui::icons::{Icon, IconName};

let home = Icon::new(IconName::Home01).size(24.0).color(ui.foreground());
let sized = Icon::new(IconName::Search01).control_size(noryx_ui::ControlSize::Default);
let configured = IconName::from_name("home-01"); // Option<IconName>
let matches = noryx_ui::icons::search("arrow down", Some("arrows"));
```

Icons inherit text color unless explicitly tinted. `size` uses logical pixels
(8–256, non-finite input falls back to 24); `control_size` uses the common
24/28/32/36/40 px scale. The component is a normal GPUI child, so existing buttons,
menus and labels can compose it without changing their interaction behavior.
`IconName::path()` also supports existing SVG-path consumers through the normal
asset source, under the separate `noryx-icons/` namespace.

The Icons area in Component Lab has the official category sidebar, a live name
search and a continuously scrollable virtualized grid. Clicking an icon opens
the shared details modal with all five sizes and a Copy code action. Light/Dark changes preserve its selection,
query, category and scroll position. New/unmatched package entries remain available in
Uncategorized; category counts describe the embedded package.

Artwork: **Hugeicons Core Free Icons 4.4.0**, 6,100 definitions, Stroke Rounded,
MIT. Full notice: `assets/icons/LICENSE.md`; exact package integrity, SVG hash,
website/package differences and category snapshot date: `assets/icons/provenance.json`.
The 59 website categories are frozen in `assets/icons/categories.json`.
No Pro assets are included. Keep this attribution when redistributing the sources.

Rebuild or verify the pinned conversion from the official npm archive:

```powershell
python crates/noryx-ui/tools/import_icons.py --archive PATH_TO_core-free-icons-4.4.0.tgz
python crates/noryx-ui/tools/import_icons.py --archive PATH_TO_core-free-icons-4.4.0.tgz --check
```

The importer verifies SHA-512 before reading shape arrays, never executes JavaScript
or extracts archive paths, and preserves SVG geometry. It converts currentColor to
white for GPUI's tint mask. Category snapshots are explicit inputs; ordinary builds
and app startup never fetch remote assets or metadata.

### Font alignment

`fonts::FontProfile` owns each family's optical baseline adjustment in em.
`install_fonts` registers an in-memory copy of bundled Exo 2 using the `fonts::EXO2`
profile (-0.018 em). Its TrueType hhea and OS/2 ascent/descent pairs move together;
line heights, glyph outlines, widths, kerning and variation data remain unchanged.
The original licensed font file is preserved. Checksums are rebuilt before GPUI
registration. The correction therefore applies to **all** GPUI text: core labels,
raw strings/badges, catalog controls, tables, tooltips, modals and editable text.
Do not add per-component top offsets or manually move carets/selections.

`Theme::font_profile` and `Theme::font_family` use the same profile. System typography
uses its native metrics with zero adjustment. When adding a bundled TrueType family,
provide one profile and register it with `fonts::register_font`; select that profile
centrally rather than changing component geometry. Recheck mixed-case, capitals,
descenders, diacritics, multiline text and all control sizes in Light/Dark. A font
profile adjusts the baseline, not the deliberate padding/alignment of a layout.

The optical reference is the **cap-height band**, centered against control and icon
boxes. Exo 2's geometric correction is -0.054 em, from source ascent 999, signed
descent -201, cap height 690 and 1000 units/em. GPUI floors Windows/Linux glyph
baselines to device pixels, so the profile adds a shared +0.036 em raster allowance
(about half a pixel at 14 px): the final offset is -0.018 em. This keeps regular
editable text and semibold labels balanced across all five control sizes. The
allowance belongs to the font profile, never to an input/button/menu renderer.
Do not center lowercase ink mass: that raises capitalized labels too far. Metric
and editable-line geometry regressions protect both the reference band and shared
line centering. Re-evaluate the profile against real captures when changing fonts.

### Component organization and simple construction

Keep one module per independent component. Closely related types stay together:
`Sidebar`, `SidebarGroup` and `SidebarItem` share `sidebar.rs`; badge variants share
`badge.rs`. Stateful components may use a component folder for implementation/tests.
Advanced catalog adapters live under `catalog/`; their actual attributed renderers
already have component files under `vendor/gpui-component/src`. Do not duplicate
those implementations merely to create another file for each catalogue entry.

File organization does not add consumer ceremony: continue using `ui.button(...)`,
`ui.badge(...)`, `SidebarItem::new(...)` and the existing catalog exports. Generic
renderers belong here; application-specific composition remains in the consumer.
See docs/COMPONENTS.md for color, compact and multiple-badge examples.
