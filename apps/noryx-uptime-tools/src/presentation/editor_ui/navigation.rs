//! Tools owns routes and service grouping; the shared UI crate owns their presentation.
use super::*;
use noryx_ui::{
    icons::IconName,
    sidebar::{Sidebar, SidebarGroup, SidebarItem},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::presentation) enum Service {
    Cdn,
    Databases,
    Functions,
    Kubernetes,
    LoadBalancers,
    ObjectStorage,
    VirtualMachines,
}
impl Service {
    pub const ALL: [Self; 7] = [
        Self::Cdn,
        Self::Databases,
        Self::Functions,
        Self::Kubernetes,
        Self::LoadBalancers,
        Self::ObjectStorage,
        Self::VirtualMachines,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Cdn => "CDN",
            Self::Databases => "Databases",
            Self::Functions => "Functions",
            Self::Kubernetes => "Kubernetes",
            Self::LoadBalancers => "Load balancers",
            Self::ObjectStorage => "Object storage",
            Self::VirtualMachines => "Virtual machines",
        }
    }
    pub fn tag(self) -> &'static str {
        match self {
            Self::Cdn => "Cdn",
            Self::Databases => "Database",
            Self::Functions => "Function",
            Self::Kubernetes => "Kubernetes",
            Self::LoadBalancers => "LoadBalancer",
            Self::ObjectStorage => "ObjectStore",
            Self::VirtualMachines => "Vm",
        }
    }
    pub fn icon(self) -> IconName {
        match self {
            Self::Cdn => IconName::Globe,
            Self::Databases => IconName::Database,
            Self::Functions => IconName::Code,
            Self::Kubernetes => IconName::Container,
            Self::LoadBalancers => IconName::Workflow,
            Self::ObjectStorage => IconName::HardDrive,
            Self::VirtualMachines => IconName::Server,
        }
    }
    pub fn contains_field(self, id: &str) -> bool {
        if id == format!("unlock:{}", self.tag()) || id == format!("replicas:{}", self.tag()) {
            return true;
        }
        let prefix = match self {
            Self::Cdn => "service:cdn:",
            Self::Databases => "service:db:",
            Self::Functions => "service:functions:",
            Self::Kubernetes => "service:k8s:",
            Self::LoadBalancers => "service:lb:",
            Self::VirtualMachines => "service:vms:",
            Self::ObjectStorage => return false,
        };
        id.starts_with(prefix)
    }
    pub fn record_id(self) -> String {
        format!("service:{}", self.tag())
    }
}

impl Manager {
    pub(in crate::presentation) fn savegame_sidebar(&self, cx: &Context<Self>) -> Div {
        if self.loaded.is_none() || self.selected_save.is_none() {
            return self.library_panel(cx);
        }
        use save::analysis::Area;
        let ui = self.ui;
        let mut services = SidebarGroup::new("editor-services", "Services");
        for service in Service::ALL {
            services = services.item(self.editor_nav_item(
                Section::Service(service),
                service.label(),
                service.icon(),
                cx,
            ));
        }
        let general = SidebarItem::new("editor-general", "General")
            .icon_path("settings.svg")
            .selected(self.editor.section == Section::General)
            .on_click(cx.listener(|this, _, window, cx| {
                this.editor_navigate(Section::General, window, cx)
            }));
        let sidebar = Sidebar::new(
            "snapshot-editor-sidebar",
            &self.scrolls[scrollbars::Area::SettingsNav as usize],
        )
        .header(self.editor_sidebar_header())
        .toolbar(
            ui.button(
                "choose-another-snapshot",
                "‹  Choose another snapshot",
                false,
                !self.is_busy(),
            )
            .w_full()
            .debug_selector(|| "choose-another-snapshot".into())
            .on_click(cx.listener(|this, _, _, cx| this.choose_another_snapshot(cx))),
        )
        .group(
            SidebarGroup::new("editor-snapshot", "Snapshot")
                .item(general)
                .item(self.editor_nav_item(
                    Section::Beta(Area::Overview),
                    "Overview",
                    IconName::DashboardSquare01,
                    cx,
                ))
                .item(self.editor_nav_item(Section::Mods, "Mods", IconName::Package, cx)),
        )
        .group(services)
        .group(
            SidebarGroup::new("editor-infrastructure", "Infrastructure")
                .item(self.editor_nav_item(
                    Section::Beta(Area::Hardware),
                    "Hardware & parts",
                    IconName::Server,
                    cx,
                ))
                .item(self.editor_nav_item(
                    Section::Beta(Area::Network),
                    "Network",
                    IconName::Network,
                    cx,
                )),
        )
        .group(
            SidebarGroup::new("editor-business", "Business")
                .item(self.editor_nav_item(
                    Section::Beta(Area::Customers),
                    "Customers",
                    IconName::Users,
                    cx,
                ))
                .item(self.editor_nav_item(
                    Section::Beta(Area::Workloads),
                    "Workloads",
                    IconName::Container,
                    cx,
                )),
        )
        .group(
            SidebarGroup::new("editor-diagnostics", "Diagnostics").item(self.editor_nav_item(
                Section::Beta(Area::Diagnostics),
                "Snapshot diagnostics",
                IconName::Gauge,
                cx,
            )),
        );
        div()
            .w(px(layout::SIDEBAR_WIDTH))
            .h_full()
            .min_h_0()
            .flex_none()
            .child(sidebar)
    }
    fn editor_nav_item(
        &self,
        section: Section,
        label: &'static str,
        icon: IconName,
        cx: &Context<Self>,
    ) -> SidebarItem {
        let mut item = SidebarItem::new(SharedString::from(format!("editor-nav-{label}")), label)
            .icon(icon)
            .selected(
                self.editor
                    .beta
                    .detail
                    .and_then(|index| self.editor.beta.analysis.records.get(index))
                    .map_or(self.editor.section, |record| Section::Beta(record.area))
                    == section,
            )
            .on_click(
                cx.listener(move |this, _, window, cx| this.editor_navigate(section, window, cx)),
            );
        let count = match section {
            Section::Mods => self.loaded.as_ref().map(|saved| {
                saved.active.len().saturating_sub(self.removals.len()) + self.additions.len()
            }),
            Section::Beta(save::analysis::Area::Hardware) => Some(
                self.editor
                    .beta
                    .analysis
                    .records
                    .iter()
                    .filter(|record| super::super::inventory_ui::is_device(record))
                    .count(),
            ),
            Section::Beta(save::analysis::Area::Network) => Some(
                self.editor
                    .beta
                    .analysis
                    .records
                    .iter()
                    .filter(|record| record.area == save::analysis::Area::Network)
                    .count(),
            ),
            Section::Beta(save::analysis::Area::Workloads) => self
                .editor
                .beta
                .analysis
                .counts
                .get("Workload rows")
                .copied(),
            Section::Beta(save::analysis::Area::Customers) => {
                self.editor.beta.analysis.counts.get("Customer").copied()
            }
            _ => None,
        };
        let beta = matches!(section, Section::Beta(_) | Section::Service(_));
        if let Some(count) = count {
            item = item.badge(self.ui.badge(count.to_string(), false));
        }
        if beta {
            item = item.badge(
                self.ui
                    .badge("BETA", false)
                    .variant(noryx_ui::BadgeVariant::Primary),
            );
        }
        item
    }
    pub(in crate::presentation) fn editor_navigate(
        &mut self,
        section: Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy() {
            return;
        }
        if self.editor.section == section {
            if self.editor.beta.detail.is_some() {
                self.editor.beta.clear_detail();
                self.select.dismiss = true;
                self.focus.focus(window);
                cx.notify();
            }
            return;
        }
        self.editor.beta.clear_detail();
        self.editor.section = section;
        self.select.dismiss = true;
        self.editor
            .beta
            .query
            .update(cx, |input, cx| input.set_value("", cx));
        self.focus.focus(window);
        self.scroll_to_start(scrollbars::Area::Settings);
        cx.notify();
    }
    fn editor_sidebar_header(&self) -> Div {
        let entry = self
            .discovery
            .saves
            .iter()
            .find(|entry| Some(&entry.path) == self.selected_save.as_ref());
        self.ui
            .island()
            .p_4()
            .child(
                self.ui
                    .label(self.editor.original_title.clone(), TEXT, FONT_BODY)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                self.ui
                    .meta(
                        entry
                            .map(|entry| {
                                format!(
                                    "{} · {} · Day {}",
                                    entry.thread_name,
                                    entry.site,
                                    entry.day.unwrap_or(1)
                                )
                            })
                            .unwrap_or_else(|| "SELECTED SNAPSHOT".into()),
                    )
                    .mt_2(),
            )
            .child(
                self.ui
                    .meta(self.save_date_label(entry.map(|entry| entry.modified_secs)))
                    .mt_2(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::Service;
    use crate::save;
    #[test]
    fn every_service_field_has_exactly_one_page() {
        let saved = save::decode(save::analysis::tests::fixture()).unwrap();
        let analysis = save::analysis::Analysis::read(&saved);
        for field in analysis
            .fields
            .iter()
            .filter(|field| field.area == save::analysis::Area::Services)
        {
            assert_eq!(
                Service::ALL
                    .iter()
                    .filter(|service| service.contains_field(&field.id))
                    .count(),
                1,
                "{}",
                field.id
            );
        }
        for service in Service::ALL {
            assert!(service.contains_field(&format!("unlock:{}", service.tag())));
            assert!(service.contains_field(&format!("replicas:{}", service.tag())));
            assert!(!service.contains_field("business:auto-growth"));
        }
    }
}
