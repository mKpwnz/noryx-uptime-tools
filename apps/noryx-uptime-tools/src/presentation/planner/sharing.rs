//! Portable requirements describe the source catalog. They never authorize
//! installation, script execution or a purchase.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct Requirement {
    pub id: String,
    pub version: String,
    pub workshop: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Requirements {
    pub uptime: String,
    pub mods: Vec<Requirement>,
}

#[derive(Clone, Default)]
pub(super) struct Sources {
    pub uptime: String,
    pub packages: BTreeMap<String, (Requirement, BTreeMap<String, String>)>,
}
impl Sources {
    pub fn from_catalog(catalog: &Catalog) -> Self {
        let mut sources = Self::default();
        for p in &catalog.packages {
            let m = &p.pack.manifest;
            if p.vanilla {
                sources.uptime = m.version.clone();
            } else if p.pack.blocked.is_none() {
                sources.packages.insert(
                    m.id.clone(),
                    (
                        Requirement {
                            id: m.id.clone(),
                            version: m.version.clone(),
                            workshop: p.workshop,
                        },
                        m.dependencies.clone(),
                    ),
                );
            }
        }
        sources
    }
    pub fn collect(&self, d: &data::Design) -> Requirements {
        let mut mods = BTreeSet::new();
        let mut pending: Vec<_> = d
            .devices
            .iter()
            .filter(|p| p.item.source != "Vanilla")
            .map(|p| Requirement {
                id: p.item.source.clone(),
                version: p.item.version.clone(),
                workshop: p.item.workshop,
            })
            .collect();
        while let Some(req) = pending.pop() {
            if !mods.insert(req.clone()) {
                continue;
            }
            if let Some((_, deps)) = self.packages.get(&req.id) {
                for (id, ver) in deps {
                    let dep = self
                        .packages
                        .get(id)
                        .map(|p| p.0.clone())
                        .unwrap_or_else(|| Requirement {
                            id: id.clone(),
                            version: ver.clone(),
                            workshop: None,
                        });
                    pending.push(dep);
                }
            }
        }
        Requirements {
            uptime: self.uptime.clone(),
            mods: mods.into_iter().collect(),
        }
    }
    pub fn stamp(&self, design: &mut data::Design) {
        if !self.uptime.is_empty() {
            design.requirements = Some(self.collect(design));
        }
    }
}
impl Requirements {
    pub fn validate(&self) -> Result<()> {
        let valid = |s: &str| s.len() <= 512 && !s.chars().any(char::is_control);
        anyhow::ensure!(
            valid(&self.uptime)
                && self.mods.len() <= 1024
                && self.mods.iter().all(|m| valid(&m.id) && valid(&m.version)),
            "Invalid version or mod requirements"
        );
        Ok(())
    }
}

impl Manager {
    pub(super) fn import_review(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let doc = s.importing.as_ref().unwrap();
        let (versions, mods) = doc.requirements();
        let version = if versions.is_empty() {
            "Unknown · older file".to_string()
        } else {
            versions.into_iter().collect::<Vec<_>>().join(", ")
        };
        let mut lines = div()
            .flex()
            .flex_col()
            .gap_1()
            .id("import-requirements")
            .max_h(px(260.))
            .overflow_y_scroll();
        if mods.is_empty() {
            lines = lines.child(ui.meta("Vanilla only"));
        }
        for m in mods {
            let (state, color) = match s.sources.packages.get(&m.id) {
                None => ("Missing".to_string(), 0xedaa5e),
                Some((p, _)) if p.version != m.version => {
                    (format!("Installed {}", p.version), 0xedaa5e)
                }
                Some((p, _)) if m.workshop.is_some() && p.workshop != m.workshop => {
                    ("Different source".into(), 0xedaa5e)
                }
                _ => ("Installed".to_string(), ACCENT_TEXT),
            };
            let workshop = m
                .workshop
                .map(|id| format!(" · Workshop #{id}"))
                .unwrap_or_default();
            lines = lines.child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .rounded(px(4.))
                    .bg(ui.rgb(SURFACE))
                    .p_2()
                    .child(ui.label(format!("{}  {}", m.id, m.version), TEXT, FONT_BODY))
                    .child(ui.label(format!("{state}{workshop}"), color, FONT_META)),
            );
        }
        ui.island().flex().flex_col().p_4().gap_3()
            .child(ui.label("Import design",TEXT,FONT_HEADING))
            .child(ui.label(doc.identity().0.to_owned(),TEXT,FONT_TITLE))
            .child(ui.label(format!("Uptime {version}  ·  Installed {}",if s.sources.uptime.is_empty() {"unknown"}else{&s.sources.uptime}),if version==s.sources.uptime {ACCENT_TEXT}else{0xedaa5e},FONT_BODY))
            .child(ui.label("Required mods",TEXT,FONT_TITLE))
            .child(lines)
            .child(ui.meta("Only the design is imported. Missing hardware needs a compatible installed mod before placement."))
            .child(div().flex().justify_end().gap_2()
                .child(ui.button("cancel-import","Cancel",false,true).on_click(cx.listener(|v,_,_,cx|{v.planner.importing=None;cx.notify();})))
                .child(ui.button("accept-import","Import copy",true,true).on_click(cx.listener(|v,_,_,cx|{
                    let s=&mut v.planner;
                    let (p,f)=(s.project,s.folder);
                    if let Some(doc)=s.importing.take(){
                        v.design_change(cx,move |b|doc.import(b,p,f));
                    }
                }))))
    }
}
