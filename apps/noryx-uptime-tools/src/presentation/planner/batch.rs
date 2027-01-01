//! Rack-only groups, reusable templates and built-in NORYX finishes.
use super::data::{Book, Design, Item, Placement, valid_name};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Family {
    pub name: String,
    pub items: Vec<Item>,
}
#[derive(Default)]
pub(super) struct State {
    pub picked: BTreeSet<u8>,
    pub prompt: Option<super::view::Prompt>,
    pub dialog: Option<Dialog>,
    pub styles_open: bool,
    pub filters: super::CatalogFilters,
    pub template: Option<usize>,
}
#[derive(Clone, Copy)]
pub(super) enum Dialog {
    NameTemplate,
    Replace,
}

impl Item {
    // Catalog families are explicit by product type, height and pack. Keep
    // unfamiliar SKUs separate even if their display name looks identical.
    pub(super) fn style(&self) -> Option<(&str, &'static str)> {
        let (base, suffix) = self.id.split_once("u-").unwrap_or((&self.id, ""));
        let family = if suffix.is_empty() {
            self.id.strip_suffix('u')?
        } else {
            base
        };
        let (shape, units) = family.rsplit_once('-')?;
        match (units, self.height) {
            ("1", 1) | ("2", 2) => (),
            // The existing 3U SKU uses BP_Blank_2U. Never override the game's slot count.
            ("3", 2 | 3) | ("4", 4) if shape == "nx-blank" => (),
            _ => return None,
        }
        let blank = shape == "nx-blank";
        if self.kind
            != if blank {
                "Blanking panel"
            } else {
                "Cable manager"
            }
        {
            return None;
        }
        let finish = match (self.source.as_str(), shape, suffix) {
            ("com.noryx.ai", "nx-blank" | "nx-guide", "gold") if self.height != 3 => "AURUM Gold",
            ("com.noryx.ai", "nx-blank", "charcoal") if self.height <= 2 => "Rack Charcoal",
            (
                "com.noryx.rack.utilities",
                "nx-finger" | "nx-ring" | "nx-blank",
                name @ ("default" | "networking" | "arm" | "ion-light" | "ion-dark" | "champagne"),
            ) => match name {
                "default" => "Default",
                "networking" => "Networking",
                "arm" => "ARM",
                "ion-light" => "ION Light",
                "ion-dark" => "ION Dark",
                "champagne" => "Champagne",
                _ => return None,
            },
            ("com.noryx.rack.utilities", "nx-guide" | "nx-guide-open" | "nx-blank", name) => {
                match name {
                    "" => "Lime",
                    "cyan" => "Cyan",
                    "violet" => "Violet",
                    "ice" => "Ice",
                    "pink" => "Pink",
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some((family, finish))
    }
    pub(super) fn swatch(&self) -> Option<u32> {
        // Use the body finish for rings and fingers and the accent for guides and plates.
        Some(match self.style()?.1 {
            "Default" => 0x656469,
            "Networking" => 0x84898f,
            "ARM" => 0xb7bbbf,
            "ION Light" => 0xd6dcdb,
            "ION Dark" => 0x2a2a2e,
            "Champagne" => 0xd3c7a7,
            "AURUM Gold" => 0xdfc385,
            "Rack Charcoal" => 0x333438,
            "Cyan" => 0x08d3e7,
            "Lime" => 0xa1fb1a,
            "Violet" => 0x816ffa,
            "Pink" => 0xff1b92,
            "Ice" => 0x449dc3,
            _ => return None,
        })
    }

    pub(super) fn catalog_name(&self) -> String {
        let Some(key) = self.family() else {
            return self.name.clone();
        };
        if key == "nx-blank-3" && self.height == 2 {
            return "NORYX Blank Plate 3U (2U mount)".into();
        }
        let name = match key.rsplit_once('-').map(|(shape, _)| shape) {
            Some("nx-blank") => "Blank Plate",
            Some("nx-guide") => "Closed Cable Guide",
            Some("nx-guide-open") => "D-Panel",
            Some("nx-ring") => "D-Ring",
            Some("nx-finger") => "Finger Guide",
            _ => return self.name.clone(),
        };
        format!("NORYX {name} {}U", self.height)
    }
    pub(super) fn family(&self) -> Option<&str> {
        self.style().map(|(family, _)| family)
    }

    pub(super) fn sku(&self) -> Self {
        Self {
            cassettes: 0,
            ..self.clone()
        }
    }
}

impl Book {
    // Retain legacy user-defined groups on disk for older builds. They no
    // longer control catalog identity or which products can change finish.
    pub(super) fn validate_families(&self) -> Result<()> {
        let mut used = BTreeSet::new();
        for f in &self.families {
            ensure!(
                valid_name(&f.name) && (2..=512).contains(&f.items.len()),
                "Choose two or more variants and a name."
            );
            let first = &f.items[0];
            for item in &f.items {
                item.validate_identity()?;
                ensure!(
                    item.cassettes == 0
                        && item.height == first.height
                        && item.kind == first.kind
                        && used.insert(item),
                    "Variants must have the same type and height and belong to just one family."
                );
            }
        }
        Ok(())
    }
    pub(super) fn save_template(&mut self, starts: &BTreeSet<u8>, name: String) -> Result<()> {
        ensure!(
            valid_name(&name)
                && !self
                    .templates
                    .iter()
                    .any(|d| d.name.eq_ignore_ascii_case(&name)),
            "Enter a unique template name (1–64 characters)."
        );
        let d = self.current();
        let mut template = Design::empty(1);
        template.name = name;
        template.size = 48;
        let first = *starts.first().context("Select devices first")?;
        for &u in starts {
            let mut slot = d
                .at(u)
                .filter(|p| p.start == u && !p.fixed)
                .context("Choose movable devices")?
                .clone();
            slot.start = u - first + 1;
            slot.link = 0;
            template.devices.push(slot);
        }
        self.templates.push(template);
        Ok(())
    }
}
impl Design {
    pub(super) fn members(&self, u: u8) -> BTreeSet<u8> {
        let Some(p) = self.at(u) else {
            return BTreeSet::new();
        };
        self.devices
            .iter()
            .filter(|v| v.start == p.start || (p.link != 0 && v.link == p.link))
            .map(|v| v.start)
            .collect()
    }
    fn free_link(&self) -> Result<u8> {
        (1..=48)
            .find(|n| !self.devices.iter().any(|d| d.link == *n))
            .context("No group available")
    }
    pub(super) fn group_devices(&mut self, starts: &BTreeSet<u8>, join: bool) -> Result<()> {
        ensure!(starts.len() >= 2, "Choose at least two devices.");
        for &u in starts {
            ensure!(
                self.at(u).is_some_and(|p| p.start == u && !p.fixed)
                    && self.members(u).is_subset(starts),
                "Select the complete group. Fixed devices cannot be grouped."
            );
        }
        let link = if join { self.free_link()? } else { 0 };
        for p in &mut self.devices {
            if starts.contains(&p.start) {
                p.link = link;
            }
        }
        Ok(())
    }
    pub(super) fn fits_group(&self, link: u8, from: u8, to: u8) -> bool {
        self.devices.iter().filter(|p| p.link == link).all(|p| {
            let lo = i16::from(p.start) + i16::from(to) - i16::from(from);
            let end = lo + i16::from(p.item.height);
            !p.fixed
                && lo >= 1
                && end <= i16::from(self.size) + 1
                && self.devices.iter().all(|other| {
                    other.link == link
                        || i16::from(other.start) >= end
                        || i16::from(other.start + other.item.height) <= lo
                })
        })
    }
    pub(super) fn shift_group(&mut self, link: u8, from: u8, to: u8) -> Result<()> {
        ensure!(
            link != 0 && self.fits_group(link, from, to),
            "The group would overlap hardware or extend outside the rack."
        );
        for p in self.devices.iter_mut().filter(|p| p.link == link) {
            p.start = (i16::from(p.start) + i16::from(to) - i16::from(from)) as u8;
        }
        self.devices.sort_by_key(|p| p.start);
        Ok(())
    }
    pub(super) fn replace(&mut self, starts: &BTreeSet<u8>, replacement: &Item) -> Result<()> {
        ensure!(!starts.is_empty(), "Choose devices first.");
        for &u in starts {
            ensure!(
                self.at(u).is_some_and(|p| p.start == u
                    && !p.fixed
                    && p.item.height == replacement.height),
                "All selected devices must be movable and {}U.",
                replacement.height
            );
        }
        for p in self
            .devices
            .iter_mut()
            .filter(|p| starts.contains(&p.start))
        {
            let mask = if replacement.tray() && p.item.tray() {
                p.item.cassettes
            } else {
                replacement.cassettes
            };
            p.item = Item {
                cassettes: mask,
                ..replacement.clone()
            };
        }
        Ok(())
    }
    pub(super) fn template_height(&self) -> u8 {
        self.devices
            .iter()
            .map(|p| p.start)
            .min()
            .map_or(0, |first| self.span() + 1 - first)
    }

    pub(super) fn template_summary(&self) -> String {
        let span = self.template_height();
        let count = self.devices.len();
        let noun = if count == 1 { "device" } else { "devices" };
        let mut text = format!("{count} {noun} · {span}U span");
        if span > self.used() {
            text.push_str(&format!(" · {}U occupied", self.used()));
        }
        text
    }
    pub(super) fn span(&self) -> u8 {
        self.devices
            .iter()
            .map(|p| p.start + p.item.height - 1)
            .max()
            .unwrap_or_default()
    }
    pub(super) fn template_start(&self, t: &Self, u: u8) -> Option<u8> {
        let h = t.span();
        if h == 0 || h > self.size || u == 0 || u > self.size {
            return None;
        }
        (u.saturating_sub(h - 1).max(1)..=u.min(self.size + 1 - h)).find(|&low| {
            t.devices.iter().all(|p| {
                let first = low + p.start - 1;
                (first..first + p.item.height).all(|v| self.at(v).is_none())
            })
        })
    }
    pub(super) fn insert_template(&mut self, t: &Self, u: u8) -> Result<u8> {
        let first = self
            .template_start(t, u)
            .context("No room for this template here. Its spacing must fit.")?;
        // Templates preserve spacing but only an explicit Group action links devices.
        self.devices.extend(t.devices.iter().map(|p| Placement {
            link: 0,
            start: first + p.start - 1,
            ..p.clone()
        }));
        self.devices.sort_by_key(|d| d.start);
        Ok(first)
    }
}
