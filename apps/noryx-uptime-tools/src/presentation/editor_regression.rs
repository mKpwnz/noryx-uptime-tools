//! In-memory GPUI input, synthetic data only. No desktop or filesystem access.
use super::{Manager, editor_ui, layout, theme};
use crate::save;
use gpui::{
    Entity, IntoElement, Modifiers, TestAppContext, VisualTestContext, WindowAppearance, point, px,
    size,
};
pub(super) fn fixture(cx: &mut TestAppContext) -> (Entity<Manager>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut manager = Manager::with_preferences(
            window,
            cx,
            WindowAppearance::Dark,
            theme::Preferences::default(),
        );
        // The GPUI test window has no native caption or Windows handle.
        manager.applied_caption = Some(manager.preferences.appearance.dark(window.appearance()));
        manager
    });
    view.update(cx, |this, _| {
        this.selected_run = Some("synthetic-run".into());
        this.selected_save = Some("synthetic.save".into());
        this.loaded = Some(save::decode(crate::editor::tests::fixture(b"CSIMD")).unwrap());
        this.additions.insert("synthetic.pending".into());
    });
    cx.simulate_resize(size(px(1600.), px(900.)));
    draw(&view, cx);
    (view, cx)
}
pub(super) fn draw(view: &Entity<Manager>, cx: &mut VisualTestContext) {
    cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
        view.clone().into_any_element()
    });
}
#[gpui::test]
fn selected_snapshot_becomes_grouped_settings_and_can_return_to_snapshot_selection(
    cx: &mut TestAppContext,
) {
    let (view, cx) = fixture(cx);
    let general = cx
        .debug_bounds("sidebar-row-General")
        .expect("General route");
    cx.simulate_click(general.center(), Modifiers::default());
    draw(&view, cx);
    assert!(view.read_with(cx, |this, _| this.editor.section
        == editor_ui::Section::General));
    let back = cx
        .debug_bounds("choose-another-snapshot")
        .expect("Back to snapshots");
    cx.simulate_click(back.center(), Modifiers::default());
    assert!(view.read_with(cx, |this, _| this.selected_run.is_some()
        && this.selected_save.is_none()
        && this.loaded.is_none()
        && this.additions.is_empty()
        && this.removals.is_empty()
        && this.library_page == layout::LibraryPage::Snapshots));
}
#[gpui::test]
fn license_download_notice_only_pushes_a_shared_notification(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |this, _| {
        this.updater.status = "You are up to date".into()
    });
    for _ in 0..2 {
        cx.update(|window, cx| {
            view.update(cx, |this, cx| this.license_download_notice(window, cx))
        });
        assert_eq!(
            view.read_with(cx, |this, _| this.updater.status.clone()),
            "You are up to date"
        );
        assert!(view.read_with(cx, |this, cx| {
            !this
                .notifications
                .as_ref()
                .unwrap()
                .read(cx)
                .notifications()
                .is_empty()
        }));
    }
    draw(&view, cx);
}

#[gpui::test]
fn shared_footer_is_identical_on_general_and_mods_with_compact_rows(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    let first = cx.debug_bounds("sidebar-row-General").unwrap();
    let second = cx.debug_bounds("sidebar-row-Overview").unwrap();
    assert!(second.top() - first.bottom() <= px(4.));
    assert!(cx.debug_bounds("sidebar-row-Mods").is_some());
    let footer = cx
        .debug_bounds("editor-shared-footer")
        .expect("General shared footer");
    let mods = cx.debug_bounds("sidebar-row-Mods").unwrap();
    cx.simulate_click(mods.center(), Modifiers::default());
    draw(&view, cx);
    assert_eq!(cx.debug_bounds("editor-shared-footer").unwrap(), footer);
    assert!(view.read_with(cx, |this, _| this.additions.contains("synthetic.pending")));
}

#[gpui::test]
fn dependency_protection_updates_before_review_and_undo_stays_available(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |this, cx| {
        let pack = |id: &str, deps: &[&str]| crate::packs::Pack {
            path: id.into(),
            aliases: vec![],
            blocked: None,
            manifest: crate::packs::Manifest {
                id: id.into(),
                script: None,
                version: "1.0.0".into(),
                content: vec!["hardware".into()],
                kind: vec!["content".into()],
                affects_gameplay: true,
                dependencies: deps
                    .iter()
                    .map(|id| (id.to_string(), "^1".into()))
                    .collect(),
            },
        };
        let active = |id: &str| crate::save::ActivePack {
            id: id.into(),
            version: "1.0.0".into(),
            affects_gameplay: true,
            hash: String::new(),
            workshop_id: 0,
            client_required: true,
            kinds: vec!["content".into()],
        };
        this.additions.clear();
        this.removals.clear();
        this.removal_blocks.clear();
        this.installed = vec![
            pack("servers", &[]),
            pack("ai", &[]),
            pack("scenario", &["servers", "ai"]),
        ];
        this.loaded.as_mut().unwrap().active =
            vec![active("servers"), active("ai"), active("scenario")];
        this.refresh_dependency_guards();
        assert!(
            this.removal_reason("servers")
                .unwrap()
                .contains("Required by")
        );
        this.toggle_remove("servers".into(), cx);
        assert!(!this.removals.contains("servers"));
        this.loaded.as_mut().unwrap().active.pop();
        this.refresh_dependency_guards();
        this.toggle_remove("servers".into(), cx);
        assert!(this.removals.contains("servers"));
        this.toggle("scenario".into(), cx);
        assert!(this.dependency_conflict().is_some() && !this.editor_ready());
        this.toggle_remove("servers".into(), cx);
        assert!(!this.removals.contains("servers") && this.dependency_conflict().is_none());
    });
}
#[gpui::test]
fn beta_fields_are_locked_staged_and_invalidate_review_on_edit(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |this, cx| {
        this.additions.clear();
        this.removals.clear();
        this.editor.source = None;
        this.loaded = Some(crate::save::decode(crate::save::analysis::tests::fixture()).unwrap());
        this.sync_editor(cx);
        this.editor.section = editor_ui::Section::Service(editor_ui::Service::Databases);
        assert!(!this.editor.beta.fields.is_empty() && !this.editor.beta.changed());
    });
    draw(&view, cx);
    let index = view.read_with(cx, |this, _| {
        this.editor
            .beta
            .fields
            .iter()
            .position(|field| field.definition.id == "service:db:auto_failover_enabled")
            .unwrap()
    });
    let readonly = cx
        .debug_bounds(Box::leak(format!("beta-switch-{index}").into_boxed_str()))
        .expect("Readonly Boolean stays a switch");
    let before = view.read_with(cx, |this, _| {
        this.editor.beta.fields[index].accepted.clone()
    });
    cx.simulate_click(readonly.center(), Modifiers::default());
    assert!(
        view.read_with(cx, |this, _| this.editor.beta.fields[index].accepted
            == before
            && !this.editor.beta.pending())
    );
    let edit = cx
        .debug_bounds(Box::leak(
            format!("beta-action-Edit-{index}").into_boxed_str(),
        ))
        .expect("Actual BETA Edit control");
    cx.simulate_click(edit.center(), Modifiers::default());
    draw(&view, cx);
    assert!(view.read_with(cx, |this, _| this.editor.beta.pending()
        && !this.editor_ready()));
    let toggle = cx
        .debug_bounds(Box::leak(format!("beta-switch-{index}").into_boxed_str()))
        .expect("Actual enabled BETA switch");
    cx.simulate_click(toggle.center(), Modifiers::default());
    draw(&view, cx);
    let save = cx
        .debug_bounds(Box::leak(
            format!("beta-action-Apply-{index}").into_boxed_str(),
        ))
        .expect("Actual BETA Save control");
    cx.simulate_click(save.center(), Modifiers::default());
    draw(&view, cx);
    assert!(view.read_with(cx, |this, _| this.editor.beta.changed()
        && this.editor_ready()
        && this.editor.beta.edits().len() == 1));
    let restore = cx
        .debug_bounds(Box::leak(
            format!("beta-action-Restore original value-{index}").into_boxed_str(),
        ))
        .expect("Actual restore control");
    cx.simulate_click(restore.center(), Modifiers::default());
    assert!(!view.read_with(cx, |this, _| this.editor.beta.changed()));
    draw(&view, cx);
}

#[gpui::test]
fn beta_enum_popup_dispatches_keyboard_and_stages_only_on_field_save(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |this, cx| {
        this.additions.clear();
        this.removals.clear();
        this.editor.source = None;
        this.loaded = Some(crate::save::decode(crate::save::analysis::tests::fixture()).unwrap());
        this.sync_editor(cx);
        this.editor.section = editor_ui::Section::Service(editor_ui::Service::LoadBalancers);
    });
    let index = view.read_with(cx, |this, _| {
        this.editor
            .beta
            .fields
            .iter()
            .position(|field| field.definition.id == "service:lb:algorithm")
            .unwrap()
    });
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.beta_action(index, super::beta_ui::Action::Edit, window, cx)
        })
    });
    draw(&view, cx);
    let trigger = cx
        .debug_bounds(Box::leak(format!("beta-select-{index}").into_boxed_str()))
        .expect("Real BETA enum select");
    cx.simulate_click(trigger.center(), Modifiers::default());
    draw(&view, cx);
    assert!(view.read_with(cx, |this, cx| {
        this.editor.beta.fields[index]
            .choice
            .as_ref()
            .unwrap()
            .read(cx)
            .is_open()
    }));
    let committed_marker = cx
        .debug_bounds("noryx-catalog-select-checked")
        .expect("Shared selected-value checkmark");
    cx.simulate_keystrokes("down");
    draw(&view, cx);
    assert_eq!(
        cx.debug_bounds("noryx-catalog-select-checked")
            .unwrap()
            .top(),
        committed_marker.top(),
        "Keyboard highlight must not change the committed checkmark"
    );
    cx.simulate_keystrokes("down enter");
    draw(&view, cx);
    assert!(view.read_with(cx, |this, cx| {
        !this.editor.beta.fields[index]
            .choice
            .as_ref()
            .unwrap()
            .read(cx)
            .is_open()
            && this.editor.beta.fields[index].draft == "IpHash"
            && !this.editor.beta.changed()
    }));
    let save = cx
        .debug_bounds(Box::leak(
            format!("beta-action-Apply-{index}").into_boxed_str(),
        ))
        .unwrap();
    cx.simulate_click(save.center(), Modifiers::default());
    assert!(
        view.read_with(cx, |this, _| this.editor.beta.edits().len() == 1
            && this.editor_ready())
    );
}

fn service_fixture(cx: &mut TestAppContext) -> (Entity<Manager>, &mut VisualTestContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |this, cx| {
        this.additions.clear();
        this.editor.source = None;
        this.loaded = Some(crate::save::decode(crate::save::analysis::tests::fixture()).unwrap());
        this.sync_editor(cx);
    });
    draw(&view, cx);
    (view, cx)
}

#[gpui::test]
fn service_pages_use_grouped_sidebar_keep_the_draft_and_scope_their_controls(
    cx: &mut TestAppContext,
) {
    for service in editor_ui::Service::ALL {
        // Independent windows keep debug-selector history from a previous page out of absence checks.
        let (view, cx) = service_fixture(cx);
        let footer = cx.debug_bounds("editor-shared-footer").unwrap();
        let db = view.read_with(cx, |this, _| {
            this.editor
                .beta
                .fields
                .iter()
                .position(|field| field.definition.id == "service:db:auto_failover_enabled")
                .unwrap()
        });
        let functions = view.read_with(cx, |this, _| {
            this.editor
                .beta
                .fields
                .iter()
                .position(|field| field.definition.id == "unlock:Function")
                .unwrap()
        });
        let selector: &'static str =
            Box::leak(format!("sidebar-row-{}", service.label()).into_boxed_str());
        let bounds = cx
            .debug_bounds(selector)
            .expect("Each service has its own real sidebar route");
        cx.simulate_click(bounds.center(), Modifiers::default());
        draw(&view, cx);
        assert!(view.read_with(cx, |this, _| this.editor.section
            == editor_ui::Section::Service(service)));
        assert_eq!(cx.debug_bounds("editor-shared-footer").unwrap(), footer);
        let db_selector: &'static str =
            Box::leak(format!("beta-action-Edit-{db}").into_boxed_str());
        assert_eq!(
            cx.debug_bounds(db_selector).is_some(),
            service == editor_ui::Service::Databases,
            "{service:?}"
        );
        if service == editor_ui::Service::Functions {
            let selector: &'static str =
                Box::leak(format!("beta-action-Edit-{functions}").into_boxed_str());
            assert!(
                cx.debug_bounds(selector).is_some(),
                "Unlock fields must be visible without another disclosure"
            );
        }
    }
    let (view, cx) = service_fixture(cx);
    let footer = cx.debug_bounds("editor-shared-footer").unwrap();
    let db = view.read_with(cx, |this, _| {
        this.editor
            .beta
            .fields
            .iter()
            .position(|field| field.definition.id == "service:db:auto_failover_enabled")
            .unwrap()
    });
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.editor_navigate(
                editor_ui::Section::Service(editor_ui::Service::Databases),
                window,
                cx,
            );
            for action in [
                super::beta_ui::Action::Edit,
                super::beta_ui::Action::Toggle,
                super::beta_ui::Action::Save,
            ] {
                this.beta_action(db, action, window, cx);
            }
            this.editor_navigate(
                editor_ui::Section::Service(editor_ui::Service::Cdn),
                window,
                cx,
            );
            assert_eq!(this.editor.beta.edits().len(), 1);
            assert!(this.editor_ready());
        })
    });
    draw(&view, cx);
    assert_eq!(cx.debug_bounds("editor-shared-footer").unwrap(), footer);
}

#[gpui::test]
fn scroll_mod_list_dispatch(cx: &mut TestAppContext) {
    use gpui::{ScrollDelta, ScrollWheelEvent};
    let (view, cx) = fixture(cx);
    let root = tempfile::tempdir().unwrap();
    view.update(cx, |this, _| {
        this.editor.section = editor_ui::Section::Mods;
        this.installed = (0..256)
            .map(|i| crate::packs::Pack {
                path: root.path().join(format!("pack-{i}")),
                aliases: vec![],
                blocked: None,
                manifest: crate::packs::Manifest {
                    id: format!("test.{i}"),
                    script: None,
                    version: "1.0.0".into(),
                    content: vec!["hardware".into()],
                    kind: vec!["content".into()],
                    affects_gameplay: true,
                    dependencies: Default::default(),
                },
            })
            .collect();
    });
    draw(&view, cx);
    draw(&view, cx);
    let first = cx.debug_bounds("installed-card-test.0").unwrap();
    let position = first.center();
    cx.simulate_mouse_move(position, None, Modifiers::default());
    let start = std::time::Instant::now();
    for _ in 0..20 {
        cx.simulate_event(ScrollWheelEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), px(-64.))),
            ..Default::default()
        });
        draw(&view, cx);
    }
    eprintln!(
        "256 mods, 20 GPUI wheel and draw cycles: {:?}",
        start.elapsed()
    );
    assert!(
        cx.debug_bounds("installed-card-test.0")
            .is_none_or(|b| b.top() < first.top())
    );
}

#[gpui::test]
fn installed_mod_cards_keep_an_exact_eight_pixel_gap(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |this, _| {
        this.editor.section = editor_ui::Section::Mods;
        this.installed = (0..4)
            .map(|index| crate::packs::Pack {
                path: format!("synthetic-{index}").into(),
                aliases: vec![],
                blocked: None,
                manifest: crate::packs::Manifest {
                    id: format!("test.{index}"),
                    script: None,
                    version: "1.0.0".into(),
                    content: vec!["hardware".into()],
                    kind: vec!["content".into()],
                    affects_gameplay: true,
                    dependencies: Default::default(),
                },
            })
            .collect();
    });
    draw(&view, cx);
    for index in 0..3 {
        let current: &'static str =
            Box::leak(format!("installed-card-test.{index}").into_boxed_str());
        let next: &'static str =
            Box::leak(format!("installed-card-test.{}", index + 1).into_boxed_str());
        let current = cx.debug_bounds(current).unwrap();
        let next = cx.debug_bounds(next).unwrap();
        assert_eq!(next.top() - current.bottom(), px(8.));
    }
}
