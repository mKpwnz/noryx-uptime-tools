//! Bounded offline checks; absence is unavailable, never evidence of good health.
use super::{Analysis, Record};
use crate::save::Save;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Passed,
    Warning,
    Unavailable,
}
#[derive(Clone)]
pub struct Check {
    pub title: String,
    pub status: Status,
    pub inspected: usize,
    pub detail: String,
    pub records: Vec<String>,
}
fn fact<'a>(record: &'a Record, key: &str) -> Option<&'a str> {
    if ["powered", "fabric saturated", "breached", "on probation"].contains(&key)
        && !record.booleans.contains_key(key)
    {
        return None;
    }

    record
        .facts
        .iter()
        .find(|(label, _)| label == key)
        .map(|(_, value)| value.as_str())
}
fn number(record: &Record, key: &str) -> Option<f64> {
    record.numbers.get(key).copied()
}
fn result(title: &str, inspected: usize, warnings: usize, detail: String) -> Check {
    Check {
        title: title.into(),
        status: if warnings > 0 {
            Status::Warning
        } else if inspected == 0 {
            Status::Unavailable
        } else {
            Status::Passed
        },
        inspected,
        detail,
        records: Vec::new(),
    }
}
pub(super) fn build(saved: &Save, analysis: &Analysis) -> Vec<Check> {
    let records = &analysis.records;
    let mut checks = vec![result(
        "Save envelope",
        1,
        0,
        format!(
            "{} decoded as a supported named snapshot. This checks serialization, not gameplay health.",
            crate::save::format_label(&saved.raw)
        ),
    )];
    let unsupported = analysis
        .findings
        .iter()
        .filter(|finding| {
            finding.title.starts_with("Unsupported ") || finding.title.ends_with("preview limited")
        })
        .count();
    checks.push(result("Inventory coverage",analysis.counts.len(),unsupported,format!("{} recognized collections, {} decoded records, {} supported editable fields. {unsupported} layout/preview limitations. Counts describe stored data; omitted collections remain unavailable.",analysis.counts.len(),records.len(),analysis.fields.len())));
    let conditions: Vec<_> = records
        .iter()
        .filter_map(|record| number(record, "Condition (%)"))
        .collect();
    let low = conditions.iter().filter(|value| **value < 50.).count();
    checks.push(result("Hardware condition",conditions.len(),low,format!("{low} of {} reported condition values are below 50%. No condition value means this check is unavailable; 0% is a real reported value.",conditions.len())));
    let wear: Vec<_> = records
        .iter()
        .filter_map(|record| {
            Some((
                number(record, "Wear (hours)")?,
                number(record, "Rated lifetime (hours)")?,
            ))
        })
        .filter(|(_, life)| *life > 0.)
        .collect();
    let expired = wear.iter().filter(|(used, life)| used >= life).count();
    checks.push(result("Component lifetime",wear.len(),expired,format!("{expired} of {} reported wear/lifetime pairs have reached their rated lifetime. This does not predict exact failure time or perform repairs.",wear.len())));
    checks.push(states(records));
    let power: Vec<_> = records
        .iter()
        .filter_map(|record| fact(record, "powered"))
        .filter(|value| matches!(*value, "Yes" | "No"))
        .collect();
    let off = power.iter().filter(|value| **value == "No").count();
    checks.push(result("Saved power state",power.len(),off,format!("{off} of {} devices with a reported power flag are saved as off. This can be intentional and is not a live measurement.",power.len())));
    let fabric: Vec<_> = records
        .iter()
        .filter_map(|record| fact(record, "fabric saturated"))
        .filter(|value| matches!(*value, "Yes" | "No"))
        .collect();
    let saturated = fabric.iter().filter(|value| **value == "Yes").count();
    checks.push(result("Saved network saturation",fabric.len(),saturated,format!("{saturated} of {} explicitly recorded fabric flags are saturated. Missing link/capacity data is not inferred.",fabric.len())));
    let references = records.iter().map(|record| record.links.len()).sum();
    let broken = analysis.reference_errors;
    let mut refs = result(
        "Entity references",
        references,
        broken,
        format!(
            "{references} stored links checked against decoded identities; {broken} unresolved/duplicate identity findings. Unknown or truncated collections limit this check."
        ),
    );
    if analysis.partial && broken == 0 {
        refs.status = Status::Unavailable;
    }
    checks.push(refs);
    if analysis.partial
        && let Some(coverage) = checks.iter_mut().find(|c| c.title == "Inventory coverage")
    {
        coverage.status = Status::Unavailable;
        coverage.detail.push_str(" Coverage is partial.");
    }
    let incidents = analysis.incidents.as_ref();
    let mut incident_check = result(
        "Open incidents",
        usize::from(incidents.is_some()),
        incidents.map_or(0, Vec::len),
        incidents.map_or_else(
            || "Incident data is missing or incomplete.".into(),
            |items| {
                format!(
                    "{} unresolved incidents recorded. See Overview for reported causes.",
                    items.len()
                )
            },
        ),
    );
    if let Some(items) = incidents {
        incident_check.records = items
            .iter()
            .filter_map(|i| i.customer.map(|id| format!("customers:{id}")))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
    }
    checks.push(incident_check);
    let known = analysis.placements.values().filter(|p| p.complete).count();
    let shared = analysis.placements.values().filter(|p| p.shared()).count();
    checks.push(result("Service placement",known,shared,format!("{shared} service control planes share a rack or zone across replicas. Only complete saved placements are evaluated.")));
    let contract: Vec<_> = records
        .iter()
        .flat_map(|record| [fact(record, "breached"), fact(record, "on probation")])
        .flatten()
        .filter(|value| matches!(*value, "Yes" | "No"))
        .collect();
    let flagged = contract.iter().filter(|value| **value == "Yes").count();
    checks.push(result("Saved customer contract flags",contract.len(),flagged,format!("{flagged} of {} reported breach/probation flags are set. Historical outages and current SLA compliance are separate; the snapshot is not simulated here.",contract.len())));
    checks.push(Check{records:Vec::new(),title:"Mod dependency and capacity validation".into(),status:Status::Unavailable,inspected:0,detail:format!("{} saved mod registrations. Installed hashes/dependencies are validated in Mods / Review. Service capacity, topology and live SLA behavior need the engine and are not certified by these offline checks.",saved.active.len())});
    attach(
        &mut checks,
        "Hardware condition",
        records
            .iter()
            .filter(|record| number(record, "Condition (%)").is_some_and(|value| value < 50.)),
    );
    attach(
        &mut checks,
        "Component lifetime",
        records.iter().filter(|record| {
            number(record, "Wear (hours)")
                .zip(number(record, "Rated lifetime (hours)"))
                .is_some_and(|(wear, life)| life > 0. && wear >= life)
        }),
    );
    attach(
        &mut checks,
        "Recognized device states",
        records.iter().filter(|record| failed(record)),
    );
    attach(
        &mut checks,
        "Saved power state",
        records
            .iter()
            .filter(|record| fact(record, "powered") == Some("No")),
    );
    attach(
        &mut checks,
        "Saved network saturation",
        records
            .iter()
            .filter(|record| fact(record, "fabric saturated") == Some("Yes")),
    );
    attach(
        &mut checks,
        "Saved customer contract flags",
        records.iter().filter(|record| {
            fact(record, "breached") == Some("Yes") || fact(record, "on probation") == Some("Yes")
        }),
    );
    checks
}
fn attach<'a>(checks: &mut [Check], title: &str, records: impl Iterator<Item = &'a Record>) {
    if let Some(check) = checks.iter_mut().find(|check| check.title == title) {
        check.records = records.map(|record| record.id.clone()).collect();
    }
}
fn failed(record: &Record) -> bool {
    ["status", "health", "lifecycle"]
        .iter()
        .filter_map(|key| fact(record, key))
        .any(|value| {
            ["failed", "faulted", "broken", "offline", "down", "dead"]
                .contains(&value.to_lowercase().as_str())
        })
}
fn states(records: &[Record]) -> Check {
    let mut checked = 0;
    let mut bad = 0;
    for record in records.iter().take(16384) {
        for value in ["status", "health", "lifecycle"]
            .iter()
            .filter_map(|key| fact(record, key))
            .map(str::to_lowercase)
        {
            if ["failed", "faulted", "broken", "offline", "down", "dead"].contains(&value.as_str())
            {
                checked += 1;
                bad += 1;
            } else if [
                "online",
                "ready",
                "active",
                "healthy",
                "operational",
                "ok",
                "maintenance",
                "installed",
            ]
            .contains(&value.as_str())
            {
                checked += 1;
            }
        }
    }
    result(
        "Recognized device states",
        checked,
        bad,
        format!(
            "{bad} of {checked} recognized saved states indicate failure/offline. Maintenance is not classified as failure; unknown enum layouts are not guessed."
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::{analysis::Area, decode};
    #[test]
    fn absent_metrics_are_unavailable_but_zero_condition_and_expired_wear_trigger() {
        let saved = decode(crate::editor::tests::fixture(b"CSIMD")).unwrap();
        let mut analysis = Analysis::default();
        let empty = build(&saved, &analysis);
        assert_eq!(
            empty
                .iter()
                .find(|check| check.title == "Hardware condition")
                .unwrap()
                .status,
            Status::Unavailable
        );
        analysis.records.push(Record {
            numbers: [
                ("Condition (%)".into(), 0.),
                ("Wear (hours)".into(), 100.),
                ("Rated lifetime (hours)".into(), 100.),
            ]
            .into(),
            booleans: [("powered".into(), false)].into(),
            id: "components:1".into(),
            title: "Owned failing part".into(),
            area: Area::Hardware,
            facts: vec![
                ("Condition (%)".into(), "0".into()),
                ("Wear (hours)".into(), "100".into()),
                ("Rated lifetime (hours)".into(), "100".into()),
                ("status".into(), "Failed".into()),
                ("powered".into(), "No".into()),
            ],
            fields: Vec::new(),
            links: Vec::new(),
        });
        let checks = build(&saved, &analysis);
        for title in [
            "Hardware condition",
            "Component lifetime",
            "Recognized device states",
            "Saved power state",
        ] {
            let check = checks.iter().find(|check| check.title == title).unwrap();
            assert_eq!(check.status, Status::Warning);
            assert_eq!(check.inspected, 1);
        }
        assert_eq!(
            checks
                .iter()
                .find(|check| check.title == "Saved network saturation")
                .unwrap()
                .status,
            Status::Unavailable
        );
        analysis.records[0].numbers.clear();
        analysis.records[0].booleans.clear();
        let wrong_types = build(&saved, &analysis);
        for title in ["Hardware condition", "Saved power state"] {
            assert_eq!(
                wrong_types
                    .iter()
                    .find(|check| check.title == title)
                    .unwrap()
                    .status,
                Status::Unavailable,
                "Display strings cannot substitute for a typed value"
            );
        }
    }
}
