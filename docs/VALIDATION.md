# Native migration validation

See [v0.1.12 native checks](RUNS_AND_COMPATIBILITY.md) for Uptime 0.2.1 and 0.2.2. The following sections preserve historical evidence.

Tested on 2 December 2026 with Uptime 0.1.87, protocol 83, save version 67 and the bundled SDK. All worlds were independent development fixtures. No player save or installed package was modified by these tests.

## Reproduced limitation

Selecting additional installed gameplay packs before loading an existing save does not add them. The native runner logs that the pack is not part of the world and loads without it. Merely installing or enabling a mod does not extend an existing save's registered pack set.

## Verified path

1. A separate native world was created without either NORYX hardware pack. A second fixture included an existing vanilla host, switch, rack, uplink, one customer, one workload and one hour of simulated progress.
2. The Rust migration core appended the validated hardware registrations to a copy, including ID, version, native SDK hash, gameplay/client requirements and pack kinds. All bytes outside the `mods` value were preserved.
3. Uptime's native load path accepted the copy and rebuilt its catalog: all 37 Server Collection SKUs and all 14 Networking SKUs appeared.
4. Native control and migrated worlds, loaded and saved without advancing time, differed only in `mods`. Cash, existing equipment, customer/workload data, progression, RNG and every other saved root field were identical.
5. A NORYX NX-AERO-1 host and NORYX NX-SW-1G switch were bought through native commands, delivered and racked in the test world. Native telemetry resolved six host ports and 46 switch ports, as well as their rack positions. This proves more than a metadata-only catalog listing.
6. The purchased/racked world was saved and loaded again natively; both devices and their connectors remained present.
7. Hardware bundles NORYX AI 0.1.8 and Game Hosting 0.1.3 were added with both hardware collections. The native catalog contained 37 Server Collection, 10 AI and 24 Game Hosting hosts. Compared with native control, only `mods` changed: scenario, rules, customer catalog, cash and progression remained identical.
8. A separate loopback co-op server accepted a joiner with matching art hashes, rejected a missing art pack and rejected a different hash at the same version. The local bootstrap seat was excluded from joiner assertions. No Steam or public networking was involved.

Selected user saves are **not** automatically declared natively validated. Each receipt records `staged_pending_native_load`; the user must load the new variant with the registered packs enabled. The tool does not launch Uptime or operate a player's live world.

The official SDK documents compatible version ranges, hardware reconciliation on update and matching art/locale hashes for multiplayer. The app preserves these rules and does not promise that arbitrary later hardware changes are lossless.

## Automated and UI checks

The eighteen Rust tests cover byte preservation (including non-JSON MessagePack map keys and floats), unknown registry fields, retention/removal of selected registrations, live-reference scans, automatic collision-free output names, SDK-style version ranges, dependency cycles, hardware/scenario bundles, malformed/truncated/trailing data, Steam VDF parsing, independent run/snapshot grouping, native caption style flags, Workshop image URL/payload limits failed-review progress, native frame limits, sandbox cash validation and automatic EDD upgrade filtering. The complete build runs formatting checks, strict Clippy, tests and an optimized build before producing portable output.

The built executable was also exercised end-to-end: four hardware packs added and natively loaded; unused AI/Game Hosting registrations removed and natively loaded; removal of racked NORYX hardware blocked; exact source and backup bytes checked; existing output overwrite refused; variant title and original thread ID checked.

The GPUI interface is in English and uses the user's NORYX branding and System/Light/Dark appearances. Unused hardware registrations can be queued for removal; live equipment/scenario references and remaining dependencies block unsafe removal. Real thread metadata and saved titles are read from Uptime's `threads.json` and per-save metadata. Mod management preserves both. Sandbox creation adds only its own new run-index entry, preserving existing entries and unknown fields and saving an exact index backup.

Version 0.5.0 uses rounded workspace islands, wider resizable Savegames/Snapshots columns, a top menu, full pending-change fills, readable versions/status badges, optional Steam previews and separate Settings categories. System appearance is the default, with persisted Light/Dark overrides and sidebar widths. Small text and status pairs are checked for a 4.5:1 minimum contrast in both modes. Editable settings use explicit controls; read-only information is marked and rendered as plain values. Inputs have borders and hover/focus feedback.

Activity dialogs receive a complete bounded step plan before the background operation starts. Actual scanning, validation and writing events advance a monotonic checklist and update bounded detail. Large change sets are summarized. Tests verify initialization, event ordering, detail bounds and failure behavior. Success/error callbacks close dialogs; operation identities ignore stale messages. The Windows caption remains OS-owned, with explicit caption/system-menu/resize/minimize/maximize styles. DWM caption/background/text colors follow the effective appearance. Icon rendering embeds seven sizes (16–256 px); the build loads final EXE resources and checks Windows product/version metadata.

The new GUI was not opened or operated automatically, respecting the user's stopped UI-testing session. Native caption interaction, visual layout and click testing remain pending manual review. The resource/style tests do not claim to replace those checks.

No copyrighted game models, SDK binaries, player saves or private test artifacts are distributed in this repository.

## Native sandbox creation

The Rust application directly communicates with a private installed SDK runner over bounded uncompressed JSON stdio frames. The runner is never started with Steam or a public listener. Maps and line choices come from its native catalog; each map supplies a newly booted native EDD profile. No game assets or runtime executable are bundled.

A 24-combination matrix covers four discovered maps × six native EDD profiles. Twenty-two compatible combinations succeed; MMR on Garage/Basement is refused because the chassis is deeper than the fixture rack, with no new save/index writes. Each successful result is reloaded a second time natively and checked for selected map, exact starting cash, matching root-level slots, exact index backups, zero customers/hosts/switches/workloads, chosen EDD/start line, matching power ports/cables/rack anchors, native modded marker, metadata title and new run name. Existing synthetic world bytes, index entries and unknown index fields remain intact. Native Metro EDD upgrades to 100 and 200 Gb/s succeed; 400 Gb/s is rejected by the actual handoff port limit.

The EDD is also recorded in the native sandbox progression step. Without that binding, the engine replaces it with the map's default on reload. Native site caps are preserved; the active EDD's WAN port constraints govern actual line upgrades. New worlds retain their fixed uplink rack and power infrastructure. No existing player world is an input to the creator.

Workshop preview lookup was verified for the four installed NORYX Workshop items, including actual cached image bytes. The GUI renders those files asynchronously and uses a neutral icon if preview lookup or image decoding fails.

Carrier and MMR equipment templates are produced through temporary private SDK scenarios. Known built-in SKU identifiers are used to ask the installed engine to instantiate equipment; port counts, media, chassis dimensions, power, start line and compatible upgrades are read from the resulting native saves/catalog. No proprietary template is distributed. The final sandbox copies only native equipment state and its progression binding, and has no temporary discovery-pack registration.

MMR is verified as 16 × 400G QSFP-DD, 2U, placed at U41–42 in full-depth Data Center/Campus racks. Native upgrades to 100, 200 and 400 Gb/s succeed and the 400G line survives another native save/load. Power ports, cables, rack routing, exact starting cash, empty customers/hosts/switches/workloads, run-index backups and preserved existing entries are checked. Metro EDD's 400G refusal remains independently checked.


## Version 0.5.1 workspace and modded status

The full build runs strict Clippy, 26 Rust tests, optimized compilation and embedded EXE asset/version checks. The new tests distinguish saved true/false markers, a historically modded save with no active packages, pending/unknown states and unsupported bytes. An unsupported synthetic file remains byte-identical after inspection. Both appearance contrast tests remain passing after darkening the palette.

Status lookup is asynchronous and scoped to the selected library group. A refresh advances its generation, so a response from an earlier library generation cannot update the refreshed list. Status is derived through the existing bounded CSIMC reader. Neither filenames, titles nor installed packages are used to infer the flag. New variants and creator outputs are already known to be gameplay-modded; no synchronous world parse is added to their UI completion callbacks.

The Components page reuses the actual visual factories and live text-input entity, not a second visual implementation. It does not write saves or change real sandbox inputs. No Computer Use was performed. Floating margins, layout alignment, image appearance, input focus and mouse behavior still require manual review.

The SDK transport, native sandbox creation, package validation and surgical migration modules are unchanged from 0.5.0. Their prior hash-bound native evidence remains identified separately in validation.json. New release metadata does not relabel old native test runs as a new binary test.


## Version 0.5.2 integrated controls and scroll viewports

Full build: 28 Rust tests, strict Clippy, optimized executable and embedded asset/version checks. The integrated-style test proves that system-menu/resize/minimize/maximize bits remain while WS_CAPTION is cleared. Source inspection of the pinned GPUI 0.2.2 Windows backend confirms that transparent titlebars use its non-client layout path and WindowControlArea Drag/Min/Max/Close map to native Windows hit tests/actions. The app uses disjoint regions: logo/free space for dragging, and dedicated controls for each action. No duplicate button click handlers or app-specific window subclass are installed.

The shared scrollbar implementation attaches persistent GPUI ScrollHandles to ten viewports. It paints from post-layout viewport/range/offset data, reserves a gutter and handles thumb drag/track click. Pure geometry tests cover content ratios, exact ends, overscroll clamping, short tracks and invalid/non-overflow inputs. These tests are not a claim of manual scrollbar interaction verification.

The GUI was not opened automatically. Actual hit testing, dragging, window state changes, scroll wheel/thumb/track behavior, two-column modal appearance and single-row EDD layout remain pending manual review. Synthetic CLI checks and byte-normalized comparisons keep the unchanged native/migration core evidence separate from UI interaction evidence.


## Version 0.6.0 controls and read-only diagnostics

The full build runs strict Clippy and 37 tests, optimized compilation, embedded icon/version checks and portable packaging. Inputs are 36 px high with 1 px borders; controls use 4 px and islands/flyouts 8 px corners. Appearance uses the shared keyboard-aware Select. Library headers are separate islands, and library scrollbar gutters are inset. Caption controls are contiguous 46 × 32 px surfaces at the top-right edge. The pinned Windows backend's start_window_move default is a no-op; dragging over menu items therefore posts native SC_MOVE after a four-pixel threshold, while disjoint native drag and caption-button regions remain in place. These are implementation/style checks, not manual interaction proof.

The actual product RAM reader was included by path in an isolated evidence collector. It opened only native children that collector created. A two-mod live-production test made 240 targeted snapshots: 122,880 accepted row instances, 3,392 distinct (mod ID, sequence) records, zero differences in all six fields against official private IPC reference replies. Initial bounded discovery read 124,058,176 bytes in 40 ms; targeted reads were 3,371 microseconds median and 5,009 microseconds maximum on that single synthetic run. These figures are observations, not performance guarantees. Reference production continued after sampling ended; this is a field-correctness/consistency proof, not a claim that every reference line was captured.

A native synthetic save/reload test accepted 4,064 row instances with zero field differences over twelve steps. Before activity, the stationary candidates accepted zero current rows. Separate Developer Mode off and empty-ring fixtures found zero owners and accepted zero rows; the subsequent official replies were also empty. No Developer log page or graphical game UI was used. A modeled ring test in the test process verifies stale owner-copy rejection, full wrap and sequence-reset rejection. Process identity tests reject changed creation time/path. Reader source rights are query/read only and exact-hash gating is enforced by the service.

REST tests verify a bounded GET to the expected route, missing-meta rejection and no redirect following. Local file tests preserve repeated lines and incomplete-line buffering, and recognize truncation. Source cancellation is immediate at the poll wait boundary. Offline missing fields remain unavailable; diagnostic tests distinguish completed requests, distinct causes and genuinely exhausted nonzero capacity. Logs retain repeated Info/Debug messages; heuristic findings have separate raw evidence. UI snapshot copying runs in a background task and rejects stale connection generations.

The diagnostics viewer and first attachment to a normal Uptime game session remain untested manually. Source identifiers explicitly distinguish live RAM, unconfirmed loopback REST, shared frontend/game file and selected offline save. Developer Mode and naturally advancing uniquely confirmed rings are required; static or ambiguous rings remain waiting/unavailable. No commands are sent to the game and no process memory is written. Original player files, installed mods, activation configuration, Steam and the game installation were not changed. The six native/migration core modules remain byte-normalized identical to the native-verified 0.5.0 baseline.

The developer tool's unlicensed source was inspected for functional reference and is not copied or distributed. Independently implemented rules and provenance are described in DIAGNOSTICS.md. GUI, titlebar, dropdown, scrollbar/filter interaction and ordinary-session attachment are explicitly pending manual review.


The exact final reader source was re-tested with the same two-mod fixtures: 240 accepted snapshots, 122,880 row instances and 3,392 distinct records, zero field differences; discovery 122,010,208 bytes in 43 ms, targeted reads median 3,801.5 and maximum 5,725 microseconds. The repeated native reload case again accepted 4,064 row instances with zero differences. No elapsed-time number is a normal-game performance guarantee.

The built executable's --diagnose-api performed actual GETs against an owned native child's loopback diagnostics endpoint and retained meta/publish sequence and raw evidence. Its --diagnose-save analyzed a native synthetic reload fixture, reported the captured save hash and left its bytes unchanged. The final regression also checks unchanged original save/metadata bytes, automatic mod variants, historical modded flags and byte-normalized equality of all six previously native-verified core modules. Ordinary-session attachment and UI operation remain pending; these CLI tests do not stand in for them.


## Version 0.6.1 user-reported window interaction correction

Manual feedback on 0.6.0 established that GPUI caption-hit regions did not operate the buttons or logo/whitespace dragging; menu-item dragging worked. Version 0.6.1 replaces these hit regions with explicit application handlers posting asynchronous Windows system commands to the app's own HWND. Minimize uses SC_MINIMIZE, maximize toggles SC_MAXIMIZE/SC_RESTORE according to IsZoomed, and close uses SC_CLOSE through normal window-close handling. No caption-hit handler remains in parallel. The full 64 px header captures drag starts except the 138 × 32 px caption-button rectangle; menu clicks remain navigation below the move threshold. Double-click toggles maximize.

The 34 px menu row has equal 15 px top and bottom spacing; the root adds no extra gap. Loading overlays start at the header boundary. The 39-test suite includes command mapping and header geometry (logo, menu, top/bottom whitespace, below-button whitespace, excluded controls/content). Style/resource tests remain separate from actual interaction. GUI interaction has not been automated and remains a manual review item.


## Public launch v0.1.0

The user explicitly reset the public version sequence to 0.1.0, followed by patch-only updates. Earlier 0.2-0.6 artifacts and the evidence above are internal previews and retain their original identities. Default builds expose only Mod manager, Settings and New sandbox. Diagnostics/Components require the opt-in preview-tools Cargo feature; default public builds do not start the diagnostics UI timer. A navigation test verifies the public and preview configuration behavior; the full default suite has 40 tests. Existing native/migration core evidence remains distinct from current release CLI checks and manual UI review.

## v0.1.1 standalone updates, modal and sandbox regression

The complete default build passed formatting, strict Clippy and 45 tests, optimized compilation, embedded icon/version/notices checks and standalone EXE delivery. The initial v0.1.1 regression executable SHA-256 was `5a12d0e855fd1c32e7c353a420fbe68cf5fce2ad8d2a5946f821c113867a1fa9`; the old fixed-path alias is byte-identical. CI now collects the standalone EXE rather than an obsolete ZIP glob.

The five available EDD profiles were freshly read from installed Uptime 0.1.87. MMR EDD was removed and creation explicitly refuses it because of the reported in-game bug; earlier MMR reload observations above are historical and do not imply current support. Current Campus/Metro, Garage/Residential and Data Center/Aggregation sandboxes were created and reloaded by the native runner, verifying empty equipment, starting cash, EDD and upgrade limits. The four save/mod-management modules remain byte-normalized identical to the native-verified baseline; sandbox modules intentionally changed to exclude MMR.

The current EXE passed the isolated CLI addition/removal regression with preserved source and metadata bytes, persistent modded history and rejected unsupported input. Actual GUI review/save operations added three packs and removed unused Networking from a separate demo variant. All four preceding demo save/metadata pairs stayed byte-identical. The enlarged 1120 × 600 review/save dialogs showed their complete checklists and real activity, closed on success and left the UI responsive. Sandbox selection displayed five EDDs and automatically selected Metro Ethernet with 100/200 Gb/s upgrades for Campus. Workshop images appeared asynchronously. Closing the isolated app through its caption control succeeded. Other window/scrollbar interactions were not re-tested in this session.

A live read-only GitHub latest-release check returned no newer release. A separate owned Rust probe compiled the actual updater installation implementation and successfully replaced its own running executable with different verified Windows x64 bytes, retained the exact previous executable, started a distinct new process and waited for the old PID/creation-time identity to exit. Unit tests cover stable/version/URL/digest selection, truncated/oversized/corrupt streams and conservative rollback. A full future public-release download plus GUI restart remains pending a newer standalone release; no public test release was fabricated. Spawn success is checked, not subsequent UI health. The verified prior EXE remains in the local update cache for manual recovery.

Four unedited application-only screenshots were captured in an isolated profile using synthetic native worlds. No real player save was loaded or changed; no game installation, installed package, activation file or Steam state was modified. Screenshots are listed in SCREENSHOTS.md. Linux is a roadmap item, not a supported build.
## Latest UI follow-up

The mod footer now reserves extra status space only for errors. New sandbox uses a dedicated scrollable Maps sidebar with an island header; input fields register as GPUI tab stops and handle Tab/Shift+Tab through the native GPUI focus traversal. README and public descriptions now focus on player tasks; build/CLI details moved to DEVELOPMENT.md. build.ps1 removes only known obsolete app artifacts and old preserved build copies in the resolved target/release directory, keeping locked/running files and Cargo caches.

The full build passed formatting, strict Clippy and 45 tests. The updated Maps sidebar and keyboard traversal still require manual interaction review: the isolated UI launch was stopped through physical Escape, and no further UI input was issued. Existing screenshots are provisional captures of the preceding v0.1.1 layout and include a cursor/highlight. Cursor-free replacement media is a tracked TODO. Earlier native core, synthetic save and updater evidence remains separately identified; it does not claim verification of the new focus/layout behavior.

The final UI/refinement build SHA-256 is `d6c3dc6607e31bacba77a33f7638e6fcf4a098983ad3fdb59bd529bdbef7df3d`. Full build-06 passed all checks and removed the last obsolete version-named copy. The initial native/CLI regression binary remains identified separately; save, plan, packs, native and sandbox source modules are unchanged by this UI follow-up.

## v0.1.1 Windows/Linux updater follow-up (3 December 2026)

Full release builds pass formatting, strict project Clippy, 49 Windows tests and 40 Linux tests. Linux x86-64 was built in Ubuntu 24.04 WSL and its ELF, linked libraries, embedded assets/notices and synthetic-save CLI inspection were checked. No Linux GUI or native Linux Uptime/SDK integration test was performed. The Linux toolchain reports an external future-incompatibility notice for proc-macro-error2 2.0.1; this is not a current project compilation warning. Linux process identity parsing also treats zombie/dead parents as exited, with a regression test for states and process names containing parentheses/spaces. macOS definitions/backends are prepared only; there is no Mac build or compatibility claim.

The current synthetic addition/removal regression preserves original save and metadata bytes, refuses malformed saves, and retains the modded marker after removing all mods. A freshly created private Campus/Metro sandbox was natively reloaded with verified emptiness, money, EDD and upgrades. save.rs, plan.rs and packs.rs remain byte-normalized identical to the native-verified baseline; native.rs intentionally changed platform runner lookup and private XDG environment. These checks do not claim a new full multiplayer or all-map matrix run.

The actual GUI local updater exercise succeeded before the latest confirmation/menu change: the owned temporary executable changed bytes, retained an exact previous copy, restarted under a distinct PID, and reached configured GUI startup. The source app and all isolated demo save/index files stayed unchanged. Release selection, repository/digest/size limits, corruption, rollback, owned-profile restrictions and tampered local fixtures have unit coverage. This is an offline local-payload exercise, not a future published-release download test.

The newest UI moves the update action into the main menu with a subtle selected-state blue fill. Both it and the logo-area Update available badge open a confirmation showing current/target versions and bounded GitHub release notes. The local fixture has its own explanatory notes and preserves the full product lockup/version. Download begins only after Update and restart. This confirmation flow still needs visual/interaction review: Computer Use was stopped through physical Escape, and no UI automation or capture was continued afterward.

The Maps sidebar was observed populated. Manual Tab traversal exposed a GPUI focus registration issue; the FocusHandle now explicitly registers its tab stop. This correction compiles and passes the suite, but needs a practical Tab/Shift+Tab recheck. One actual cursor-free 1440 x 860 sandbox capture was verified and is now the sole README image. Three older cursor-bearing gallery images remain provisional and must be replaced before final v0.1.1 media delivery. Earlier evidence above retains its original binary and scope; current hashes and pending items are in validation.json. No player saves, installed mods, enabled.json, Steam or game installation were changed.

Final follow-up binaries: Windows SHA-256 `12e1c170057a7f7bbcbf925334d5ae225300b44ec3e4bcae49ad1e488f0beda0`; Linux SHA-256 `a13185e90e589cf65bad096dcb1473ca5a4dec499980957567425dd1cd436e47`. The final Windows EXE also passed the synthetic CLI regression. The fresh native sandbox check used the separately identified `167773f66c98ee8583a52836104192cca0b15a31674f80833378fa3156b540fd` binary before the final header-guard/Linux-parent changes.


## Separate test launcher and right-aligned status badges

The normal About page no longer offers local updater testing. Full platform builds compile a separate std-only development launcher in target/update-test; it starts the normal current app through its existing isolated-test command. The launcher is excluded from release uploads. The logo header now keeps the product lockup/version on the left and status badges in a right-aligned column, using compact branding at narrow widths. No fresh GUI launch or capture was performed for this follow-up; launcher interaction and the updated alignment remain pending manual review after the prior Escape stop.

The previous Windows GitHub job exposed a new Rust1.100 Clippy recommendation in the app-client capture loop. Pixel iteration now uses fixed-size as_chunks_mut rather than chunks_exact_mut, preserving the four-byte BGRA conversion. The previous Linux GitHub jobs passed. The new Windows job must confirm the newer-toolchain check.

Complete follow-up builds passed49 Windows /40 Linux tests and strict project Clippy. Both development launchers compiled warning-free. Latest Windows SHA-256 `e1c3f515988074ee6d5271ac5eab0d6f9fd339e88beeaf36a53576f7e6ed6869`; Linux SHA-256 `b3bcfd39814899f8a8f78fc6ea336126382818ce6caa5e38988aaad36bb881a8`. GUI/launcher interaction was not exercised; prior updater/native/save evidence above retains its original scope.

## Final isolated v0.1.1 interaction and media review

The current Windows release binary (SHA-256 e1c3f515988074ee6d5271ac5eab0d6f9fd339e88beeaf36a53576f7e6ed6869) completed actual GUI review and creation of a four-pack demo variant. All ten pre-existing synthetic save/metadata files stayed byte-identical. The larger activity dialogs displayed complete plans and real validation activity, then closed on success. Maps selected native Metro EDD and its 100/200 Gb/s upgrades for Campus. Tab advanced title -> cash -> seed; Shift+Tab returned to cash. Four actual cursor-free app-client captures replaced the provisional media and were visually inspected.

The separate development launcher opened a new owned empty test profile. Full branding/version and the right-aligned LOCAL TEST / Update available badges were visible. Main menu and badge both opened current/target versions and local change notes. Not now closed the confirmation with unchanged executable bytes and no installed marker. Update and restart replaced the temporary executable with different verified bytes, preserved an exact recovery copy, and restarted from installer PID55348 into GUI-ready PID56448. The new GUI no longer offered the completed update. The normal executable hash stayed unchanged. Payload SHA-256 b838af87883bde19a6c836391180a9739dcbbd3f178db01b00d36aeac707882a. This is an offline local test, not a future published-release download. Both isolated windows were closed through their own caption controls afterward.

The existing GPG key and verified committer email were already registered with GitHub. Repository signing is now explicit and required in AGENTS.md. New commit d8ce3ed was signed locally and GitHub reports verified=true/reason=valid. Published history was not rewritten. Linux GUI/native game integration and an actual future GitHub update remain outside this test scope.


## Header/sidebar follow-up

See UX_LAYOUT.md for this separate change. Full Windows/Linux builds passed49/40 tests. Current live window/scrollbar geometry remains unverified after the user requested desktop automation stop. The actual application remains the visual reference; no external tool-hub design is part of this change. The earlier complete UI/update proofs above retain their earlier binary/scope and do not stand in for this latest header/sidebar change.


## Fixed columns and work-area maximization follow-up

Full Windows/Linux builds passed strict Clippy and 52/41 tests. Sidebar widths are now fixed; one library panel is open and the other is a compact rail. Old persisted width keys are safely ignored. Vertical scrollbars reserve a separate gap/track only when needed. Settings is the last navigation entry, and EDD display order follows capacity. Windows maximum bounds use the current monitor work area, preserving GPUI minimum tracking behavior. Automated geometry tests cover all taskbar edges, negative coordinates and invalid/overflowing rectangles. No desktop automation was performed. Live OS window behavior and final visual spacing remain manual checks; existing screenshots show the earlier captured UI. No player saves or installed mods were changed, and no release was published.


## Single folder-style library navigation

The library now replaces Savegames with Snapshots inside one fixed 300 px sidebar. The compact rail was removed. Back to savegames changes only library navigation, preserving the selected group/snapshot, loaded mods and planned changes; reopening the same group does not reset them. Both lists retain their persistent scroll handles. A one-shot 160 ms route animation adds a small clipped slide/fade, with a rotating back chevron. Header alignment follows the single sidebar. Full Windows/Linux builds passed strict Clippy and 52/41 tests. No desktop automation or new screenshots were taken; appearance, transition timing and pointer interaction require manual review of this new binary. Earlier captures and UI proofs retain their original scope. No save files or installed game content were changed, and no release was published.


## Snapshot summary and mod text layout

The selected savegame summary reuses exactly the Savegames-card detail component and grouped data, including its full title, scenario/map, balance and snapshot-count badge. Back to savegames is a separate fixed-height row between the summary and list islands. Mod titles and full eligibility explanations wrap within the card width; cards remain content-height and action buttons do not shrink. Package validation and error messages were not altered. Full Windows/Linux builds passed strict Clippy and 52/41 tests. These are presentation changes; no new tests mirror the layout. No desktop automation was performed, so final visual wrapping and placement remain manual checks. No player saves or installed mods changed; no release was published.


## Fade, hover and wheel-motion follow-up

Library routes use pure 160 ms opacity fades with no position changes. Tool navigation and Settings categories share that fade primitive. Common controls use a bounded 120 ms hover-color transition; focused inputs and selected/disabled states remain immediate. Discrete wheel input uses a bounded 140 ms easing curve, with accumulated targets and immediate direction reversal from the current offset. Precise pixel input bypasses easing; thumb dragging and direct scroll resets cancel it. A final frame applies the settled offset. Two numerical motion tests cover endpoints, no overshoot, direction reversal, repeated steps, clipping and invalid deltas. Full Windows/Linux builds passed strict Clippy and 54/43 tests. No desktop automation was performed; live nested wheel dispatch, hover/focus appearance, touchpad handoff and perceived timing still need manual review. No saves, installed mods, update/restart behavior or release state were changed.


## Scroll-crash regression

A Windows WER entry confirmed the reported v0.1.1 abort (exception 0xc0000409). Source inspection found that the new raw wheel callback requested an animation frame via GPUI current_view outside rendering. Input dispatch now requests a regular refresh, while paint alone schedules subsequent animation frames and captures the applicable line height. A real GPUI event regression runs on the in-memory Linux TestPlatform with a synthetic tall list: it dispatches line-wheel input outside rendering, proves that production handling occurred, then verifies precise-input cancellation. This closes the dispatch-context gap left by the two numerical motion tests. Full Windows/Linux builds passed strict Clippy and 54/44 tests. No desktop automation, real saves, installed mods, raw process-dump analysis or release publication were involved; native Windows scroll interaction remains a manual follow-up.


## Full-control hover, page crossfades and maximized frame

Hover now changes the actual interactive Div style rather than drawing a child overlay. New in-memory GPUI tests cover entry from every side on a bordered input/select with opaque content, a secondary review button and a primary toggle; they verify root hover state, applied border color and leave behavior. A crossfade test gives old/new buttons the same ID and verifies only the incoming layer handles clicks at transition start. Outgoing content remains visible beneath incoming content for 220 ms, avoiding the previous fade-to-empty effect. Mod status badges and explanations share a 24 px line box. Windows maximized bounds now compensate GPUI's DPI-specific nonclient frame so the visible client area equals the work area; geometry tests cover multiple frame sizes and negative monitor coordinates. Full Windows/Linux builds passed strict Clippy and 55/46 tests. Live Windows maximized appearance, actual pixel rendering and perceived timing were not checked through desktop automation. No saves, installed mods or release state changed.


## Shared library and independent Component Lab

The implementation now lives in a real noryx-ui Cargo library, consumed by Uptime Tools and the independent noryx-component-lab application package. The demo has no dependency on Uptime Tools or its discovery/save/SDK/updater modules. Actual theme, controls, text input, entry/mod cards, switches, selects, scrolling/motion, header gestures and native window functions are shared. Its Lime accent is a parameter of the same Theme implementation.

The snapshot regression now renders the real entry card inside the complete 300 px column, shared crossfade and scrollbar. It asserts a readable title width, a full-width metadata area and no vertical overlap/character column. Back clears both selected IDs, loaded save/catalog, pending modifications and review plan, with a synthetic no-discovery Manager regression. Search-location rows use an explicit uniform 8 px gap and zero row margins. Workshop previews uses a shared slider-style switch; an in-memory test toggles it by clicking the thumb and track. Exo 2 is bundled with OFL/provenance and selectable against System UI under Settings > General > Typeface.

Full workspace builds passed strict Clippy and 55 Windows / 49 Linux tests, then built both standalone applications. Both Windows executables passed non-GUI asset checks; product/version resources and embedded Exo license text were verified. These checks do not prove native visual appearance or font rendering. No desktop automation, user saves, installed mods, signing, commits, pushes, PR edits or release publication were performed for this batch. The combined local builds await the user's hands-on test.

## Typography, transparent selects and full application list width

Both consumers now use shared readable typography tokens: 14 px controls/body, 13 px metadata, 12 px compact text, 15 px mod titles, 17 px section titles and 22 px page headings. Dropdowns use transparent resting rows and a chevron for selection. Neutral fill is reserved for hover or explicit keyboard navigation. Component Lab now uses the actual select-option renderer rather than a generic selection card. An in-memory test dispatches hover against actual options in Blue/Lime and Light/Dark, including selected rows.

A new full-application regression reproduced the reported zero-width scenario metadata before the fix. The component-only test had missed the nested application layout. Explicit flex-column layout on the shared entry card and summary fixes percentage-width resolution: measured metadata is 260 px without the scrollbar and 244 px with it, rather than 0 px. Savegames now use the shared entry_card renderer directly, matching Snapshots. The regression renders the actual Manager with synthetic entries for Savegames/Snapshots, with and without overflow, over three frames to include the gutter update. No desktop automation or real saves are used.

Final full Windows/Linux workspace builds completed successfully with strict Clippy and 55 Windows / 51 Linux tests; both applications were rebuilt. Evidence is recorded in the local review receipt. This batch remains local for the user's hands-on test; no signing, commit, push or release publication.

## Actual text leaves, selected checkmarks, squared switches and shared native edge

The previous test asserted wrapper dimensions only and missed a zero-width SharedString leaf. The strengthened full-Manager test now records the actual text leaf bounds and wrapped content through an opt-in bounded TextAudit. It failed before the label fix (0 px x 1304 px scenario text) and passes after labels themselves use explicit flex columns. The normal EXE hash was confirmed to match the previous delivered build, so this was a remaining layout defect rather than an old binary.

Type sizes are now 15 px controls/entry titles, 14 px metadata, 12 px compact text, 16 px mod titles, 18 px sections and 22 px page headings. Selected dropdown options have an accent fill plus checkmark; other rows remain transparent until hover/keyboard focus. Switch tracks/thumbs use 6/4 px rounded rectangles. Both Windows consumers apply the shared neutral DWM border color instead of a default system-accent border; there is no extra thick client border.

The explicit synthetic Windows layout-check command bypasses Manager::new, discovery, preferences-file reads, updater scheduling and save/SDK access. It never uses global input, desktop scans or screen capture: it shows only its own window without activation, captures only its own client through the PID-checked capture helper and exits. The user authorized this isolated app test on 2026-12-03. A first hidden-window attempt produced no rendered text/black captures and is not validation evidence; the helper now shows its own window without activation and rejects an empty or collapsed-text report. Final native results are recorded in the local review receipt. All changes remain uncommitted/local pending user testing.

The first visible Windows capture still showed stale single-character wrapping despite valid final text bounds. That intermediate report must not be treated as a successful visual check: its wrapped-content field contained dozens of lines. LabelText now performs independent measurement probes and shapes its paint lines using final bounds; both the regression and native audit additionally cap the real scenario soft-wrap count. The intermediate images/reports remain as failure evidence under native-after; final evidence uses a different output directory.

Final Windows native result: native-final completed successfully and its three cursor-free own-client captures were inspected. Savegames/Snapshots paint readable normal wraps; the long scenario is two lines at 244 px width with Exo 2, 14 px. Settings shows the tinted checkmarked selection and rounded-square switch. Full Windows/Linux builds both completed with exit 0 and 55/51 tests. No commit, signing, push or release publication.

## Compact 320 px navigation and snapshot day corner

Sidebar descriptions now retain the shared 14 px metadata size instead of a 12 px override. Both consumers use the same fixed 320 px sidebar / 328 px header offset token. Savegame cards give names full width and combine map, balance and snapshot count in one facts row. Repeated scenario descriptions are omitted from compact lists but remain in the selected summary and right snapshot header.

Snapshot cards omit their map, place a small Day badge at top right, and place the mod-status badge at bottom left with balance at bottom right. The shared EntryKind/corner_badge implementation is consumed by Uptime Tools and demonstrated in Component Lab. Padding is 10 px with 22 px text line boxes; the text-rendering fix remains intact.

The full-Manager regression now uses 1/16 entries to retain genuine overflow coverage despite shorter cards. It verifies readable title/glyph wrapping, in-bounds cash/status, bounded compact card height and the day/status positions. Unknown status combined with a billion-dollar balance is included. Native isolated Windows captures under native-day-corner were inspected: Day is at top right, status/cash at bottom, map absent from snapshot cards and preserved in the selected summary. An earlier capture under native-compact additionally verified 14 px Exo 2 sidebar descriptions and showed eight savegame cards without scrolling. No real saves, installed mods, user settings or release state were changed.

Both workspace test suites passed strict checks (55 Windows / 51 Linux). Current build logs are build-compact-day-windows.log and build-compact-day-linux.log in the local review evidence. The batch remains local and uncommitted pending the user's combined hands-on test.

## Local 0.1.1 RC1 review candidate

Uptime Tools is fixed to bundled Exo 2: the font selector and preference are removed, old System UI keys are ignored while other preferences survive. A regression covers that compatibility path. The shared switch has a 1 px input-style border with unchanged 44x26 px geometry and an in-bounds 20 px thumb; on/off, hover and disabled states use the real renderer.

Component Lab has 21 separate flat component routes with descriptions and supported states. Real hover previews, shared input frames/content, neutral top navigation and caption state factories prevent copied styling. Both top navigation bars use navigation_item, with neutral surfaces/text and only an accent active icon. Its page-render regression covers all routes, and an event regression verifies actual input selection/replacement after the frame refactor. Sidebar rows stay 36 px high. Longer pages scroll above a separate footer; native top/bottom captures verified complete input access. Initial gutter changes request a follow-up frame during paint, since refresh is ignored in that phase; raw input callbacks retain the safe refresh path.

Complete verified builds passed strict Clippy and 57 Windows / 58 Linux tests. Explicitly authorized own-window-only Windows audits completed for Uptime Tools and all 21 Lab routes plus settings. The current evidence is rc1-native-verified; earlier rc1-native preparation captures exposed the input clipping issue and are superseded. Main settings contains no Typeface selector and every recorded label uses Exo 2. No native Linux desktop or macOS certification is claimed.

Pinned Windows and Linux review artifacts with checked hashes and a manifest are under target/rc/0.1.1-rc.1 in the shared build target. Mutable developer executables remain under target/release. Application version stays 0.1.1; RC1 is a local review label. No user worlds, installed mods, user settings or game installation were changed by tests. No signing, commit, push, merge or publication was performed. See RC_REVIEW.md for the hands-on checklist.

## Snapshot-dialog presentation and Linux VM candidate

Snapshot reads start a 650 ms presentation timer alongside the real work. Completion awaits both tasks without blocking UI event dispatch; slow reads incur no further delay and errors follow the same minimum lifetime. A captured activity ID and operation check reject superseded results. Progress remains driven solely by real events.

Three new in-memory regressions exercise fast success/error before and at the deadline, a slow read with no extra delay, the actual Manager error completion, and rejection of a superseded activity. Complete Windows/Linux builds passed strict Clippy and 57 Windows / 61 Linux workspace tests. No desktop control or user worlds were used for this fix. The only recorded Linux warning is the existing upstream proc-macro-error2 future-compatibility notice.

The Tools-only 0.1.1 RC2 files are pinned under target/rc/0.1.1-rc.2; RC1 remains intact. The Linux binary and checksum are prepared in test/linux for the user-authorized GitHub VM download. Its ELF requires glibc 2.39; ldd resolved all linked libraries on Ubuntu 24.04, and --verify-assets passes. This is not a native Linux GUI/game certification. Publication remains withheld pending review; v0.1.0 remains the stable release.

## Public delivery boundary and Discord preparation

Both platform build scripts now reject any extra file, directory or symbolic/reparse entry in the public platform delivery folder. The only permitted payloads are noryx-uptime-tools.exe and noryx-uptime-tools-linux-x64 respectively. CI already uploads only those exact executable names and now fails explicitly if the selected payload is missing. Component Lab and shared-library sources remain development workspace members and are never separate Uptime Tools release downloads.

The full Windows and Linux builds were rerun with strict Clippy and all 57/61 workspace tests. The client application code and its previously reviewed UI are unchanged by this delivery-only batch. Current Discord thread and changelog files each fit below 2,000 UTF-16 code units (1,881 and 1,666). New screenshot capture was declined, so existing approved cursor-free images are retained with their pre-RC2 layout scope and refresh pending. No new app window or desktop control was started for this task.

## Portable Linux desktop bundle and client corners

The user's VM reproduced missing libxkbcommon-x11.so.0 in the raw ELF and confirmed startup after the previously documented apt packages. Public Linux delivery now uses a single AppImage containing explicitly bundled X11/Wayland/keyboard libraries and their non-base dependencies. glibc and GPU drivers remain host-provided. Official linuxdeploy/appimagetool/runtime downloads are version/hash-pinned; copyright/license files and package/source versions are included. AppRun uses origin-relative ELF paths without global LD_LIBRARY_PATH, preserving the external native SDK environment.

The final AppImage --verify-assets passed in a private user/mount/PID namespace and chroot with only basic C-runtime libraries. The raw ELF fails there at libxcb; the AppImage succeeds. A second host test has the system xkbcommon-X11 installed, but LD_DEBUG confirms the AppImage loads its own usr/lib/libxkbcommon-x11.so.0. No graphical app, screenshot or desktop-control workflow was used. Evidence: appimage-cleanroom-final.log and appimage-resolution-debug.txt in the local review folder.

The updater resolves the validated outer APPIMAGE only when the current program is the expected mounted usr/bin/noryx-uptime-tools. It ignores inherited container variables for other child tools, stages a verified sibling file and atomically renames it over the outer file. Tests cover outer resolution, malformed containers, expired inherited environment, replacement success and external-change refusal. Shared Linux client framing sets a transparent window surface and clips normal window corners to 8 px; maximized/fullscreen roots stay square. Native Linux compositor appearance remains pending user VM review; no screenshot consent was inferred.

Complete final build.ps1/build.sh passed strict Clippy and 58 Windows / 64 Linux tests. The Linux-only unused self-replace dependency was moved to non-Linux targets; no project compiler warnings remain. The existing external proc-macro-error2 future-compatibility notice remains. Local RC3 preserves the Windows EXE and Linux AppImage with hashes; older RCs remain intact. No release publication or main merge of this candidate occurs before review.

## AppImage graphics regression and portable folder selection

The user reported NoSupportedDeviceFound at GPUI Wayland GPU-context creation and confirmed the previous raw ELF still opens its window in the same VM. This narrows the regression to packaging/runtime differences; the precise conflicting VM library is not proven. The launcher now prefers the host library stack and uses bundled libraries only as fallback. It records the previous LD_LIBRARY_PATH, supplies the bootstrap path before exec, then restores the caller environment as the first call in main before application threads. A CLI report verifies restoration; SDK children inherit the restored caller environment.

The headless Rust renderer helper uses the same Blade 0.7.1 ContextDesc (presentation=true, validation=false, default device) as GPUI, importing the actual bootstrap-restoration module. It initializes successfully on llvmpipe with the new loader policy and restored environment. LD_DEBUG confirms installed xkbcommon-X11 is selected when present; the final AppImage --verify-assets also succeeds in the C-runtime-only namespace/chroot using its bundled fallbacks. Unset and pre-existing custom LD_LIBRARY_PATH cases both report correct restoration. These are renderer-context and loader checks, not a native VM window/presentation certification; the user's VM acceptance remains required.

Linux folder buttons no longer depend on a portal FileChooser request that could fail silently. The integrated browser uses bounded off-UI-thread enumeration, shared input/buttons/scrollbar styling, canonical paths, stale-completion guards, Parent/Open/Use/Cancel controls, Escape handling and visible validation errors. The same confirmation logic preserves native-platform SDK validation. Windows keeps the native chooser and now reports errors rather than dropping them. Tests exercise real fixture directories and actual in-memory Manager dialog rendering/listing/Escape cancellation; no user folder, native window or desktop-control workflow is used.

Full Windows/Linux builds passed strict Clippy and 59 Windows / 66 Linux workspace tests. The standalone Rust graphics helper also passes strict Clippy and a complete release build. Existing proc-macro-error2 future-compatibility notice remains external. Graphics/loader evidence is in check-launch-policy.log, host-first-gpu-context.log, host-first-resolution.log and host-first-cleanroom.log. Native user screenshot capture remains declined and was not restarted.

## Final v0.1.1 release preparation

Full Windows and Linux builds pass formatting, strict Clippy and all 59/66 workspace tests. Both platform public delivery folders contain exactly one Tools executable; UI library and Component Lab remain development-only. Build scripts also refresh fixed primary-checkout dev paths and version/hash manifests. Temporary tracked test downloads are removed without rewriting historical commits.

Four fresh unedited native Windows app-client captures show the final v0.1.1 interface using isolated demonstration data, without foreground activation, input takeover or desktop locking. The progress image captures the real synthetic snapshot-read operation. Screenshots do not certify new native migrations. Existing native end-to-end/SDK evidence and its original artifact hashes above remain historical. The user confirmed AppImage startup in the Ubuntu VM; native Linux game/SDK integration remains unverified. The current AppImage also passes CLI startup in the minimal C-runtime-only namespace/chroot using bundled library fallback.

The full monorepo and local-directory rename are explicitly deferred until after v0.1.1. Discord posts fit below 2,000 UTF-16 units and are prepared only; publication is reserved for the user.

## Local-only release policy

After the final local 59/66-test Windows/Linux builds and four native screenshots passed, the user explicitly requested removal of CI. The automatic remote full builds were cancelled, their workflow was removed and repository Actions was disabled. Local quality gates remain mandatory; the exact locally checked EXE/AppImage and uploaded SHA-256 digests are unchanged by this workflow/documentation-only follow-up. Previous remote build records above remain historical evidence, not a requirement for new deliveries.

## v0.1.2 monorepo, search and Uptime 0.1.88

The root is a virtual Rust workspace with separate Tools, shared UI and Component Lab packages, all inheriting version 0.1.2. Reusable UI/assets are owned only by crates/noryx-ui; application-specific controllers/views are in apps/noryx-uptime-tools/src/presentation. The duplicate root asset tree, embedded component demo and import-only input/motion wrappers are removed. Tests, private review fixtures, Cargo targets and development outputs now reside directly inside the canonical Rust application folder; no build-target junction to another checkout remains. Uptime Mods is a separate project and its folder policy is unchanged.

Complete local Windows/Linux builds pass formatting, strict Clippy and 61/69 workspace tests. The Linux tests dispatch real input to the shared TextInput, verify live filtering/empty results/clearing and render the actual sidebar without opening a desktop window. Public binaries report preview_tools=false; the separate local development binaries report true and expose Diagnostics. No shared-library or Lab payload is added to public deliveries. The Linux AppImage passes the minimal-system startup test; the moved renderer-helper include is checked with strict Clippy and a full release build. Native Linux game integration remains unverified.

The installed game/SDK reports 0.1.88, protocol 84 and SDK/API minor 12. Its new CSIMD named-MessagePack envelope is accepted alongside CSIMC, while unsupported envelopes remain rejected. New pack registrations use named fields matching the native writer; unselected original records and unknown registry fields are retained. The final public Windows executable is the exact hash used by the native compatibility harness.

Twenty fresh map/EDD combinations were created and reloaded a second time through private native runner children. Map, initial cash, empty equipment/customers, selected EDD, start line, saved thread-index backups and existing sentinel entries were checked. Native commands allow 100G/200G upgrades on the 200G Metro handoff, reject 400G specifically because it exceeds the handoff, and retain the 200G upgrade after save/reload.

Both CSIMC and CSIMD fixtures undergo tool addition/removal with a newly validated private hardware pack. Its SKU is absent from the baseline native catalog, present after migration and absent after removal; native reload and saving succeed. Every non-mod field and the original source bytes are compared. Native roundtrips always receive an additional owned input copy, because the updated engine can upgrade legacy envelopes while loading. The operator runner path with explicit --world/--mods-dir/--enable-mods is used: a control test showed that the plain client Load path also rejected the engine's own unmodified modded save when client-side pack selection was absent. That harness setup failure was not evidence that compact pack serialization itself was broken.

All runtime fixtures belong to this project and are ignored by Git. No player saves, installed mods, activation files, Steam state or game installation are changed. No native GUI session/capture, signing, push or release publication was performed. RAM telemetry remains gated to its separately verified exact 0.1.87 runner hash; support for normal 0.1.88 saves does not certify the new process-memory layout. Review the local client before signing or pushing this batch.

## Hybrid build preparation — 4 December 2026

The Tools-only release entry points passed full local builds: Windows 50 Tools tests, Linux 52 Tools tests, strict Clippy and optimized binaries, Windows icon/version/notices and Linux AppImage verification. Component Lab was neither tested nor compiled by these public-only invocations. macOS icon output was exercised through the real compiled shared build generator with a macOS target environment: all nine PNG dimensions through 1024 px and the unchanged seven-frame Windows ICO passed. This does not certify Apple's iconutil or native macOS build/runtime.

Actionlint 1.7.12 (official Windows x64 archive SHA-256 6e7241b51e6817ea6a047693d8e6fed13b31819c9a0dd6c5a726e1592d22f6e9) accepted the workflow, allowing the user's registered custom mk-runner label. PowerShell parser, bash syntax and Git whitespace checks passed. Private evidence is under review/hybrid-builds-2026-12-04. Native hosted Windows/macOS and actual self-hosted Linux workflow execution remain pending the first build-test run; local Linux used the existing toolchain, while jobs explicitly activate Rust 1.96.1.

## Approved manual v0.1.2 delivery — 4 December 2026

The user approved publishing directly from local artifacts, without waiting for or triggering CI. The final Windows EXE is byte-identical to the reviewed dev executable, reports Diagnostics/preview_tools disabled, and reads both isolated CSIMC/CSIMD fixtures without changing them. Its complete public-only build passed 50 Tools tests, strict Clippy and icon/version/notices checks. The local Linux public-only retry passed 52 Tools tests and AppImage verification with preview_tools=false. The shared save/migration/sandbox code and installed runner identity retain the earlier Uptime 0.1.88 native validation scope recorded above; no new native Linux game or macOS runtime claim is made.

Approved Windows SHA-256: e59cd1f9d891ac49eda23e4dd8c86dcecfed3d866fb65824b2ebf61fe89cd360. Approved Linux AppImage SHA-256: a98a54eb4f2c1a70dc6db607b80094202f53d37ff17caf3009ccd705bc219782. These exact files are the manual upload candidates. No standalone UI library, Lab app, SDK files or saves are included. Publication/upload receipts are under the ignored review/manual-release-0.1.2-2026-12-04 folder.

## macOS Intel package, 4 December 2026

Run [47321579053](https://github.com/mKpwnz/noryx-uptime-tools/actions/runs/47321579053) passed on the self-hosted X64 Mac runner at source commit 810b0bf. The parameterized Mac build produced separate ARM64 and Intel x64 app archives for v0.1.3 with macOS 14.0 minimum. Both invocations passed strict target Clippy, 49 native host tests, optimized compilation, single-architecture lipo checks, plist validation and codesign verification. The Intel executable and its signed app-bundle copy additionally passed native --verify-assets with embedded notices and Diagnostics disabled. ARM64 execution was deliberately skipped on the Intel host. Downloaded GitHub artifact digests, sole package entries, Mach-O CPU types, app version/minimum OS and signature resources were checked independently. No GUI/game/SDK integration or Apple notarization was tested. Windows/Linux were skipped; no release was published.

## v0.1.3 reviewed editor candidate — 5 December 2026

The complete public-only Windows build passes formatting, strict Clippy, 86 Tools tests, optimized compilation and embedded version/icon/notices verification. Diagnostics is disabled. The corresponding Linux Tools run passes strict Clippy and 105 tests, including actual in-memory input/layout regressions for selection, scrolling, record actions, numeric editors and conditional snapshot-hash visibility. The hash test also verifies exact clipboard content, preserved selection across tool routes and disappearance after deselection; no system clipboard is accessed by that in-memory test.

The expanded editor retains one combined field/mod review plan and a unique-copy writer with source/metadata rechecks, verified backup and receipt. The earlier isolated native service/record roundtrip evidence is documented in SAVEGAME_CAPABILITIES.md. A read-only structural check of an explicitly authorized copied snapshot confirmed nested SFP module ownership; neither the original nor its metadata was changed. That private player-data evidence is not published.

The final consented Windows release capture run completes 42 synthetic states with empty stderr and no input takeover, foreground activation or desktop locking. Seven current unedited app-client PNGs replace the old documentation gallery. It covers the grouped editor, part ownership/numbering, switches, numeric inputs, Light/Dark Settings, failed selection, dependency warnings and actual synthetic snapshot-read progress. Review/Save layout-only states do not certify another native save operation. Public images contain synthetic data only. The screenshot build and final rebuild share the same production UI code; the intervening change corrects only the Linux test harness's render context.

Both macOS Apple Silicon ARM64 and Intel x64 packages are explicitly EXPERIMENTAL. Separate target build jobs retain macOS 14 minimum, architecture and ad-hoc signature checks and native-host-only asset execution. No new Mac GUI/game/SDK validation or notarization is claimed. Native Linux game integration is also still unverified. Only Tools executables belong in release assets; the shared UI and Lab remain source/development packages.

Canonical Release Notes, Discord thread and latest-only changelog are updated for v0.1.3. Both Discord posts fit below 2,000 UTF-16 units and prominently label BOTH Mac builds experimental. Nothing is sent to Discord, and release publication remains a separate user action. Private audit and artifact manifests are retained under the ignored review/release-0.1.3-2026-12-05 folder.

## v0.1.4 update and delivery candidate — 5 December 2026

The candidate fixes fragmented update downloads, preserves readable update failures and manual recovery actions, accepts versioned packages with legacy aliases, and moves complete license texts to a version-matched release file. The workspace version is 0.1.4. The full local Windows public build passed strict Clippy, formatting and 90 tests; release automation passed 13 tests, actionlint and Bash syntax checks.

Build-test run [47562015803](https://github.com/mKpwnz/noryx-uptime-tools/actions/runs/47562015803) passed Windows, Linux and both experimental Mac targets at signed/Verified source 3679b2c. Linux passed 109 tests; Mac tests run on the Intel host, not on the cross-built ARM app. Complete job durations were Windows 4:32, Linux 3:52, Intel Mac 3:16 and ARM Mac 4:33. Installed tools/libraries and target caches are retained. The unchanged follow-up passed Windows in 45 seconds, Linux in 36 seconds and Intel Mac in 58 seconds in run [47562855044](https://github.com/mKpwnz/noryx-uptime-tools/actions/runs/47562855044). GitHub left that run's ARM job unassigned; it was stopped and retried alone in successful run [47563425366](https://github.com/mKpwnz/noryx-uptime-tools/actions/runs/47563425366), taking 53 seconds. Queue time is separate from these job durations.

All four real platform packages and four notice files were downloaded and verified against GitHub SHA-256 digests and byte lengths. The actual release-asset validator accepted them, including the two byte-identical Windows/Linux legacy aliases and merged license file, without release API mutations. The runner Windows EXE is 30,324,736 bytes and reports 0.1.4. Headless regression tests cover one-byte, three-byte and 16-KiB fragmented downloads; prior isolated compatibility probes verified the smaller payload with the legacy reader. This does not claim an end-to-end GUI updater test.

Both Mac packages remain EXPERIMENTAL, with static architecture, ad-hoc signature and packaging checks only; native ARM execution, GUI/game integration and Apple notarization remain unverified. Native Linux game integration is also unverified. No new player-save or desktop-automation tests were performed. Existing 0.1.3 screenshots are reused and identified as such.

The release workflow still requires feature → main → release integration and successful builds at that exact release merge before creating an unpublished draft. This pre-release evidence does not substitute for the release-branch run. Nothing has been sent to Discord.
