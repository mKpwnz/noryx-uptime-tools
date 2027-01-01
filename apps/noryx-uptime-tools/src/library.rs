//! Stable two-level navigation derived only from Uptime's saved thread metadata.
use crate::discovery::SaveEntry;
use std::collections::BTreeMap;

pub struct RunGroup {
    pub id: String,
    pub name: String,
    pub scenario: String,
    pub site: String,
    pub cash: Option<f64>,
    pub count: usize,
    pub day: Option<u64>,
    pub modified_secs: u64,
    pub customer_count: Option<u64>,
}

impl RunGroup {
    pub fn display_name(&self) -> &str {
        if self.id.starts_with("beta:") {
            self.name
                .strip_prefix("[BETA]")
                .unwrap_or(&self.name)
                .trim_start()
        } else {
            &self.name
        }
    }
}

pub fn groups(saves: &[SaveEntry]) -> Vec<RunGroup> {
    let mut groups: Vec<RunGroup> = Vec::new();
    let mut index = BTreeMap::new();
    for entry in saves.iter().take(4096) {
        let key = entry.run_key();
        if let Some(position) = index.get(&key).copied() {
            let group: &mut RunGroup = &mut groups[position];
            group.count += 1;
            if entry.modified_secs > group.modified_secs {
                group.modified_secs = entry.modified_secs;
                group.day = entry.day;
                group.customer_count = entry.customer_count;
                group.cash = entry.cash;
                group.site = entry.site.clone();
            }
        } else {
            index.insert(key.clone(), groups.len());
            groups.push(RunGroup {
                id: key,
                name: entry.thread_name.clone(),
                scenario: entry.scenario.clone(),
                site: entry.site.clone(),
                cash: entry.cash,
                count: 1,
                day: entry.day,
                modified_secs: entry.modified_secs,
                customer_count: entry.customer_count,
            });
        }
    }
    groups
}

/// Match every typed term against visible savegame metadata, preserving the library order.
pub fn filter_groups(groups: Vec<RunGroup>, query: &str) -> Vec<RunGroup> {
    let query: String = query
        .chars()
        .take(256)
        .flat_map(char::to_lowercase)
        .collect();
    let terms: Vec<_> = query.split_whitespace().take(16).collect();
    groups
        .into_iter()
        .take(4096)
        .filter(|group| {
            let text = format!("{} {} {}", group.name, group.scenario, group.site).to_lowercase();
            terms.iter().all(|term| text.contains(term))
        })
        .collect()
}

pub fn snapshot_kind(entry: &SaveEntry) -> &'static str {
    let name = entry.path.file_stem().unwrap_or_default().to_string_lossy();
    if name.contains("-noryx-modded") || name.contains("-noryx-edited-") {
        "VARIANT"
    } else if name.starts_with("autosave-") {
        "AUTO"
    } else {
        "MANUAL"
    }
}

/// Read the durable gameplay-modded marker, never infer it from titles or installed mods.
pub fn modded_marker(save: &crate::save::Save) -> Option<bool> {
    crate::save::field(&save.mods, "gameplay_modded_ever")
        .ok()?
        .as_bool()
}

pub fn saved_details(path: &std::path::Path) -> (Option<bool>, Option<u64>, String) {
    use crate::save;
    let Ok(bytes) = save::bounded_read(path, save::MAX_SAVE) else {
        return (None, None, "Unreadable".into());
    };
    let format = save::format_version(&bytes)
        .map_or_else(|| "Unknown format".into(), |v| format!("CSIM {v}"));
    let legacy = save::legacy_header(&bytes);
    match save::decode(bytes) {
        Ok(saved) => {
            let count = saved
                .section("customers")
                .ok()
                .and_then(|value| {
                    value
                        .as_array()
                        .map(Vec::len)
                        .or_else(|| value.as_map().map(Vec::len))
                })
                .map(|count| count as u64);
            (modded_marker(&saved), count, format)
        }
        Err(_) if legacy => (None, None, format!("{format} · Legacy")),
        Err(_) => (None, None, format!("{format} · Read only")),
    }
}

pub fn snapshot_status(kind: &str, modded: Option<bool>, pending: bool) -> String {
    let status = match modded {
        Some(true) => "MODDED",
        Some(false) => "UNMODDED",
        None if pending => "CHECKING",
        None => "STATUS UNKNOWN",
    };
    format!("{kind} · {status}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn overview_uses_latest_snapshot_date_and_customer_count_not_a_sum_or_older_value() {
        let entry = |seconds, customers| SaveEntry {
            path: PathBuf::from(format!("synthetic-{seconds}.save")),
            label: "".into(),
            modified_secs: seconds,
            name: "Day 1".into(),
            thread_id: "run".into(),
            thread_name: "Run".into(),
            scenario: "Sandbox".into(),
            site: "Garage".into(),
            cash: Some(seconds as f64),
            day: Some(seconds),
            modded: Some(false),
            customer_count: customers,
        };
        let groups = groups(&[entry(10, Some(12)), entry(20, Some(0)), entry(15, Some(9))]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].modified_secs, 20);
        assert_eq!(groups[0].customer_count, Some(0));
        assert_eq!(groups[0].cash, Some(20.));
        assert_eq!(groups[0].day, Some(20));
        let mut group = groups.into_iter().next().unwrap();
        group.name = "[BETA] Campus".into();
        assert_eq!(group.display_name(), "[BETA] Campus");
        group.id = "beta:run".into();
        assert_eq!(group.display_name(), "Campus");
        assert_eq!(group.name, "[BETA] Campus");
    }
    #[test]
    fn live_search_matches_all_terms_in_names_maps_and_scenarios_without_reordering() {
        let make = |name: &str, site: &str, scenario: &str| RunGroup {
            modified_secs: 0,
            customer_count: None,
            day: None,
            id: name.into(),
            name: name.into(),
            site: site.into(),
            scenario: scenario.into(),
            cash: None,
            count: 2,
        };
        let cases = || {
            vec![
                make("Äther Lab", "Campus", "Sandbox"),
                make("Hosting West", "Data Center", "Co-op"),
                make("Hosting East", "Campus", "Sandbox"),
            ]
        };
        assert_eq!(
            filter_groups(cases(), " hosting ")
                .iter()
                .map(|g| g.name.as_str())
                .collect::<Vec<_>>(),
            ["Hosting West", "Hosting East"]
        );
        assert_eq!(
            filter_groups(cases(), "CAMPUS hosting")[0].name,
            "Hosting East"
        );
        assert_eq!(filter_groups(cases(), "ÄTHER")[0].name, "Äther Lab");
        assert_eq!(filter_groups(cases(), "co-op")[0].name, "Hosting West");
        assert_eq!(filter_groups(cases(), "  ").len(), 3);
        assert!(filter_groups(cases(), "absent").is_empty());
    }

    fn marker_fixture(modded: bool) -> crate::save::Save {
        let mut map = serde_json::Map::new();
        for index in 0..100 {
            map.insert(format!("unknown-{index}"), serde_json::Value::Null);
        }
        for name in ["config", "base_config", "pool", "customers"] {
            map.insert(name.into(), serde_json::json!({}));
        }
        map.insert("scenario_id".into(), "sandbox".into());
        map.insert("cash".into(), 0.into());
        map.insert(
            "mods".into(),
            serde_json::json!({"gameplay_modded_ever":modded,"active":[]}),
        );
        let mut bytes = b"CSIMC".to_vec();
        rmpv::encode::write_value(&mut bytes, &rmpv::ext::to_value(map).unwrap()).unwrap();
        crate::save::decode(bytes).unwrap()
    }

    #[test]
    fn historical_modded_marker_remains_true_with_no_active_mods() {
        let value = marker_fixture(true);
        assert!(value.active.is_empty());
        assert_eq!(modded_marker(&value), Some(true));
        assert_eq!(modded_marker(&marker_fixture(false)), Some(false));
    }

    #[test]
    fn missing_status_is_distinct_from_an_unmodded_world_and_filename_kind() {
        assert_eq!(snapshot_status("AUTO", Some(true), false), "AUTO · MODDED");
        assert_eq!(
            snapshot_status("VARIANT", Some(false), false),
            "VARIANT · UNMODDED"
        );
        assert_eq!(snapshot_status("MANUAL", None, true), "MANUAL · CHECKING");
        assert_eq!(
            snapshot_status("MANUAL", None, false),
            "MANUAL · STATUS UNKNOWN"
        );
    }

    #[test]
    fn unsupported_save_bytes_never_become_an_unmodded_badge() {
        let folder = std::env::temp_dir().join(format!("noryx-status-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("original.save");
        std::fs::write(&path, b"Unsupported synthetic fixture").unwrap();
        assert_eq!(saved_details(&path).0, None);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"Unsupported synthetic fixture"
        );
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(folder).unwrap();
    }

    fn save(run: &str, name: &str, cash: f64) -> SaveEntry {
        SaveEntry {
            path: PathBuf::from(name),
            label: name.into(),
            name: name.into(),
            modified_secs: 0,
            thread_id: run.into(),
            thread_name: format!("Run {run}"),
            scenario: "Sandbox".into(),
            site: "Campus".into(),
            cash: Some(cash),
            day: Some(1),
            modded: Some(false),
            customer_count: None,
        }
    }

    #[test]
    fn runs_and_snapshots_have_separate_selection_identity() {
        let saves = vec![
            save("a", "newest.save", 20.),
            save("b", "second.save", 30.),
            save("a", "older.save", 10.),
        ];
        let result = groups(&saves);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].count, 2);
        assert_eq!(result[0].cash, Some(20.));
        assert_eq!(result[1].id, "b");
    }

    #[test]
    fn named_save_title_does_not_change_snapshot_type() {
        let mut entry = save("a", "autosave-20261202-150000.save", 20.);
        entry.name = "My title".into();
        assert_eq!(snapshot_kind(&entry), "AUTO");
        entry.path = "autosave-20261202-150000-noryx-modded-2.save".into();
        assert_eq!(snapshot_kind(&entry), "VARIANT");
    }
}
