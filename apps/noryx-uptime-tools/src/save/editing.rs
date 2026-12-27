//! Explicit validated BETA patches; unedited root byte spans are copied verbatim.
use super::analysis::{Analysis, FieldDef, FieldKind, Selector};
use super::{Save, Value, field};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone)]
pub struct Edit {
    pub id: String,
    pub value: Value,
}
fn target<'a>(mut value: &'a mut Value, path: &[Selector], insert: bool) -> Result<&'a mut Value> {
    ensure!(path.len() <= 8, "Edit path is too deep");
    for (index, step) in path.iter().enumerate() {
        value = match step {
            Selector::Index(index) => {
                let Value::Array(values) = value else {
                    anyhow::bail!("Saved array changed");
                };
                values.get_mut(*index).context("Saved array changed")?
            }
            Selector::Key(key) => {
                let Value::Map(rows) = value else {
                    anyhow::bail!("Saved map changed");
                };
                ensure!(
                    rows.iter()
                        .filter(|(candidate, _)| candidate == key)
                        .count()
                        <= 1,
                    "Duplicate saved field"
                );
                let position = match rows.iter().position(|(candidate, _)| candidate == key) {
                    Some(position) => position,
                    None => {
                        ensure!(insert && index + 1 == path.len(), "Saved field missing");
                        rows.push((key.clone(), Value::Nil));
                        rows.len() - 1
                    }
                };
                &mut rows[position].1
            }
        };
    }
    Ok(value)
}
fn patch(root: &mut Value, definition: &FieldDef, value: Value) -> Result<()> {
    let checked = definition.parse(&definition.input(&value))?;
    ensure!(checked == value, "Invalid field value");
    if let FieldKind::Unlock(tag) = &definition.kind {
        let Value::Array(values) = root else {
            anyhow::bail!("Unsupported unlock registry");
        };
        let enabled = value.as_bool().context("Invalid unlock")?;
        ensure!(
            enabled || !definition.original.as_bool().unwrap_or(true),
            "Existing service unlocks cannot be removed while their saved workload dependencies are unverified"
        );
        if enabled && !values.iter().any(|entry| entry.as_str() == Some(tag)) {
            values.push(tag.clone().into());
        }
        return Ok(());
    }
    let insert = definition.root == "service_control_plane_replica_overrides";
    *target(root, &definition.path, insert)? = value.clone();
    if let Some(mirror) = &definition.mirror {
        *target(root, mirror, false)? = value;
    }
    Ok(())
}
// Uptime disambiguates rack names on load. Check the final names together so
// a swap is valid and an unrelated pre-existing duplicate does not block edits.
fn check_rack_names(racks: &Value, changed: &BTreeSet<String>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for rack in racks.as_array().context("Unsupported rack layout")? {
        let Some(name) = field(rack, "display_name_plain")
            .or_else(|_| field(rack, "name"))
            .ok()
            .and_then(Value::as_str)
        else {
            continue;
        };
        let key = name.trim().to_lowercase();
        if changed.contains(&key) {
            ensure!(
                seen.insert(key),
                "Choose a unique rack name. Uptime would rename duplicate '{name}' on load."
            );
        }
    }
    Ok(())
}

pub fn apply(saved: &Save, edits: &[Edit]) -> Result<Vec<u8>> {
    ensure!(
        !edits.is_empty() && edits.len() <= 1024,
        "Select 1–1024 supported field changes"
    );
    let analysis = Analysis::read(saved);
    let mut ids = BTreeSet::new();
    let mut roots = BTreeMap::new();
    let mut rack_names = BTreeSet::new();
    for edit in edits {
        ensure!(ids.insert(&edit.id), "Duplicate field change");
        let matches: Vec<_> = analysis
            .fields
            .iter()
            .filter(|field| field.id == edit.id)
            .take(2)
            .collect();
        ensure!(
            matches.len() == 1,
            "Unsupported or ambiguous field: {}",
            edit.id
        );
        let definition = matches[0];
        if definition.root == "racks" && matches!(definition.kind, FieldKind::Text) {
            rack_names.insert(
                edit.value
                    .as_str()
                    .context("Invalid rack name")?
                    .trim()
                    .to_lowercase(),
            );
        }
        if !roots.contains_key(&definition.root) {
            roots.insert(definition.root.clone(), saved.section(&definition.root)?);
        }
        patch(
            roots
                .get_mut(&definition.root)
                .context("Missing edit root")?,
            definition,
            edit.value.clone(),
        )?;
    }
    if !rack_names.is_empty() {
        check_rack_names(roots.get("racks").context("Missing racks")?, &rack_names)?;
    }
    let mut mods = saved.mods.clone();
    *target(&mut mods, &[Selector::named("gameplay_modded_ever")], false)? = true.into();
    roots.insert("mods".into(), mods);
    let mut replacements = Vec::new();
    for (key, value) in &roots {
        let span = *saved.spans.get(key).context("Missing source span")?;
        let mut bytes = Vec::new();
        rmpv::encode::write_value(&mut bytes, value)?;
        replacements.push((span, bytes));
    }
    replacements.sort_by_key(|(span, _)| span.0);
    let mut output = Vec::with_capacity(saved.raw.len() + 4096);
    let mut offset = 0;
    for ((start, end), bytes) in replacements {
        output.extend_from_slice(&saved.raw[offset..start]);
        output.extend_from_slice(&bytes);
        offset = end;
    }
    output.extend_from_slice(&saved.raw[offset..]);
    let checked = super::decode(output)?;
    ensure!(
        field(&checked.mods, "active")? == field(&saved.mods, "active")?,
        "Field changes altered mod registrations"
    );
    for (key, &(start, end)) in &saved.spans {
        if roots.contains_key(key) {
            ensure!(
                checked.section(key)? == roots[key],
                "Edited root verification failed"
            );
            continue;
        }
        let &(new_start, new_end) = checked.spans.get(key).context("Root lost")?;
        ensure!(
            saved.raw[start..end] == checked.raw[new_start..new_end],
            "Unedited root changed: {key}"
        );
    }
    Ok(checked.raw)
}

#[test]
fn rack_renames_check_only_conflicts_with_the_final_selection() {
    let rack = |name: &str| Value::Map(vec![("name".into(), name.into())]);
    let racks = Value::Array(vec![rack("Rack A"), rack(" Rack a "), rack("Rack B")]);
    assert!(check_rack_names(&racks, &BTreeSet::from(["rack a".into()])).is_err());
    assert!(check_rack_names(&racks, &BTreeSet::from(["rack b".into()])).is_ok());
}
