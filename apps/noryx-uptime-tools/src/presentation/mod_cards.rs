use super::*;

pub(super) use noryx_ui::Tone;

impl Manager {
    pub(super) fn mod_card(
        &self,
        id: &str,
        version: &str,
        note: String,
        tone: Tone,
        action: Control,
    ) -> Div {
        let ui = self.ui;
        let image = self.avatars_enabled.then(|| self.avatars.get(id)).flatten();
        let avatar = if let Some(path) = image {
            img(path.clone())
                .size(px(if ui.islands { 32. } else { 44. }))
                .object_fit(ObjectFit::Cover)
                .rounded(px(4.))
                .with_fallback(move || ui.fallback().into_any_element())
                .into_any_element()
        } else {
            ui.fallback().into_any_element()
        };
        ui.0.mod_card(pretty_id(id), version, note, tone, action, avatar)
    }

    fn installed_card(&self, pack: &Pack, existing: bool, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let id = pack.manifest.id.clone();
        let queued = self.additions.contains(&id);
        let allowed = !self.is_busy() && !existing && pack.blocked.is_none();
        let (state, tone) = if existing {
            ("In save", Tone::Success)
        } else if queued {
            ("Undo", Tone::Success)
        } else if pack.blocked.is_some() {
            ("Unavailable", Tone::Warning)
        } else {
            ("Add", Tone::Primary)
        };
        let mut button = ui.action(format!("add-{id}"), state, tone, allowed).when(
            matches!(tone, Tone::Primary),
            |b| {
                b.flex_row_reverse()
                    .gap_2()
                    .child(noryx_ui::icons::Icon::new(noryx_ui::icons::IconName::Add01).size(16.))
            },
        );
        if allowed {
            button =
                button.on_click(cx.listener(move |this, _, _, cx| this.toggle(id.clone(), cx)));
        }
        let note = if existing {
            "Registered in this snapshot".into()
        } else if let Some(reason) = &pack.blocked {
            reason.clone()
        } else if pack.manifest.uses_lua() {
            if queued {
                "Lua · Pending approval during review".into()
            } else {
                "Lua · Starts when you load the new snapshot in Uptime".into()
            }
        } else if queued {
            "Added to the planned variant".into()
        } else if pack.manifest.content.iter().any(|c| c == "scenarios") {
            "Hardware only · Current scenario preserved".into()
        } else {
            pack.manifest.id.clone()
        };
        let note = format!("{note} · {}", self.mod_index.origin(pack));
        self.mod_card(
            &pack.manifest.id,
            &pack.manifest.version,
            note,
            if queued { Tone::Success } else { Tone::Neutral },
            button,
        )
        .debug_selector({
            let id = pack.manifest.id.clone();
            move || format!("installed-card-{id}")
        })
    }

    pub(super) fn installed_cards(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;

        let old: BTreeSet<_> = self
            .loaded
            .as_ref()
            .map(|save| save.active.iter().map(|p| p.id.as_str()).collect())
            .unwrap_or_default();
        let mut copies = BTreeMap::<&str, Vec<usize>>::new();
        for (i, p) in self.alternatives.iter().enumerate() {
            copies.entry(&p.manifest.id).or_default().push(i);
        }
        let mut rows = Vec::new();
        // Most catalogs have one copy per ID. Index those directly, without
        // allocating or walking the complete list on each scroll event.
        let indexed = !copies.is_empty() || !self.mod_query.is_empty();
        let matches = |pack: &Pack| {
            self.mod_query.is_empty()
                || [
                    &pack.manifest.id,
                    &pack.manifest.version,
                    &pretty_id(&pack.manifest.id),
                    &self.mod_index.origin(pack),
                ]
                .iter()
                .any(|text| text.to_lowercase().contains(&self.mod_query))
        };
        if indexed {
            rows.reserve(self.installed.len() + self.alternatives.len());
            for pack in &self.installed {
                if matches(pack) {
                    rows.push(Ok(pack));
                }
                if let Some(alternatives) = copies.get(pack.manifest.id.as_str()) {
                    rows.extend(
                        alternatives
                            .iter()
                            .copied()
                            .filter(|&i| matches(&self.alternatives[i]))
                            .map(Err),
                    );
                }
            }
        }
        let count = if indexed {
            rows.len()
        } else {
            self.installed.len()
        };
        let mut list = self.installed_window.render(
            "installed-mod-cards",
            &self.scrolls[scrollbars::Area::Installed as usize],
            count,
            |i| match rows
                .get(i)
                .copied()
                .unwrap_or_else(|| Ok(&self.installed[i]))
            {
                Ok(pack) => self.installed_card(pack, old.contains(pack.manifest.id.as_str()), cx),
                Err(index) => {
                    let other = &self.alternatives[index];
                    let id = other.manifest.id.clone();
                    let enabled = !self.is_busy() && !self.additions.contains(&id);
                    let mut button = ui.action(
                        format!("use-copy-{index}"),
                        "Use this copy",
                        Tone::Primary,
                        enabled,
                    );
                    if enabled {
                        button = button.on_click(cx.listener(move |this, _, _, cx| {
                            if this.is_busy() || this.additions.contains(&id) {
                                return;
                            }
                            if let Some(selected) =
                                this.installed.iter_mut().find(|p| p.manifest.id == id)
                                && let Some(candidate) = this
                                    .alternatives
                                    .get_mut(index)
                                    .filter(|p| p.manifest.id == id)
                            {
                                std::mem::swap(selected, candidate);
                                this.plan = None;
                                this.refresh_dependency_guards();
                                cx.notify();
                            }
                        }));
                    }
                    self.mod_card(
                        &other.manifest.id,
                        &other.manifest.version,
                        format!("Alternative copy · {}", self.mod_index.origin(other)),
                        Tone::Neutral,
                        button,
                    )
                }
            },
        );
        if count == 0 {
            list = list.child(
                ui.meta(if self.installed.is_empty() {
                    "No installed mods found. Check Settings."
                } else {
                    "No mods match this filter."
                })
                .p_2()
                .debug_selector(|| "no-installed-matches".into()),
            );
        }
        let title = div()
            .flex()
            .items_center()
            .flex_none()
            .h(px(32.))
            .gap_2()
            .child(
                ui.label("Installed mods", TEXT, 15.)
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            )
            .child(
                div()
                    .w(relative(0.45))
                    .max_w(px(285.))
                    .child(self.mod_search.clone()),
            );
        div()
            .flex()
            .flex_1()
            .flex_col()
            .min_h_0()
            .min_w_0()
            .gap_2()
            .child(title)
            .child(self.scroller(scrollbars::Area::Installed, list, cx))
    }

    fn registered_card(&self, pack: &save::ActivePack, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let id = pack.id.clone();
        let removing = self.removals.contains(&id);
        let reason = self.removal_reason(&id);
        let allowed = !self.is_busy()
            && (removing || reason.is_none())
            && self.installed.iter().any(|p| p.manifest.id == id);
        let (state, tone) = if removing {
            ("Undo", Tone::Removal)
        } else if reason.is_some() {
            ("Protected", Tone::Warning)
        } else {
            ("Remove", Tone::Removal)
        };
        let mut button = ui.action(format!("remove-{id}"), state, tone, allowed);
        if allowed {
            button = button
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_remove(id.clone(), cx)));
        }
        let note = if removing {
            "Removed from the planned variant".into()
        } else if reason.is_some_and(|reason| reason.contains("still in use")) {
            "In use · Remove equipment in Uptime first".into()
        } else if let Some(reason) = reason {
            reason.to_owned()
        } else {
            "Unused hardware · Eligible for removal".into()
        };
        self.mod_card(
            &pack.id,
            &pack.version,
            note,
            if removing {
                Tone::Removal
            } else {
                Tone::Neutral
            },
            button,
        )
    }

    pub(super) fn registered_cards(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let old = self
            .loaded
            .as_ref()
            .map(|save| save.active.as_slice())
            .unwrap_or_default();
        let additions: Vec<_> = self.additions.iter().take(128).collect();
        let mut list = self.registered_window.render(
            "registered-mod-cards",
            &self.scrolls[scrollbars::Area::Registered as usize],
            old.len() + additions.len(),
            |i| {
                if let Some(pack) = old.get(i) {
                    return self.registered_card(pack, cx);
                }
                let id = additions[i - old.len()];
                let selected = id.clone();
                let version = self
                    .installed
                    .iter()
                    .find(|pack| pack.manifest.id == *id)
                    .map_or("?", |pack| pack.manifest.version.as_str());
                let button = ui
                    .action(
                        format!("undo-add-{id}"),
                        "Undo",
                        Tone::Success,
                        !self.is_busy(),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(selected.clone(), cx)));
                self.mod_card(
                    id,
                    version,
                    "Pending addition".into(),
                    Tone::Success,
                    button,
                )
            },
        );
        if old.is_empty() && self.additions.is_empty() {
            list = list.child(ui.meta("No mods in this snapshot yet.").p_2());
        }
        let count = (old.len() + self.additions.len()).saturating_sub(self.removals.len());
        let title = div()
            .flex()
            .items_center()
            .flex_none()
            .h(px(32.))
            .gap_2()
            .child(
                ui.label("In this snapshot", TEXT, 15.)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(ui.label(count.to_string(), MUTED, 12.));
        div()
            .flex()
            .flex_1()
            .flex_col()
            .min_h_0()
            .min_w_0()
            .gap_2()
            .child(title)
            .child(self.scroller(scrollbars::Area::Registered, list, cx))
    }
}
