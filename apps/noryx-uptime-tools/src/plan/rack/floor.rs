//! Bundled Carbon R2 floor anchors. Never derive a rack identity from a slot.
use super::*;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
pub(crate) struct Anchor {
    pub floor_slot: Option<u64>,
    pub binding_key: Option<String>,
    pub az_id: u64,
    pub yaw_deg: f32,
    pub hitbox: [f32; 4],
    pub svg_id: String,
}
#[derive(Deserialize)]
struct Source {
    engine_version: String,
    plans: BTreeMap<String, Plan>,
}
#[derive(Deserialize)]
pub(crate) struct Plan {
    pub site_id: String,
    pub background_svg: String,
    #[serde(rename = "viewBox")]
    bounds: String,
    slots: Vec<Anchor>,
    fixed: Vec<Anchor>,
}
static SOURCE: LazyLock<Option<Source>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../assets/floorplans/0.2.2/placement.json"
    ))
    .ok()
});

pub(crate) fn lookup(site: &str) -> Result<&'static Plan> {
    let source = SOURCE
        .as_ref()
        .context("Cannot read the built-in floor plans.")?;
    let plan = source
        .plans
        .get(site)
        .with_context(|| format!("No floor plan for {site}. Choose a supported location."))?;
    ensure!(
        source.engine_version == "0.2.2"
            && plan.site_id == site
            && plan.background_svg == format!("{site}-background.svg")
            && plan.anchors().next().is_some(),
        "No verified rack locations for {site}."
    );
    Ok(plan)
}
pub(super) fn from_save(save: &save::Save) -> Result<&'static Plan> {
    lookup(
        save.section("current_site")?
            .as_str()
            .context("Missing site ID")?,
    )
}
impl Plan {
    pub fn anchors(&self) -> impl Iterator<Item = &Anchor> {
        self.slots.iter().chain(&self.fixed)
    }
    pub fn view_box(&self) -> Result<[f32; 4]> {
        let v = self
            .bounds
            .split_whitespace()
            .map(str::parse::<f32>)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ensure!(
            v.len() == 4 && v.iter().all(|n| n.is_finite()) && v[2] > 0. && v[3] > 0.,
            "Invalid map bounds"
        );
        Ok([v[0], v[1], v[2], v[3]])
    }
    pub(super) fn locate(&self, rack: &Value) -> Option<&str> {
        let slot = rack["floor_slot"].as_u64();
        let key = rack["binding_key"].as_str().filter(|s| !s.is_empty());
        if (!rack["site_id"].is_nil() && rack["site_id"].as_str() != Some(&self.site_id))
            || (!rack["floor_slot"].is_nil() && slot.is_none())
            || (!rack["binding_key"].is_nil() && !rack["binding_key"].is_str())
        {
            return None;
        }
        let zone = rack["az_id"].as_u64()?;
        let mut found = self.anchors().filter(|a| {
            a.az_id == zone
                && match slot {
                    Some(id) => {
                        a.floor_slot == Some(id)
                            && key.is_none_or(|k| a.binding_key.as_deref() == Some(k))
                    }
                    None => key.is_some() && a.binding_key.as_deref() == key,
                }
        });
        let anchor = found.next()?;
        found.next().is_none().then_some(&anchor.svg_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rack_floor_anchors_are_unique_and_in_bounds() -> Result<()> {
        for (site, count) in [
            ("garage", 3),
            ("basement", 5),
            ("small_colo", 64),
            ("small_campus", 201),
        ] {
            let plan = lookup(site)?;
            let [x, y, w, h] = plan.view_box()?;
            let mut ids = BTreeSet::new();
            for a in plan.anchors() {
                assert!(ids.insert(&a.svg_id));
                let [l, t, r, b] = a.hitbox;
                assert!(
                    l >= x && t >= y && l < r && t < b && r <= x + w && b <= y + h,
                    "{site} {}",
                    a.svg_id
                );
                let row = rmpv::ext::to_value(
                    json!({"id":999,"site_id":site,"floor_slot":a.floor_slot,"binding_key":a.binding_key,"az_id":a.az_id}),
                )?;
                assert_eq!(plan.locate(&row), Some(a.svg_id.as_str()));
            }
            assert_eq!(ids.len(), count);
        }
        let plan = lookup("small_campus")?;
        for fields in [
            json!({"az_id":1,"id":1}),
            json!({"az_id":2,"floor_slot":0}),
            json!({"az_id":1,"floor_slot":0,"binding_key":"CommsGatewayRack"}),
            json!({"site_id":"garage","az_id":1,"floor_slot":0}),
        ] {
            assert!(plan.locate(&rmpv::ext::to_value(fields)?).is_none());
        }
        assert!(lookup("unknown").is_err());
        Ok(())
    }
}
