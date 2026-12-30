//! Local rack layouts contain only source identities, slot numbers and labels.
//! No game paths, images, executable data or mod settings are persisted.
use crate::explorer::{Model, Package};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const SIZES: [u8; 4] = [4, 12, 24, 42];
#[derive(Clone, Copy)]
pub struct Preset {
    pub title: &'static str,
    pub size: u8,
    pub id: &'static str,
}
pub const PRESETS: [Preset; 5] = [
    Preset {
        title: "Campus · Uplink",
        size: 42,
        id: "mpo_plate_tray_1u6",
    },
    Preset {
        title: "Campus · Gateway",
        size: 12,
        id: "mpo_plate_tray_1u6",
    },
    Preset {
        title: "Small DC · Uplink",
        size: 42,
        id: "edd-4x25g-1u",
    },
    Preset {
        title: "Garage · Wall",
        size: 4,
        id: "edd-1x1g-1u",
    },
    Preset {
        title: "Basement · Wall",
        size: 4,
        id: "edd-2x1g-1u",
    },
];
const LIMIT: u64 = 32 << 20;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub name: String,
    pub folders: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parents: Vec<Option<usize>>,
}
fn initial_projects() -> Vec<Project> {
    vec![Project {
        name: "My designs".into(),
        folders: Vec::new(),
        parents: vec![],
    }]
}
fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 64 && !name.chars().any(char::is_control)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub source: String,
    pub workshop: Option<u64>,
    pub version: String,
    pub id: String,
    pub name: String,
    pub kind: String,
    pub height: u8,
    #[serde(default)]
    pub cassettes: u8,
}

impl Item {
    pub fn from(p: &Package, m: &Model) -> Option<Self> {
        let kind = m.category;
        if !matches!(
            kind,
            "Server"
                | "Switch"
                | "Appliance"
                | "Gateway"
                | "Patch panel"
                | "Cable manager"
                | "Blanking panel"
                | "EDD"
                | "Rack"
        ) {
            return None;
        }
        let height = m.units?;
        if height == 0 || height > 48 || (kind == "Rack" && !SIZES.contains(&height)) {
            return None;
        }
        let manifest = &p.pack.manifest;
        Some(Self {
            source: manifest.id.clone(),
            workshop: p.workshop,
            version: if p.vanilla {
                String::new()
            } else {
                manifest.version.clone()
            },
            id: m.id.clone(),
            name: m.name.clone(),
            kind: kind.to_owned(),
            height,
            cassettes: 0,
        })
    }
    pub fn tray(&self) -> bool {
        self.source == "Vanilla"
            && self.kind == "Patch panel"
            && self.id == "mpo_tray_1u6"
            && self.height == 1
    }
    pub fn ordered(&self) -> Self {
        let mut item = self.clone();
        if self.tray() {
            item.cassettes = item.cassettes.max(1);
        }
        item
    }
    pub fn active_ports(&self) -> String {
        let pairs = (0..5)
            .filter(|i| self.cassettes & (1 << i) != 0)
            .map(|i| format!("{}–{}", 2 * i + 1, 2 * i + 2))
            .collect::<Vec<_>>();
        if pairs.is_empty() {
            "No active MPO ports".into()
        } else {
            format!("Active MPO ports   ·   {}", pairs.join(", "))
        }
    }
    pub fn ports(&self) -> String {
        let n = self.cassettes.count_ones();
        format!("{} / 10 MPO   ·   {} LC duplex", n * 2, n * 8)
    }
    pub fn origin(&self) -> String {
        if self.source == "Vanilla" {
            return "Vanilla".into();
        }
        let location = self
            .workshop
            .map_or_else(|| "Local".into(), |id| format!("Workshop #{id}"));
        format!("{location} · {} {}", self.source, self.version)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub start: u8,
    pub item: Item,
    #[serde(default)]
    pub fixed: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub local_name: String,
}
impl Placement {
    pub fn label(&self) -> &str {
        if self.local_name.is_empty() {
            &self.item.name
        } else {
            &self.local_name
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Design {
    #[serde(default)]
    pub project: usize,
    #[serde(default)]
    pub group: Option<usize>,
    pub name: String,
    pub size: u8,
    pub devices: Vec<Placement>,
}
impl Design {
    pub fn empty(number: usize) -> Self {
        Self {
            project: 0,
            group: None,
            name: format!("Rack {number:02}"),
            size: 42,
            devices: Vec::new(),
        }
    }
    pub fn used(&self) -> u8 {
        self.devices.iter().map(|d| d.item.height).sum()
    }
    // The pointer is normally at the top. Only shift upward within the same gap.
    pub fn target(&self, u: u8, height: u8, old: Option<u8>) -> Option<u8> {
        if height == 0 || height > self.size || u == 0 || u > self.size {
            return None;
        }
        (u.saturating_sub(height - 1).max(1)..=u.min(self.size + 1 - height)).find(|&start| {
            self.devices.iter().all(|d| {
                (Some(d.start) == old && !d.fixed)
                    || d.start >= start + height
                    || start >= d.start + d.item.height
            })
        })
    }
    pub fn place(&mut self, start: u8, item: Item, old: Option<u8>) -> Result<()> {
        ensure!(
            start > 0
                && item.height > 0
                && item.height <= 48
                && u16::from(start) + u16::from(item.height) <= u16::from(self.size) + 1,
            "Not enough space above U{start}"
        );
        ensure!(
            item.cassettes == 0 || (item.tray() && item.cassettes < 32),
            "Invalid cassette selection"
        );
        ensure!(item.kind != "Rack", "A rack cannot occupy a slot");
        ensure!(
            self.devices.iter().all(|d| Some(d.start) == old
                || d.start >= start + item.height
                || start >= d.start + d.item.height),
            "These units are occupied"
        );
        let local_name = if let Some(from) = old {
            let i = self
                .devices
                .iter()
                .position(|d| !d.fixed && d.start == from && d.item == item)
                .context("Select the device again")?;
            self.devices.remove(i).local_name
        } else {
            String::new()
        };
        self.devices.push(Placement {
            local_name,
            start,
            item,
            fixed: false,
        });
        self.devices.sort_by_key(|d| d.start);
        Ok(())
    }
    pub fn rename_device(&mut self, u: u8, name: &str) -> Result<()> {
        let name = name.trim();
        ensure!(
            name.is_empty() || valid_name(name),
            "Local names can contain up to 64 printable characters."
        );
        let device = self
            .devices
            .iter_mut()
            .find(|p| p.start == u)
            .context("Select the device again")?;
        device.local_name = name.to_owned();
        Ok(())
    }
    fn editable(&mut self, u: u8) -> Result<&mut Placement> {
        self.devices
            .iter_mut()
            .find(|p| p.start == u && !p.fixed)
            .context("This preset device is fixed")
    }
    pub fn remove(&mut self, u: u8) -> Result<()> {
        self.editable(u)?;
        self.devices.retain(|d| d.start != u);
        Ok(())
    }
    pub fn configure(&mut self, u: u8, mask: u8) -> Result<()> {
        let item = &mut self.editable(u)?.item;
        ensure!(
            item.tray() && mask < 32,
            "Invalid MPO-T6 cassette selection"
        );
        item.cassettes = mask;
        Ok(())
    }
    pub fn resize(&mut self, size: u8) -> Result<()> {
        ensure!(
            !self.devices.iter().any(|d| d.fixed),
            "Preset rack height is fixed"
        );
        ensure!(
            SIZES.contains(&size)
                && self
                    .devices
                    .iter()
                    .all(|d| d.start + d.item.height <= size + 1),
            "Move the upper devices before reducing the rack height"
        );
        self.size = size;
        Ok(())
    }
    pub fn at(&self, u: u8) -> Option<&Placement> {
        self.devices
            .iter()
            .find(|d| u >= d.start && u < d.start + d.item.height)
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Book {
    format: u8,
    #[serde(default = "initial_projects")]
    pub projects: Vec<Project>,
    pub plans: Vec<Design>,
    pub active: usize,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            format: 1,
            projects: initial_projects(),
            plans: vec![Design::empty(1)],
            active: 0,
        }
    }
}
impl Book {
    pub fn project(&self) -> &Project {
        &self.projects[self.current().project]
    }
    pub fn new_group(&mut self, project: usize, parent: Option<usize>, name: String) -> Result<()> {
        ensure!(valid_name(&name), "Enter a folder name (1–64 characters).");
        let project = self.projects.get_mut(project).context("Unknown project")?;
        ensure!(
            parent.is_none_or(|i| i < project.folders.len()),
            "Unknown folder"
        );
        project.parents.resize(project.folders.len(), None);
        ensure!(
            !project
                .folders
                .iter()
                .enumerate()
                .any(|(i, f)| project.parents[i] == parent && f.eq_ignore_ascii_case(&name)),
            "This folder already exists."
        );
        project.folders.push(name);
        project.parents.push(parent);
        Ok(())
    }
    pub fn new_project(&mut self, name: String) -> Result<()> {
        ensure!(valid_name(&name), "Enter a project name (1–64 characters).");
        ensure!(
            !self
                .projects
                .iter()
                .any(|p| p.name.eq_ignore_ascii_case(&name)),
            "This project already exists."
        );
        self.projects.push(Project {
            name,
            folders: Vec::new(),
            parents: vec![],
        });
        Ok(())
    }
    pub fn add_design(&mut self, project: usize, group: Option<usize>) {
        let taken = self
            .plans
            .iter()
            .filter(|d| d.project == project)
            .map(|d| d.name.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let number = (1..=taken.len() + 1)
            .find(|n| !taken.contains(format!("Rack {n:02}").as_str()))
            .unwrap_or(1);
        self.active = self.plans.len();
        self.plans.push(Design {
            project,
            group,
            ..Design::empty(number)
        });
    }
    pub fn delete_current(&mut self) {
        let project = self.current().project;
        self.plans.remove(self.active);
        if let Some(i) = self.plans.iter().position(|d| d.project == project) {
            self.active = i;
        } else {
            self.active = self.plans.len();
            self.plans.push(Design {
                project,
                ..Design::empty(1)
            });
        }
    }
    pub fn preset(
        &mut self,
        project: usize,
        group: Option<usize>,
        preset: Preset,
        item: Item,
    ) -> Result<()> {
        ensure!(SIZES.contains(&preset.size), "Invalid preset");
        ensure!(
            item.id == preset.id && item.source == "Vanilla" && item.height == 1,
            "Missing preset hardware"
        );
        let mut d = Design::empty(self.plans.len() + 1);
        d.project = project;
        d.group = group;
        d.size = preset.size;
        d.name = preset.title.to_owned();
        d.place(preset.size, item, None)?;
        d.devices[0].fixed = true;
        self.active = self.plans.len();
        self.plans.push(d);
        Ok(())
    }
    pub fn current(&self) -> &Design {
        &self.plans[self.active]
    }
    pub fn edit(&mut self) -> &mut Design {
        &mut self.plans[self.active]
    }
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.format == 1
                && self.active < self.plans.len()
                && self.projects.iter().all(|p| valid_name(&p.name)
                    && p.parents.len() <= p.folders.len()
                    && p.parents
                        .iter()
                        .enumerate()
                        .all(|(i, parent)| parent.is_none_or(|j| j < i))
                    && p.folders.iter().all(|f| valid_name(f))),
            "Unknown or invalid design library"
        );
        for d in &self.plans {
            ensure!(
                valid_name(&d.name)
                    && d.devices.len() <= 48
                    && self
                        .projects
                        .get(d.project)
                        .is_some_and(|p| d.group.is_none_or(|i| i < p.folders.len())),
                "Invalid rack"
            );
            let mut checked = Design::empty(1);
            // Keep older 48U layouts intact until the owner resizes them.
            ensure!(
                SIZES.contains(&d.size) || d.size == 48,
                "Unknown rack height"
            );
            checked.size = d.size;
            for device in &d.devices {
                ensure!(
                    device.local_name.is_empty() || valid_name(&device.local_name),
                    "Invalid local name"
                );
                let item = &device.item;
                for s in [
                    &item.id,
                    &item.source,
                    &item.name,
                    &item.version,
                    &item.kind,
                ] {
                    ensure!(
                        s.len() <= 512 && !s.chars().any(char::is_control),
                        "Invalid component identity"
                    );
                }
                if device.fixed {
                    ensure!(
                        device.start == d.size
                            && item.source == "Vanilla"
                            && item.height == 1
                            && PRESETS.iter().any(|p| p.id == item.id && p.size == d.size),
                        "Invalid fixed component"
                    );
                }
                checked.place(device.start, item.clone(), None)?;
            }
        }
        Ok(())
    }
    pub fn load(path: &Path) -> Result<Self> {
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let book: Self = serde_json::from_slice(&crate::save::bounded_read(path, LIMIT)?)?;
        book.validate()?;
        Ok(book)
    }
    // All designer windows commit synchronously on the GPUI thread. Merge
    // just the edited rack into the latest library, then recheck before replacement.
    pub fn commit_edit(&mut self, path: &Path, base: &Self) -> Result<()> {
        self.validate()?;
        let latest = Self::load(path)?;
        let mut merged = latest.clone();
        let i = self.active;
        merged.active = base.active;
        if merged == *base {
            return self.store(path, &latest);
        }
        let mut expected = base.clone();
        expected.active = i;
        let old = base
            .plans
            .get(i)
            .context("Library changed. Reopen Projects before adding a rack.")?;
        expected.plans[i] = self.current().clone();
        ensure!(
            *self == expected
                && latest.plans.len() >= base.plans.len()
                && latest.plans.get(i) == Some(old)
                && latest.projects.get(old.project).is_some_and(|p| base
                    .projects
                    .get(old.project)
                    .is_some_and(|b| b.name == p.name)),
            "Another window changed this rack or its folder. Your edits are still open. Reopen the rack before replacing its saved version."
        );
        merged.active = i;
        merged.plans[i] = self.current().clone();
        merged.store(path, &latest)?;
        *self = merged;
        Ok(())
    }
    pub fn store(&self, path: &Path, previous: &Self) -> Result<()> {
        use std::io::Write;
        self.validate()?;
        let data = serde_json::to_vec(self)?;
        ensure!(data.len() <= LIMIT as usize, "Design library too large");
        let parent = path.parent().context("Missing design folder")?;
        std::fs::create_dir_all(parent)?;
        crate::save::regular_path(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(&data)?;
        file.as_file().sync_all()?;
        ensure!(
            Self::load(path)? == *previous,
            "Another window changed the designs. Reopen Tools before editing."
        );
        file.persist(path)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concurrent_rack_saves_preserve_other_edits() -> Result<()> {
        let temp = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let path = temp.path().join("plans.json");
        let mut base = Book::default();
        base.add_design(0, None);
        base.store(&path, &Book::default())?;
        let mut a = base.clone();
        a.active = 0;
        let mut b = base.clone();
        let mut conflict = b.clone();
        a.edit().name = "East".into();
        b.edit().name = "West".into();
        a.commit_edit(&path, &base)?;
        b.commit_edit(&path, &base)?;
        conflict.edit().name = "Lost change".into();
        assert!(conflict.commit_edit(&path, &base).is_err());
        let final_book = Book::load(&path)?;
        assert_eq!(final_book.plans[0].name, "East");
        assert_eq!(final_book.plans[1].name, "West");
        Ok(())
    }
    fn item(h: u8) -> Item {
        Item {
            source: "Vanilla".into(),
            workshop: None,
            version: String::new(),
            id: "x".into(),
            name: "Unit".into(),
            kind: "Server".into(),
            height: h,
            cassettes: 0,
        }
    }
    #[test]
    fn fixed_panel_and_cassettes_survive_reload() -> Result<()> {
        let mut book = Book::default();
        let mut panel = item(1);
        panel.kind = "Patch panel".into();
        panel.id = PRESETS[0].id.into();
        book.preset(0, None, PRESETS[0], panel.clone())?;
        let d = book.edit();
        assert!(d.remove(42).is_err());
        assert!(d.resize(48).is_err());
        assert!(d.place(41, panel.clone(), Some(42)).is_err());
        assert!(d.place(42, panel.clone(), None).is_err());
        panel.id = "mpo_tray_1u6".into();
        d.place(41, panel, None)?;
        d.configure(41, 0b10001)?;
        assert!(d.configure(41, 32).is_err());
        assert_eq!(
            d.at(41).unwrap().item.ports(),
            "4 / 10 MPO   ·   16 LC duplex"
        );
        let path = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let file = path.path().join("test.json");
        book.store(&file, &Book::default())?;
        let loaded = Book::load(&file)?;
        assert!(loaded == book);
        assert!(loaded.current().at(42).unwrap().fixed);
        Ok(())
    }
    #[test]
    fn names_stay_with_placements_not_products() -> Result<()> {
        let mut d = Design::empty(1);
        d.place(1, item(2), None)?;
        d.place(3, item(2), None)?;
        d.rename_device(1, "  Web 01 ")?;
        assert!(d.rename_device(1, &"a".repeat(65)).is_err());
        assert!(d.rename_device(1, "abc\ndef").is_err());
        d.place(5, item(2), Some(1))?;
        assert_eq!(d.at(6).unwrap().label(), "Web 01");
        assert_eq!(d.at(6).unwrap().item, item(2));
        assert_eq!(d.at(3).unwrap().label(), "Unit");
        d.rename_device(5, "")?;
        assert_eq!(d.at(5).unwrap().label(), "Unit");
        Ok(())
    }
    #[test]
    fn previous_designs_load_without_new_fields() -> Result<()> {
        let mut book = Book::default();
        assert!(book.edit().resize(48).is_err());
        book.edit().size = 48;
        book.edit().place(48, item(1), None)?;
        let mut json = serde_json::to_value(&book)?;
        json.as_object_mut().unwrap().remove("projects");
        json["plans"][0].as_object_mut().unwrap().remove("project");
        json["plans"][0].as_object_mut().unwrap().remove("group");
        let placement = &mut json["plans"][0]["devices"][0];
        placement.as_object_mut().unwrap().remove("fixed");
        placement["item"]
            .as_object_mut()
            .unwrap()
            .remove("cassettes");
        let mut loaded: Book = serde_json::from_value(json)?;
        loaded.validate()?;
        assert!(loaded.edit().resize(42).is_err());
        assert_eq!(loaded.current().size, 48);
        Ok(())
    }
    #[test]
    fn top_anchor_fits_gap_from_every_unit() -> Result<()> {
        let mut d = Design::empty(1);
        assert_eq!(d.target(40, 4, None), Some(37));
        d.place(1, item(20), None)?;
        d.place(25, item(18), None)?;
        for u in 21..=24 {
            assert_eq!(d.target(u, 4, None), Some(21));
        }
        assert_eq!(d.target(20, 4, None), None);
        assert_eq!(d.target(22, 5, None), None);
        assert_eq!(d.target(24, 5, Some(1)), Some(20));
        Ok(())
    }
    #[test]
    fn folders_stay_in_project_and_grow_past_old_limit() -> Result<()> {
        let mut b = Book::default();
        b.new_project("Campus".into())?;
        b.new_group(1, None, "Core".into())?;
        b.new_group(1, Some(0), "Nested".into())?;
        assert!(b.new_group(1, Some(2), "Invalid".into()).is_err());
        for _ in 0..50 {
            b.add_design(1, Some(0));
        }
        b.validate()?;
        b.active = 0;
        b.delete_current();
        assert_eq!(b.current().project, 0);
        b.edit().group = Some(0);
        assert!(b.validate().is_err());
        Ok(())
    }
    #[test]
    fn move_is_atomic_and_uses_bottom_unit() -> Result<()> {
        let mut d = Design::empty(1);
        d.place(40, item(3), None)?;
        d.place(36, item(2), None)?;
        let prev = d.clone();
        assert!(d.place(41, item(3), Some(40)).is_err());
        assert!(d.place(37, item(3), Some(40)).is_err());
        assert!(d.resize(24).is_err());
        assert_eq!(d, prev);
        d.place(39, item(3), Some(40))?;
        assert_eq!(d.at(41).unwrap().start, 39);
        assert!(d.at(42).is_none());
        assert_eq!(d.used(), 5);
        Ok(())
    }
    #[test]
    fn save_multiple_designs_without_overwriting_corrupt_data() -> Result<()> {
        let dir = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let path = dir.path().join("plans.json");
        let old = Book::default();
        let mut book = old.clone();
        book.plans.push(Design::empty(2));
        book.active = 1;
        book.edit().place(1, item(4), None)?;
        book.store(&path, &old)?;
        assert!(Book::load(&path)? == book);
        assert!(old.store(&path, &old).is_err());
        std::fs::write(&path, b"broken")?;
        assert!(book.store(&path, &book).is_err());
        assert_eq!(std::fs::read(path)?, b"broken");
        Ok(())
    }
}
