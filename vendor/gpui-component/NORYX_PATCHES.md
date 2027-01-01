# NORYX control integration

Upstream gpui-component 0.5.1, commit 0f0ab35233212f8f3277028995caf0c41e13ee6c. Apache-2.0; original attribution and license are retained. This private workspace patch is not published as the upstream crate.

NORYX modifications provide shared control sizes/surfaces, compact menus/trees, reliable accordion/slider state, corrected contrast and application-safe overlay placement. Changed source files carry a NORYX modification notice. The stable public application facade remains noryx-ui/catalog.

Detailed changes: 24/28/32/36/40 px input grid; neutral input and menu surfaces; password suffix insets and disabled handling; slider geometry reveal; controlled accordion disabled state; centered bold avatars; compact breadcrumb hover; tab cursor/disabled contrast; reduced popover padding; bottom-right semantic notification surfaces; full-height inset sheet layer; table selection below text; optional neutral custom popover triggers; optional memory-only app backdrop supplied by the NORYX facade.

The original library source, locales and Apache license are retained. The vendored base is excluded from workspace membership and patched through Cargo's normal `[patch.crates-io]` mechanism. The adapters and consumer packages remain normal workspace members.

Side sheets fill the available content height below the 64 px caption area, preserving 8 px outer insets and a bounded scrolling body. The NORYX facade supplies an optional in-memory app-only blurred backdrop, cleared on close.

Sliders expose the shared Sizable interface (Small/Medium/Large), preserve the original default thumb/track geometry, reveal only after valid layout, and render disabled thumbs without event handlers.

Popover triggers and deferred popup contents use separate event subtrees so clicking an embedded control cannot retoggle the original trigger.

Size adds XLarge and aligns all five NORYX control heights/fonts/insets. GPUI 0.2.2 forbids nested deferred drawing. Alerts use borderless tinted surfaces.

Table filter operators compose the canonical NORYX select trigger and option controls in flow inside their popup. The advanced standalone Select retains its established anchored/deferred rendering. The popup path is covered by a real mouse-selection regression.

Notification outlines are omitted in favor of semantic surface fills. Tooltip button/switch metadata accepts an optional consumer-provided timing host; NORYX registers its shared 120 ms host and other consumers retain the standard GPUI fallback.


Notification refinement: neutral application surfaces with semantic internal icons,
text-aware 8/12/15 second minimum reading times (30 second adaptive cap), explicit
1–300 second overrides and cancelable timers that pause on hover. Close stays visible;
clearing/replacing notifications cancels their owned timer tasks. Select options use
explicit line-height and centered inner content. All legacy icon paths resolve through
the NORYX internal catalogue; the separate upstream icon-asset dependency is removed.

Two legacy highlighter imports of std::usize were removed so current Linux
checks use the primitive usize constants without deprecation warnings.


Popup motion refinement: existing select/popover/menu surfaces receive a 90 ms
opening fade; no additional deferred layer is created. Select option rows use the
host-provided 70 ms neutral hover renderer and an explicit 2 px outside gap.
Popup-menu item spacing is also explicitly 2 px. Without a host hover provider,
the standalone base retains its normal hover behavior.
Enabled Select triggers and option rows use the pointer cursor across their
entire surface. Disabled controls retain the default cursor.

Menu item hover/keyboard highlighting uses the same host motion provider. The menu's
routing hover callback remains on a geometrically matching event wrapper because
GPUI allows only one on_hover listener on an element; the animated child owns its
own pointer tween. Disabled items install neither routing hover nor click actions.

Tools integration: SelectState exposes open_menu, is_open and dismiss lifecycle
methods so consumer-owned enum/theme states can close on route changes without
reimplementing the popup. Keyboard, focus and option drawing remain upstream.
Dialog overlay hitboxes now begin below the 64 px caption area, matching the
facade backdrop; modal contents are offset accordingly, retaining native caption
controls during blocking operations.

The advanced Select uses a reserved leading 16 px checkmark slot and the same
neutral committed/hover fill as the core value-select. A committed-value marker
is separate from transient keyboard highlighting; arrow navigation does not
misrepresent an unconfirmed option as the saved value.


Dialog::content_scrollable(bool), default true, allows consumers with independently
bounded scroll regions to disable the redundant outer scroll layer. Tools uses
this for record/activity dialogs; native caption-safe overlay behavior is retained.

The shared dialog close button uses the pointer cursor to match clickable controls.
Keyboard dismissal and close callbacks retain their existing behavior.

TableState::set_column_width updates a validated single column without clearing
all measured header bounds. Responsive fill columns use this path rather than
refreshing the complete column catalogue during prepaint.

Tabs follow the shared control height and font through XL. The segmented
track fits its contents with 6 px insets and retains the original active tab style.

## Islands controls for Tools

The opt-in Select appearance uses a 6 px menu radius and 32 px options. Single selection uses a filled row and preserves the committed state during keyboard navigation. Striped data tables use a single rounded row surface, subtle internal column separators and no horizontal rules. Input handling, table delegates and scrolling stay with GPUI Component.
