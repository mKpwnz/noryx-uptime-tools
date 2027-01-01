use super::*;
use noryx_ui::tooltip::text as tip;

impl Manager {
    pub(in crate::presentation) fn top_menu(&self, window: &Window, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let width = f32::from(window.viewport_size().width);
        let compact = layout::compact_navigation(window);
        let owner = self.planner.owner.is_some();
        let mut row = div()
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .pl(px(17.))
            .pr(px(10.))
            .gap(px(6.))
            .child(ui.brand(132., None).px_0().mr(px(18.)));
        if owner {
            row = row
                .child(ui.meta("Rack Studio   /   Designer"))
                .child(div().flex_1());
        } else {
            let mut tabs = ui
                .island()
                .flex()
                .items_center()
                .h(px(42.))
                .p_1()
                .gap(px(3.));
            for &page in Page::tabs().iter().filter(|p| p.visible()) {
                let (id, label, icon) = page.navigation();
                let active =
                    self.page == page || (page == Page::Scenarios && self.page == Page::Sandbox);
                let show = !compact || (active && width >= 990.);
                let dirty = match page {
                    Page::Rack => self.planner.draft_name().is_some(),
                    Page::ModManager => self.has_editor_changes(),
                    _ => false,
                };
                let tab = ui
                    .navigation_surface(id, if show { label } else { "" }, icon, active, BG)
                    .h(px(34.))
                    .relative()
                    .flex_none()
                    .px(px(if width >= 1440. { 13. } else { 9. }))
                    .gap_2()
                    .when(!show, |tab| tab.w(px(34.)).px_0().justify_center())
                    .when(dirty, |tab| {
                        tab.child(
                            div()
                                .absolute()
                                .top(px(3.))
                                .right(px(3.))
                                .size(px(6.))
                                .rounded_full()
                                .bg(rgb(0xe2b747)),
                        )
                    })
                    .debug_selector(move || id.into())
                    .on_click(cx.listener(move |v, _, window, cx| v.navigate(page, window, cx)));
                tabs = tabs.child(tip(
                    ("nav-tip", page as usize),
                    if dirty {
                        format!("{label} · Unsaved changes")
                    } else {
                        label.into()
                    },
                    tab,
                ));
            }
            row = row
                .child(tabs)
                .child(div().flex_1().h_full())
                .child(self.source_updates(window, cx))
                .child(tip(
                    "settings-tip",
                    "Settings",
                    ui.navigation_icon(
                        "menu-settings",
                        Page::Settings.navigation().2,
                        self.page == Page::Settings,
                    )
                    .debug_selector(|| "menu-settings".into())
                    .on_click(cx.listener(|v, _, w, cx| v.navigate(Page::Settings, w, cx))),
                ));
        }
        row.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(div().mx(px(6.)).w(px(1.)).h(px(18.)).bg(ui.rgb(BORDER)))
                .flex_none()
                .debug_selector(|| "tools-window-controls".into())
                .child(self.window_controls(window.is_maximized(), cx)),
        )
    }

    fn show_overlay(&mut self, overlay: Overlay, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy()
            || self.header.dragged
            || self.planner.owner.is_some()
            || self.dialog_key.is_some()
        {
            return;
        }
        self.sources_open = false;
        self.select.dismiss = true;
        self.home.overlay = Some(overlay);

        self.home
            .command
            .update(cx, |field, cx| field.set_value("", cx));
        self.home.command.focus_handle(cx).focus(window);
        cx.notify();
    }
    fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.home.overlay = None;
        self.focus.focus(window);
        cx.notify();
    }
    pub(in crate::presentation) fn shell_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        if key.modifiers.control && key.key == "k" {
            self.show_overlay(Overlay::Find, window, cx);
            cx.stop_propagation();
        } else if self.home.overlay.is_some() {
            if key.key == "escape" {
                self.close_overlay(window, cx);
            } else if key.key == "enter"
                && let Some((page, _)) = self.commands(cx).first().cloned()
            {
                self.close_overlay(window, cx);
                self.navigate(page, window, cx);
            }
            cx.stop_propagation();
        } else {
            self.rack_shortcut(event, window, cx);
        }
    }
    pub(super) fn commands(&self, cx: &Context<Self>) -> Vec<(Page, String)> {
        let query = self.home.command.read(cx).value().trim().to_lowercase();
        Page::tabs()
            .iter()
            .copied()
            .chain([Page::Sandbox, Page::Settings, Page::Updates])
            .filter(|p| p.visible())
            .map(|p| (p, p.navigation().1.to_owned()))
            .filter(|(_, name)| name.to_lowercase().contains(&query))
            .collect()
    }
    pub(in crate::presentation) fn command_overlay(&self, cx: &Context<Self>) -> Option<Div> {
        self.home.overlay?;
        let ui = self.ui;
        let commands = self.commands(cx);
        let mut panel = ui
            .island()
            .id("shell-popup")
            .occlude()
            .w(px(480.))
            .p_3()
            .flex()
            .flex_col()
            .gap_1()
            .on_mouse_down_out(cx.listener(|v, _, window, cx| v.close_overlay(window, cx)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        ui.label("Find command", TEXT, FONT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        ui.button("close-shell-popup", "Close", false, true)
                            .on_click(cx.listener(|v, _, w, cx| v.close_overlay(w, cx))),
                    ),
            )
            .child(self.home.command.clone())
            .when(commands.is_empty(), |p| {
                p.child(ui.meta("No matching commands.").p_3())
            });
        for (page, name) in commands {
            let (_, _, icon) = page.navigation();
            panel = panel.child(
                ui.navigation_surface(("open-tool", page as usize), name, icon, false, BG)
                    .w_full()
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.close_overlay(w, cx);
                        v.navigate(page, w, cx);
                    })),
            );
        }
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .justify_center()
                .items_start()
                .pt(px(82.))
                .child(
                    div()
                        .id("shell-scrim")
                        .occlude()
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x00000077)),
                )
                .child(panel),
        )
    }
}
