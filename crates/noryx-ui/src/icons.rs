//! Offline, typed icon component and searchable catalogue. Register crate::Assets once.
use gpui::{prelude::*, *};
mod aliases;
mod generated;
pub use generated::{CATEGORIES, IconName};

/// MIT notice shipped with the embedded icon artwork.
pub const LICENSE: &str = include_str!("../assets/icons/LICENSE.md");
// Preserve generated offsets and static slices while keeping the download small.
static SVG_DATA: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| {
    let packed = include_bytes!(concat!(env!("OUT_DIR"), "/icons.zlib"));
    miniz_oxide::inflate::decompress_to_vec_zlib(packed).expect("valid bundled SVG catalogue")
});
const PREFIX: &str = "noryx-icons/";

#[derive(Clone, Copy, Debug)]
pub struct IconCategory {
    pub slug: &'static str,
    pub title: &'static str,
}

pub struct IconInfo {
    pub name: IconName,
    pub slug: &'static str,
    pub identifier: &'static str,
    category_mask: u64,
    offset: usize,
    length: usize,
}
impl IconName {
    pub fn info(self) -> &'static IconInfo {
        &generated::INFO[self as usize]
    }
    /// Accepts the catalogue's kebab-case name or its typed Rust identifier.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .binary_search_by_key(&name, |icon| icon.info().slug)
            .ok()
            .map(|index| Self::ALL[index])
            .or_else(|| {
                Self::ALL
                    .iter()
                    .copied()
                    .find(|icon| icon.info().identifier == name)
            })
    }
    pub fn path(self) -> SharedString {
        format!("{PREFIX}{}.svg", self.info().slug).into()
    }
    pub fn svg(self) -> &'static [u8] {
        let info = self.info();
        &SVG_DATA[info.offset..info.offset + info.length]
    }
    pub fn categories(self) -> impl Iterator<Item = &'static IconCategory> {
        CATEGORIES
            .iter()
            .enumerate()
            .filter_map(move |(index, category)| {
                (self.info().category_mask & (1 << index) != 0).then_some(category)
            })
    }
}

/// Search names and words in any order. An unknown category returns no results.
pub fn search(query: &str, category: Option<&str>) -> impl Iterator<Item = IconName> + 'static {
    let words: Vec<String> = query
        .chars()
        .take(256)
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let uncategorized = category == Some("uncategorized");
    let mask = category.map(|slug| {
        CATEGORIES
            .iter()
            .position(|c| c.slug == slug)
            .map_or(0, |index| 1u64 << index)
    });
    IconName::ALL.iter().copied().filter(move |icon| {
        let info = icon.info();
        (if uncategorized {
            info.category_mask == 0
        } else {
            mask.is_none_or(|mask| info.category_mask & mask != 0)
        }) && words.iter().all(|word| {
            info.slug.contains(word) || info.identifier.to_ascii_lowercase().contains(word)
        })
    })
}

/// A tintable, scalable SVG element. Inherits text color unless explicitly set.
#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    size: f32,
    color: Option<Hsla>,
}
impl Icon {
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: 24.,
            color: None,
        }
    }
    /// Logical pixels, bounded to 8..256. Non-finite values retain the default.
    pub fn size(mut self, size: f32) -> Self {
        self.size = if size.is_finite() {
            size.clamp(8., 256.)
        } else {
            24.
        };
        self
    }
    pub fn control_size(self, size: crate::ControlSize) -> Self {
        self.size(size.height())
    }
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}
impl RenderOnce for Icon {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        svg()
            .path(self.name.path())
            .size(px(self.size))
            .flex_none()
            // GPUI paints an SVG only if its own style contains a color.
            .text_color(self.color.unwrap_or_else(|| window.text_style().color))
    }
}

pub(crate) fn load(path: &str) -> Option<&'static [u8]> {
    if let Ok(index) = aliases::ALIASES.binary_search_by_key(&path, |(alias, _)| *alias) {
        return Some(aliases::ALIASES[index].1.svg());
    }
    let name = path.strip_prefix(PREFIX)?.strip_suffix(".svg")?;
    let icon = IconName::from_name(name)?;
    (icon.info().slug == name).then(|| icon.svg())
}
pub(crate) fn paths(prefix: &str) -> impl Iterator<Item = SharedString> + '_ {
    IconName::ALL
        .iter()
        .map(|name| name.path())
        .chain(
            aliases::ALIASES
                .iter()
                .map(|(path, _)| SharedString::from(*path)),
        )
        .filter(move |path| path.starts_with(prefix))
}

#[cfg(feature = "catalog")]
impl crate::catalog::controls::IconNamed for IconName {
    fn path(self) -> SharedString {
        self.path()
    }
}

#[cfg(test)]
mod tests {
    use super::{CATEGORIES, IconName, search};
    use gpui::AssetSource;

    #[test]
    fn embedded_catalogue_matches_source_bytes() {
        let original = include_bytes!("../assets/icons/icons.svgpack");
        assert!(super::SVG_DATA.as_slice() == original.as_slice());
    }

    #[test]
    fn embedded_catalogue_roundtrips_and_has_valid_ranges() {
        assert!(IconName::ALL.len() > 6000);
        let mut previous = "";
        for &name in IconName::ALL {
            let info = name.info();
            assert!(info.slug > previous, "Duplicate or unsorted icon");
            assert_eq!(IconName::from_name(info.slug), Some(name));
            assert_eq!(IconName::from_name(info.identifier), Some(name));
            let bytes = name.svg();
            assert!(bytes.starts_with(b"<svg ") && bytes.ends_with(b"</svg>\n"));
            assert_eq!(
                crate::Assets.load(&name.path()).unwrap().unwrap().as_ref(),
                bytes
            );
            previous = info.slug;
        }
        assert!(IconName::from_name("../home").is_none());
        assert!(
            crate::Assets
                .load("noryx-icons/../home.svg")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn every_compatibility_icon_path_uses_internal_svg_bytes() {
        for (path, name) in super::aliases::ALIASES {
            assert_eq!(
                crate::Assets.load(path).unwrap().unwrap().as_ref(),
                name.svg(),
                "{path}"
            );
        }
        assert!(
            crate::Assets
                .load("icons/unmapped-foreign-icon.svg")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn official_categories_cover_the_pinned_free_package() {
        assert_eq!(CATEGORIES.len(), 59);
        for category in CATEGORIES {
            assert!(
                search("", Some(category.slug)).next().is_some(),
                "{}",
                category.title
            );
        }
        assert_eq!(search("", None).count(), IconName::ALL.len());
        assert_eq!(search("", Some("not-a-category")).count(), 0);
        assert!(search("home 01", Some("home")).any(|n| n == IconName::Home01));
        assert!(search("HOME 01", None).any(|n| n == IconName::Home01));
        assert_eq!(search("no-such-icon-xyz", None).count(), 0);
    }
}
