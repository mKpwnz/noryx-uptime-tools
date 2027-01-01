use super::*;
use noryx_ui::icons::IconName;

impl Manager {
    pub(super) fn toggle_pick(&mut self, u: u8, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        let d = s.book.current();
        if d.at(u).is_none_or(|p| p.fixed) {
            return;
        }
        let units = d.members(u);
        let mut picked = std::mem::take(&mut s.batch.picked);
        picked.retain(|n| d.at(*n).is_some_and(|p| !p.fixed));
        if units.is_subset(&picked) {
            picked.retain(|n| !units.contains(n));
        } else {
            picked.extend(units);
        }
        s.reset_pick();
        s.batch.picked = picked;
        cx.notify();
    }

    fn select_matches(&mut self, u: u8, family: bool, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        let d = s.book.current();
        let Some(slot) = d.at(u) else { return };
        let key = s.current_item(&slot.item).sku();
        let set = key.family();
        s.batch.picked = d
            .devices
            .iter()
            .filter(|p| {
                !p.fixed
                    && if family {
                        set.is_some() && p.item.family() == set
                    } else {
                        s.current_item(&p.item).sku() == key
                    }
            })
            .map(|p| p.start)
            .collect();
        cx.notify();
    }

    fn focus_group_part(&mut self, u: u8, whole: bool, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        if s.batch.dialog.is_some() || s.batch.prompt.is_some() {
            return;
        }
        let Some((origin, position)) = s.menu else {
            return;
        };
        let members = s.book.current().members(origin);
        if members.len() < 2 || !members.contains(&u) {
            return;
        }
        s.batch.styles_open = false;
        s.batch.picked = if whole { members } else { [u].into() };
        s.menu = Some((u, position));
        cx.notify();
    }

    pub(super) fn group_rack(&self, u: u8, whole: bool, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let d = s.book.current();
        let members = d.members(u);
        let mut rows = div().id("group-slots").overflow_y_scroll();
        let mut height = 0.;
        let mut cursor = None;
        for &start in members.iter().rev() {
            let Some(p) = d.at(start) else {
                continue;
            };
            let top = start + p.item.height - 1;
            if let Some(previous) = cursor
                && previous > top + 1
            {
                height += 20.;
                rows = rows.child(ui.meta(format!("{}U gap", previous - top - 1)).h(px(20.)));
            }
            cursor = Some(start);
            let unit = if s.template_edit.is_some() {
                d.size + 1 - top
            } else {
                start
            };
            let selected = !whole && start == u;
            let h = 32. * f32::from(p.item.height.min(3));
            height += h + 3.;
            rows = rows.child(
                div()
                    .id(("group-part", start as usize))
                    .debug_selector(move || format!("group-part-{start}"))
                    .relative()
                    .h(px(h))
                    .mb(px(3.))
                    .w_full()
                    .rounded_sm()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_1()
                    .cursor_pointer()
                    .bg(ui.rgb(if selected { ACCENT_BG } else { SURFACE }))
                    .hover(move |el| el.bg(ui.rgb(HOVER)))
                    .child(ui.label(
                        format!("{unit:02}"),
                        if selected { ACCENT_TEXT } else { MUTED },
                        FONT_SMALL,
                    ))
                    .child(
                        s.front_image(&p.item, s.find(&p.item).is_some(), ui)
                            .flex_1()
                            .min_w_0()
                            .h_full(),
                    )
                    .child(ui.label(format!("{}U", p.item.height), MUTED, FONT_SMALL))
                    .child(
                        div()
                            .absolute()
                            .left(px(30.))
                            .max_w(relative(0.78))
                            .px_1()
                            .rounded_sm()
                            .bg(rgba(if selected { 0x005a99ed } else { 0x09090ddc }))
                            .text_color(rgb(0xffffff))
                            .text_size(px(12.))
                            .truncate()
                            .child(p.label().to_owned()),
                    )
                    .on_click(cx.listener(move |v, _, _, cx| v.focus_group_part(start, false, cx))),
            );
        }
        let editing = s.batch.dialog.is_some() || s.batch.prompt.is_some();
        div()
            .debug_selector(|| "group-rack".into())
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        ui.label("Devices", TEXT, FONT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(ui.badge(members.len().to_string(), false))
                    .child(div().flex_1())
                    .child(
                        ui.smooth_toggle(
                            "group-all",
                            "Whole group",
                            whole,
                            ControlSize::XSmall,
                            !editing,
                        )
                        .debug_selector(|| "group-all".into())
                        .on_click(cx.listener(move |v, _, _, cx| v.focus_group_part(u, true, cx))),
                    ),
            )
            .child(
                div()
                    .h(px(height.min(320.)))
                    .flex()
                    .flex_col()
                    .child(s.scroll[6].view(ui.0, scrollbars::Area::Components, rows)),
            )
            .child(ui.meta(if editing {
                "Finish or cancel the current edit."
            } else if whole {
                "Select a device to edit it."
            } else {
                "Editing one device"
            }))
    }

    pub(super) fn batch_actions(&self, u: u8, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let d = s.book.current();
        let p = d.at(u).expect("current menu target");
        let picked = &s.batch.picked;
        let action = |id: &'static str, icon, label, shortcut| {
            self.context_action(id, icon, label, shortcut)
                .debug_selector(move || id.into())
        };
        let mut menu = div().relative().flex().flex_col().gap_0p5();
        let mut popup = None;
        let rename = action("rename-unit", IconName::Pencil, "Rename", "F2")
            .on_click(cx.listener(move |v, _, window, cx| v.begin_rename(u, window, cx)));
        if p.fixed {
            return menu.child(rename);
        }
        let family = p.item.family();
        let finishes = s.finishes(&p.item);
        let same_family = family.is_some()
            && picked.iter().all(|n| {
                d.at(*n)
                    .is_some_and(|q| q.item.family() == family && !q.fixed)
            });
        let linked = p.link != 0;
        if picked.len() > 1 && !linked {
            menu = menu.child(ui.meta(format!("{} devices selected", picked.len())));
        }
        if same_family && finishes.len() > 1 {
            let open = s.batch.styles_open;
            let current = s.current_item(&p.item);
            let single = picked
                .iter()
                .all(|n| d.at(*n).is_some_and(|q| same_hardware(&q.item, &current)));
            let label = if single {
                current.style().unwrap().1
            } else {
                "Mixed styles"
            };
            menu = menu.min_h(px(250.)).child(
                div()
                    .id("change-style")
                    .debug_selector(|| "change-style".into())
                    .w_full()
                    .h(px(48.))
                    .flex_none()
                    .rounded(px(4.))
                    .bg(ui.rgb(SURFACE))
                    .hover(move |v| v.bg(ui.rgb(BORDER)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .child(ui.meta("Style"))
                    .when(single, |v| {
                        v.child(
                            s.front_image(&current, true, ui)
                                .flex_1()
                                .min_w_0()
                                .h(px(32.))
                                .debug_selector(|| "active-style".into()),
                        )
                    })
                    .child(
                        ui.label(label.to_string(), TEXT, FONT_SMALL)
                            .w(px(94.))
                            .truncate(),
                    )
                    .child(
                        noryx_ui::icons::Icon::new(if open {
                            IconName::ChevronUp
                        } else {
                            IconName::ChevronDown
                        })
                        .size(14.),
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.planner.batch.styles_open = !open;
                        cx.notify();
                    })),
            );
            if open {
                let mut options = div()
                    .id("finish-options")
                    .p_1()
                    .rounded_md()
                    .shadow_lg()
                    .bg(ui.rgb(SURFACE))
                    .flex()
                    .flex_wrap()
                    .max_h(px(196.))
                    .overflow_y_scroll();
                for (i, key) in finishes.iter().enumerate() {
                    let item = (*key).clone();
                    let mut name = item.style().unwrap().1.to_string();
                    let duplicate = finishes
                        .iter()
                        .any(|other| other.id == item.id && **other != item);
                    if duplicate {
                        name.push_str(&format!(
                            " · {} {}",
                            if item.workshop.is_some() {
                                "WS"
                            } else {
                                "Local"
                            },
                            item.version
                        ));
                    }
                    options = options.child(
                        div()
                            .id(("finish", i))
                            .w(relative(0.5))
                            .flex_none()
                            .h(px(60.))
                            .p_1()
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .rounded(px(4.))
                            .when(single && item == current, |v| v.bg(rgb(0x1d3b53)))
                            .hover(|v| v.bg(rgb(0x245071)))
                            .debug_selector(move || format!("style-choice-{i}"))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        s.front_image(&item, true, ui)
                                            .w_full()
                                            .h(px(30.))
                                            .debug_selector(move || format!("style-front-{i}")),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .when_some(item.swatch(), |r, c| {
                                                r.child(
                                                    div().size(px(8.)).rounded_full().bg(rgb(c)),
                                                )
                                            })
                                            .child(ui.label(name, MUTED, FONT_SMALL).truncate()),
                                    ),
                            )
                            .on_click(cx.listener(move |v, _, _, cx| {
                                let starts = v.planner.batch.picked.clone();
                                v.edit_component(cx, |b| {
                                    anyhow::ensure!(
                                        starts.iter().all(|n| b
                                            .current()
                                            .at(*n)
                                            .is_some_and(|q| q.item.family() == item.family())),
                                        "Select one style family."
                                    );
                                    b.edit().replace(&starts, &item)
                                });
                            })),
                    );
                }
                popup = Some(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(if picked.len() > 1 && !linked {
                            74.
                        } else {
                            50.
                        }))
                        .occlude()
                        .child(options),
                );
            }
            let style = p.item.clone();
            menu = menu.child(
                action("copy-finish", IconName::Copy, "Copy style", "").on_click(cx.listener(
                    move |v, _, _, cx| {
                        v.planner.copied_style = Some(style.clone());
                        cx.notify();
                    },
                )),
            );
            if let Some(style) = s
                .copied_style
                .as_ref()
                .and_then(|saved| finishes.iter().find(|f| ***f == s.current_item(saved)))
            {
                let item = (**style).clone();
                let label = format!("Apply {}", item.style().unwrap().1);
                menu = menu
                    .child(
                        self.context_action(
                            "apply-finish",
                            IconName::Palette,
                            "Apply copied style",
                            "",
                        )
                        .debug_selector(|| "apply-finish".into())
                        .on_click(cx.listener(move |v, _, _, cx| {
                            let starts = v.planner.batch.picked.clone();
                            v.edit_component(cx, |b| b.edit().replace(&starts, &item));
                        })),
                    )
                    .child(ui.meta(label));
            }
        }
        if picked.len() == 1 {
            menu = menu.child(rename);
        }
        if !linked {
            menu = menu.child(
                action("pick-sku", IconName::ListChecks, "Select identical", "")
                    .on_click(cx.listener(move |v, _, _, cx| v.select_matches(u, false, cx))),
            );
            if finishes.len() > 1 {
                menu = menu.child(
                    action("pick-family", IconName::Palette, "Select family", "")
                        .on_click(cx.listener(move |v, _, _, cx| v.select_matches(u, true, cx))),
                );
            }
        }
        if picked
            .iter()
            .all(|n| d.at(*n).is_some_and(|q| q.item.height == p.item.height))
        {
            menu = menu.child(
                action("replace-selection", IconName::Replace, "Replace…", "")
                    .on_click(cx.listener(|v, _, _, cx| v.show_batch(Dialog::Replace, cx))),
            );
        }
        if linked && picked.len() == 1 {
            return menu.children(popup);
        }
        if linked {
            menu = menu.child(
                action("unlink-group", IconName::Ungroup, "Ungroup", "").on_click(cx.listener(
                    move |v, _, _, cx| {
                        v.design_change(cx, |b| {
                            let units = b.current().members(u);
                            b.edit().group_devices(&units, false)
                        });
                    },
                )),
            );
        }
        if picked.len() > 1
            && picked != &d.members(u)
            && picked.iter().all(|n| d.members(*n).is_subset(picked))
        {
            menu = menu.child(action("link-group", IconName::Group, "Group", "").on_click(
                cx.listener(|v, _, _, cx| {
                    let units = v.planner.batch.picked.clone();
                    v.design_change(cx, |b| b.edit().group_devices(&units, true));
                }),
            ));
        }
        menu.when(s.template_edit.is_none(), |m| {
            m.child(
                action("make-template", IconName::Save, "Save template…", "").on_click(
                    cx.listener(move |v, _, _, cx| {
                        if v.planner.batch.picked.len() == 1 {
                            v.planner.batch.picked = v.planner.book.current().members(u);
                        }
                        v.show_batch(Dialog::NameTemplate, cx);
                    }),
                ),
            )
        })
        .child(
            action(
                "rack-menu-remove",
                IconName::Trash,
                if linked {
                    "Delete group…"
                } else if picked.len() > 1 {
                    "Delete selection…"
                } else {
                    "Delete"
                },
                "Del",
            )
            .on_click(cx.listener(move |v, _, _, cx| {
                if v.planner.batch.picked.len() > 1 {
                    v.confirm_removal(&v.planner.batch.picked.clone(), cx);
                } else {
                    v.design_change(cx, |b| b.edit().remove(u));
                }
            })),
        )
        .children(popup)
    }

    pub(super) fn show_batch(&mut self, mode: Dialog, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        s.menu = s.group_menu();
        s.batch.dialog = Some(mode);
        s.sources_open = false;
        s.batch.filters = Default::default();
        s.error = None;
        s.scroll[5].scroll_to_start();
        s.batch_name.update(cx, |t, cx| t.set_value("", cx));
        s.batch_search.update(cx, |t, cx| t.set_value("", cx));
        cx.notify();
    }

    pub(super) fn cancel_batch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window);
        let s = &mut self.planner;
        s.sources_open = false;
        if s.group_menu().is_some() {
            s.batch.dialog = None;
            s.error = None;
        } else {
            s.reset_pick();
        }
        cx.notify();
    }

    fn store_batch(&mut self, cx: &mut Context<Self>) {
        let s = &self.planner;
        let name = s.batch_name.read(cx).value().trim().to_owned();
        let starts = s.batch.picked.clone();
        self.edit_component(cx, |b| b.save_template(&starts, name));
    }

    pub(super) fn batch_dialog(&self, mode: Dialog, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let (title, description): (String, String) = match mode {
            Dialog::NameTemplate => (
                "Save group template".into(),
                format!(
                    "{} devices · Available to all projects after saving.",
                    s.batch.picked.len()
                ),
            ),
            Dialog::Replace => ("Replace devices".into(), String::new()),
        };
        let mut panel = ui
            .island()
            .flex()
            .flex_col()
            .p_4()
            .gap_2()
            .child(ui.label(title, TEXT, FONT_SECTION))
            .when(!description.is_empty(), |v| v.child(ui.meta(description)));
        let naming = matches!(mode, Dialog::NameTemplate);
        if naming {
            panel = panel.child(s.batch_name.clone());
        } else {
            let height = s
                .batch
                .picked
                .first()
                .and_then(|u| s.book.current().at(*u))
                .map_or(0, |p| p.item.height);
            panel = ui
                .island()
                .flex()
                .flex_col()
                .p_1()
                .child(self.hardware_catalog(920., Some(height), cx));
        }
        if let Some(e) = &s.error {
            panel = panel.child(ui.label(e.clone(), ACCENT_TEXT, FONT_SMALL));
        }
        let mut actions = div().flex().items_center().justify_end().gap_2().child(
            ui.button("close-batch", "Cancel", false, true)
                .debug_selector(|| "close-batch".into())
                .on_click(cx.listener(|v, _, window, cx| v.cancel_batch(window, cx))),
        );
        if naming {
            actions = actions.child(
                ui.button("store-batch", "Save", true, true)
                    .debug_selector(|| "store-batch".into())
                    .on_click(cx.listener(move |v, _, window, cx| {
                        v.focus.focus(window);
                        v.store_batch(cx);
                    })),
            );
        }
        panel.child(actions)
    }
}
