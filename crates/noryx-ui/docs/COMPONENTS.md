# NORYX UI component integration

Agents start with [AGENTS.md](../AGENTS.md) and the crate [README](../README.md).
The library owns generic rendering/interaction; applications own their data, routes,
selection and asynchronous work. Component Lab exercises the same renderers.

## Core setup and API map

Register `Assets` on the GPUI Application, call `install_fonts(cx)`, and keep the
current `Theme` in GPUI globals. Reapply the optional catalog theme on Light/Dark
changes. Persist entities and scroll handles in the owning view rather than render.

| Module / API | Use |
| --- | --- |
| `Theme`, `tokens`, `ControlSize`, `ButtonVariant` | Shared palettes, typography, geometry and semantic controls |
| `Theme::button_variant`, `select_trigger_sized`, `select_option` | Native buttons and popup rows with shared states |
| `input::TextInput` | Single-line text, selection, clipboard, IME and Unicode word selection |
| `sidebar::{Sidebar, SidebarGroup, SidebarItem}` | Flat/grouped navigation and custom card lists |
| `Badge`, `BadgeVariant`, `Theme::badge` | Intrinsic-width neutral/semantic badges, compact sidebar badges and explicit full width |
| `icons::{Icon, IconName}` | Typed internal SVG catalogue, tint, sizes and search |
| `scroll::{ScrollState, Area}` | Persistent smooth wheel/drag scrollbars |
| `motion`, `tooltip` | Shared hover/crossfade behavior and 120 ms tooltips |
| `header`, `window`, `placement`, `shell` | Integrated caption, native operations and bounded window placement |
| `markdown` | Native bounded Markdown without executable/remote content |
| `catalog::controls` | Optional advanced inputs, calendars, menus, tables, trees and other controls |
| `catalog::{dialog, sheet, notifications}` | Shared modal/side-sheet/notification entry points |
| `noryx-uptime-ui` (separate crate) | Application-specific savegame/snapshot/mod card renderers |

## Sidebar: flat or grouped

Store one `ScrollState` per sidebar in the consumer. Stable IDs isolate multiple
sidebars; selection and routing stay in that consumer. The frame uses 320 px by
default, shared islands and a persistent draggable scrollbar when overflowing.

```rust
use noryx_ui::{
    icons::IconName,
    sidebar::{Sidebar, SidebarGroup, SidebarItem},
};

let sidebar = Sidebar::new("workspace-nav", &self.nav_scroll)
    .header(ui.section_title("Workspace", 3, None))
    .toolbar(ui.island().p_2().child(self.search.clone()))
    .group(
        SidebarGroup::new("general", "General")
            .item(
                SidebarItem::new("overview", "Overview")
                    .icon(IconName::DashboardSquare01)
                    .selected(self.route == Route::Overview)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.route = Route::Overview;
                        cx.notify();
                    })),
            )
            .item(SidebarItem::new("locked", "Unavailable").disabled(true)),
    )
    .group(
        SidebarGroup::new("content", "Content")
            .item(SidebarItem::new("files", "Files").icon(IconName::Folder01).badge(ui.badge("12", false))),
    );
```

For a flat sidebar, call `.item(...)` directly on Sidebar instead of `.group(...)`.
Header, toolbar and footer are optional independent slots. `.content(element)`
supports existing card lists or custom group content without duplicating the frame.
Give the frame a bounded height through its parent; do not add another scrolling
container around its content. Groups are labeled sections; they do not impose
routes, filtering, expansion rules or persistence. Disabled items have no hover
or click action. Selected navigation items use a neutral fill and an accent-colored icon, with
neutral text and no checkmark. Flat items and items within groups have identical
4 px gaps. Use `.badge(ui.badge(count.to_string(), false))` for a right-aligned
shared badge. Each call appends; `.badges([...])` appends several in order.
Standard Badge components become compact automatically in a sidebar: 18 px high,
12 px text, 16 px line-height and 6 px horizontal padding. Multiple badges have
4 px between them and share one right-aligned slot. Rows/groups always fill the
scroll viewport; badge presence must not change row width.

The Lab's actual component navigation and Icons category navigation use Sidebar.
The Sidebars route demonstrates independent flat/grouped live examples.

## Badges: colors, title rows and multiple sidebar badges

```rust
use noryx_ui::BadgeVariant;

// Standard: 24 px high, content width; no alignment override.
let beta = ui.badge("BETA", false).variant(BadgeVariant::Primary);
let count = ui.badge("12", false);            // neutral
let subtle = ui.badge("NEW", true);          // subtle accent surface
let small = ui.compact_badge("4", false);    // 18 px outside a sidebar
let full = ui.badge_stretched("Status", false); // explicit full width

let item = SidebarItem::new("kubernetes", "Kubernetes")
    .icon(IconName::Container)
    .badge(ui.badge("BETA", false).variant(BadgeVariant::Primary))
    .badge(ui.badge("12", false));
// Equivalent: .badges([beta, count])
```

For **filled NORYX blue** in Tools use `BadgeVariant::Primary`; `Accent` is the
subtle blue surface with accent text. Both follow the current theme. All semantic
fills/contrast foregrounds come from the same palette as buttons:

| Variant | Appearance |
| --- | --- |
| `Neutral` | Neutral surface with muted text (the default) |
| `Accent` | Subtle current-accent surface and accent text |
| `Primary` | Filled primary blue |
| `Success` | Green |
| `Warning` | Yellow |
| `Danger` | Red |
| `Info` | Light blue |
| `Violet` | Violet |
| `Cyan` | Cyan |

Use `.variant(...)` to choose a palette color. Standard GPUI styling remains
available, including `.bg(gpui::rgb(...)).text_color(gpui::rgb(...))` for explicit
RGB colors (`ui.rgb(...)` resolves semantic Theme tokens), `.px(...)`, `.h(...)`, font/line-height and explicit width overrides.
`BadgeVariant::ALL`/`.name()` support galleries. Do not copy palette hex values
into consumers or add top offsets to align badges.

A title composition uses the ordinary shared row alignment:

```rust
ui.island().p_4().child(
    div().flex().items_center().gap_2()
        .child(ui.label("Kubernetes", TEXT, FONT_HEADING))
        .child(ui.badge("BETA", false).variant(BadgeVariant::Primary))
        .child(ui.badge("3", false))
)
```

The component measures its styled text/padding at layout time. A badge stays
content-wide in a stretching column without forcing `align_self: FlexStart`,
so the parent's center/end/start alignment continues to work in rows and columns.
SidebarItem automatically applies the compact preset to standard Badge components;
there is no need for local `.py(1)`/line-height hacks. Custom non-Badge slot elements
retain their own styling. Badges are passive content; navigation/actions belong to
the owning row.

**Approved API migration:** `Theme::badge`, `compact_badge` and `badge_stretched`
return `noryx_ui::Badge`, rather than `gpui::Div`. Ordinary builder/child calls stay
the same. Explicit helper return annotations must change to `Badge` (or an
appropriate `impl IntoElement`). The user explicitly approved this migration;
coordinate Tools-owned type annotations in the Tools chat.

## Icons and virtualized browsing

```rust
use noryx_ui::icons::{Icon, IconName};

Icon::new(IconName::Home01).size(24.0).color(ui.foreground());
let named = IconName::from_name("home-01");
let results = noryx_ui::icons::search("arrow down", Some("arrows"));
```

The optional catalog's `IconNamed` adapter accepts the same names directly, e.g.
`controls::button::Button::new("show").icon(IconName::View)`. Compatibility SVG
paths used by older consumers and advanced controls resolve to this catalogue.
There is no second functional icon asset pack or fallback. Original NORYX logos
remain separate branding vectors. Keep the notices/provenance shipped in assets/icons.

Icons in the Lab use a virtualized uniform-row grid with one persistent
UniformListScrollHandle. Only visible rows are built/rasterized; all results remain
continuously scrollable. Search/category changes reset the viewport. Theme changes,
focus changes and modal opening preserve it. Detail information opens on click in
the shared modal, including all five sizes and a Copy code action.

## Modal: reuse the existing shared Dialog

Enable the catalog feature, initialize/apply its theme and use catalog::Root with
its dialog/sheet/notification layers, as demonstrated by Component Lab. Do not
open another Root or create a nested deferred layer inside an existing popup.

```rust
noryx_ui::catalog::dialog::open(window, cx, move |dialog, _, cx| {
    let ui = noryx_ui::Theme::get(cx);
    dialog
        .title("Details")
        .width(gpui::px(640.0))
        .child(ui.label("Reusable modal content", noryx_ui::TEXT, noryx_ui::FONT_BODY))
});
```

Dialog already supplies close/Escape/backdrop handling and focus restoration.
Windows uses only an in-memory capture of the application's own client surface
for blur; Linux falls back to dimming. The capture is discarded on close and
never records the desktop. Keep the caption/window controls usable.
Use an Entity child for stateful details rather than recreating inputs on each paint.

Existing native application roots may adopt the notification list independently;
do not replace their root just to show a toast. A modal integration into such a
consumer needs an explicit overlay integration task.

## Notifications

The same Notification/NotificationList renderer serves Lab and native-root consumers.

```rust
use noryx_ui::catalog::notifications::Notification;
use std::time::Duration;

let note = Notification::success("Changes saved.").title("Completed");
let longer = Notification::info("Read this message.")
    .duration(Duration::from_secs(20));
let persistent = Notification::warning("An action is required.").autohide(false);
```

Default minimum reading times: info/success 8 seconds, warning 12 seconds and error
15 seconds. Message/title length extends this to at most 30 seconds; action
notifications receive at least 15 seconds. An explicit duration is bounded to
1–300 seconds. Hover pauses the remaining time and leaving resumes it.
Close is always visible. Neutral application surfaces and shared text colors
keep notifications aligned with the UI; the icon communicates the semantic tone.

## Input and select behavior

TextInput supports single-click caret positioning, Shift extension, double-click
word selection, double-click dragging by whole words and triple-click selection.
Word ranges preserve Unicode grapheme boundaries, including combining accents.
Advanced catalog inputs retain their native word-selection implementation.
Select rows explicitly center their text line and checkmark slot; use the shared
renderer rather than a consumer-specific positional offset.

## Validation

Run `cargo fmt -p noryx-ui -p noryx-component-lab -- --check`, strict Clippy
and relevant UI/Lab tests. In a shared checkout, leave unrelated formatting
failures and the other application owner's in-progress files untouched. A complete
optimized Lab build uses the existing generated notices through NORYX_NOTICES_FILE
and `cargo build -p noryx-component-lab --release --locked`. Refresh only the fixed
Lab development executable for a UI-only task. Do not call the whole Tools/export
pipeline as a substitute.

The Linux in-memory GPUI test context covers real mouse/key dispatch, virtualization
and overlay interactions without desktop windows. Native app-owned captures always
need fresh consent for the specific app/purpose/scope. Keep evidence under review/.


The shared brand renderer retains the original SVG geometry. A 2 logical px optical
vertical correction aligns the symbol's visible center with the combined wordmark
and Exo 2 subtitle ink, whose line-box center differs from its visible center.


Navigation labels use a single explicit 20 px line-height through
Theme::navigation_label. The optical baseline correction is owned by fonts::FontProfile
and applies to all text, including main-menu destinations, legacy compact sidebar
adapters and SidebarItem, without moving individual component boxes.

Selects, popovers and menus open with a 90 ms fade inside their existing surface.
The surface is visible and interactive from its first frame. Value-option hover
uses a separate 70 ms transition, with 2 px separation between option backgrounds.
The catalog registers the same motion provider for the attributed control base.
Do not add timers before opening or create a nested deferred select popup.

## Typography integration

Call `install_fonts(cx)` once before opening a window. `fonts::FontProfile` applies
one em-scaled baseline correction at font registration, including raw GPUI strings
and catalog/editor text. Exo 2 uses -0.018 em; System uses native metrics. Keep every
component's geometry independent of the family. For another licensed TrueType font,
register its original bytes with `fonts::register_font(profile, bytes, cx)` and return
that profile from the theme's central font selection. See the crate README for the
metric normalization contract. Do not copy offsets into labels or move input carets.

## Native Tools integration

Full consumers host their view in catalog::Root and render its dialog layer.
Use catalog::dialog::open_if for operation-driven dialogs whose async backdrop
may finish after the operation is canceled or superseded. The predicate is checked
before opening. Dialog hitboxes start below the 64 px caption area.

Persistent catalog SelectState entities expose open_menu/is_open/dismiss for
application route coordination. The Select owns popup placement, focus, keyboard
and neutral selection/checkmarks; never copy those renderers into consumers.

Sidebar::area selects an independently retained ScrollState area for card-list
consumers. Sidebar still owns viewport padding and scrollbar geometry.

TaskList::new(id, items) renders up to 64 TaskItems with TaskStatus::{Pending,
Active, Complete}; .activity(text) adds the current-activity island. Consumers
provide progress states and labels, without duplicating checklist geometry.

## Tabs

Use `TabBar::segmented()` for compact page sections below the title. The track
wraps its labels with a 6 px inset on each side. The selected tab uses the
theme background and accent text. Both underline and segmented tabs use the
same control heights as buttons (24, 28, 32, 36 and 40 px). The track inset is
outside the clickable tab height.

## DataTable row actions and updates

DataTable::row_actions(cx) enables an XS (24 px) Open action column and emits
data_table::RowAction { source_row } for its button or a row double-click.
source_row indexes the original supplied rows, independent of filters/sort.
The consumer owns record identity, routing and detail content.
DataTable::replace_rows validates the new rows before mutation and preserves
column filters/sort/search; search(query,cx) adds bounded case-insensitive search.
Use distinct_filters for text columns with a known set of values. The filter
shows up to six complete rows and scrolls larger sets. Domain-specific detail
pages and their navigation belong in the consumer.


DataTable::fill_column(index, cx) lets one content column absorb the table's own
measured available width. Row actions remain an intrinsic 76 px column with a
blue XS Open button. There is no trailing filler cell. The consumer retains
stable record identities separately from any visible record-ID column.
For consumers with their own bounded, independent scrolling regions, shared
Dialog supports content_scrollable(false); the default remains true.
