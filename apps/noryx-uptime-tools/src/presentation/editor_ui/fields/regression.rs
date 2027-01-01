use super::{Field, FieldAction};
use crate::presentation::{Manager, editor_ui, theme};
use gpui::{AppContext, IntoElement, Modifiers, TestAppContext, WindowAppearance, point, px, size};

#[gpui::test]
fn locked_fields_confirm_reset_restore_and_validate_independently(cx: &mut TestAppContext) {
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let target = slot.clone();
    let (root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            let mut manager = Manager::with_preferences(
                window,
                cx,
                WindowAppearance::Dark,
                theme::Preferences::default(),
            );
            manager.applied_caption =
                Some(manager.preferences.appearance.dark(window.appearance()));
            manager
        });
        *target.borrow_mut() = Some(view.clone());
        noryx_ui::catalog::Root::new(view, window, cx)
    });
    let view = slot.borrow_mut().take().unwrap();
    view.update(cx, |this, cx| {
        this.selected_save = Some("synthetic.save".into());
        this.loaded = Some(crate::save::decode(crate::editor::tests::fixture(b"CSIMD")).unwrap());
        this.sync_editor(cx);
        assert!(this.editor.section == editor_ui::Section::General);
        assert!(
            this.editor
                .fields
                .iter()
                .all(|field| !field.editing && !field.changed())
        );
    });
    cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
        root.clone().into_any_element()
    });
    let general = cx.debug_bounds("sidebar-row-General").unwrap();
    assert!(
        general.size.height <= px(40.),
        "Sidebar rows must stay compact"
    );
    let edit = cx
        .debug_bounds("field-edit-cash")
        .expect("Locked field Edit button");
    assert!(cx.debug_bounds("field-save-cash").is_none());
    cx.simulate_click(edit.center(), Modifiers::default());
    view.update(cx, |this, _| {
        assert!(this.editor.fields[Field::Cash.index()].editing)
    });
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            let original = this.editor.fields[1].original.clone();
            this.editor.fields[1]
                .number
                .as_ref()
                .unwrap()
                .update(cx, |input, cx| input.set_value("", window, cx));
            this.field_action(Field::Cash, FieldAction::Save, window, cx);
            assert!(this.editor.fields[1].editing && this.editor.fields[1].error.is_some());
            assert_eq!(this.editor.fields[1].accepted, original);
            this.field_action(Field::Cash, FieldAction::Reset, window, cx);
            assert!(!this.editor.fields[1].editing && this.editor.fields[1].error.is_none());
            assert_eq!(this.editor.fields[1].input.read(cx).value(), original);
            this.field_action(Field::Cash, FieldAction::Edit, window, cx);
            this.editor.fields[1]
                .number
                .as_ref()
                .unwrap()
                .update(cx, |input, cx| input.set_value("2500000.25", window, cx));
            this.field_action(Field::Cash, FieldAction::Save, window, cx);
            assert!(!this.editor.fields[1].editing && this.editor.fields[1].changed());
            assert_eq!(this.editor.fields[1].accepted, "2500000.25");
            assert!(!this.editor.fields[0].changed() && !this.editor.fields[0].editing);
            // A locked field cannot save an externally changed input buffer.
            this.editor.fields[1]
                .input
                .update(cx, |input, cx| input.set_value("1", cx));
            this.field_action(Field::Cash, FieldAction::Save, window, cx);
            assert_eq!(this.editor.fields[1].accepted, "2500000.25");
        })
    });
    cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
        root.clone().into_any_element()
    });
    let restore = cx
        .debug_bounds("field-restore-cash")
        .expect("Restore original button");
    cx.simulate_click(restore.center(), Modifiers::default());
    assert!(view.read_with(cx, |this, _| {
        this.editor
            .fields
            .iter()
            .all(|field| !field.editing && !field.changed())
    }));
}
