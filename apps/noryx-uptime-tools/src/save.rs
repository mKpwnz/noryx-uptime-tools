use anyhow::{Context, Result, bail, ensure};
use rmpv::Value;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Cursor,
    path::Path,
};

mod header;
pub mod inspection;
mod schema;
#[cfg(test)]
mod schema_tests;
pub use header::{label as format_label, version as format_version};

#[derive(Debug)]
pub struct LegacyFormat(pub u8);
impl std::fmt::Display for LegacyFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "This snapshot uses the older CSIM save version {}. Create a compatible copy or load and save a new snapshot in the current Uptime version. The original was not changed.",
            self.0
        )
    }
}
impl std::error::Error for LegacyFormat {}

pub const MAX_SAVE: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ActivePack {
    pub id: String,
    pub version: String,
    pub affects_gameplay: bool,
    #[serde(default)]
    pub hash: String,
    #[serde(default)]
    pub workshop_id: u64,
    #[serde(default)]
    pub client_required: bool,
    #[serde(default)]
    pub kinds: Vec<String>,
}

pub struct Save {
    pub raw: Vec<u8>,
    pub source_hash: String,
    pub mods: Value,
    pub active: Vec<ActivePack>,
    pub summary: serde_json::Value,
    span: (usize, usize),
    spans: BTreeMap<String, (usize, usize)>,
}

pub fn hash(raw: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(raw))
}

pub fn regular_path(path: &Path) -> Result<()> {
    ensure!(path.is_absolute(), "Choose an absolute path");
    for ancestor in path.ancestors().take(128) {
        let metadata = fs::symlink_metadata(ancestor)
            .with_context(|| format!("Cannot inspect {}", ancestor.display()))?;
        ensure!(
            !metadata.file_type().is_symlink(),
            "Symbolic links are unsupported"
        );
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            ensure!(
                metadata.file_attributes() & 0x400 == 0,
                "Reparse points are unsupported"
            );
        }
    }
    ensure!(path.components().count() < 128, "Path is too deep");
    Ok(())
}

pub fn bounded_read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    regular_path(path)?;
    let metadata = fs::metadata(path)?;
    ensure!(
        metadata.is_file() && metadata.len() <= limit,
        "File is not regular or exceeds limit"
    );
    let data = fs::read(path)?;
    ensure!(data.len() as u64 <= limit, "File grew beyond limit");
    Ok(data)
}

pub fn field<'a>(map: &'a Value, key: &str) -> Result<&'a Value> {
    let rows = map.as_map().context("Expected a MessagePack map")?;
    let mut found = rows.iter().filter(|(k, _)| k.as_str() == Some(key));
    let result = &found
        .next()
        .with_context(|| format!("Missing field {key}"))?
        .1;
    ensure!(found.next().is_none(), "Duplicate field {key}");
    Ok(result)
}

fn set(map: &mut Value, key: &str, value: Value) -> Result<()> {
    let Value::Map(rows) = map else {
        bail!("Expected map");
    };
    let row = rows
        .iter_mut()
        .find(|(k, _)| k.as_str() == Some(key))
        .with_context(|| format!("Missing {key}"))?;
    row.1 = value;
    Ok(())
}

pub fn read(path: &Path) -> Result<Save> {
    decode(bounded_read(path, MAX_SAVE)?)
}

// Beyond the conservative recognition window, require a clean native
// round trip of the exact version in this process, plus normal per-save checks.
static PROBED: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
pub fn read_editor(path: &Path, game: Option<&Path>) -> Result<Save> {
    let bytes = bounded_read(path, MAX_SAVE)?;
    if format_version(&bytes).is_some_and(|v| v > schema::NATIVE) {
        let report = inspection::Report::read(&bytes)?;
        return checked_editor(bytes, game).map_err(|error| error.context(report));
    }
    decode(bytes)
}
fn checked_editor(bytes: Vec<u8>, game: Option<&Path>) -> Result<Save> {
    if let Some(version) = format_version(&bytes)
        && version > schema::LAST
        && version < u8::MAX
        && PROBED.get() != Some(&version)
    {
        let candidate = decode_named(bytes, version)
            .context("Unsupported new save layout. Editing is blocked.")?;
        let game = game.context("Choose Uptime in Settings to verify this newer version")?;
        let root = crate::avatars::cache_directory()
            .context("No local cache to verify this save version")?
            .with_file_name("compatibility");
        fs::create_dir_all(&root)?;
        regular_path(&root)?;
        let work = tempfile::Builder::new()
            .prefix("native-check-")
            .tempdir_in(root)?;
        native_probe(game, work.path(), version).with_context(|| {
            format!("Cannot verify CSIM {version} with the installed Uptime. Editing is blocked.")
        })?;
        ensure!(
            PROBED.get_or_init(|| version) == &version,
            "Restart Tools to recheck the new Uptime version"
        );
        return Ok(candidate);
    }
    decode(bytes)
}

fn native_probe(game: &Path, work: &Path, version: u8) -> Result<()> {
    let mut session = crate::native::Session::start(game, work)?;
    session.boot(serde_json::Value::Null, 42)?;
    ensure!(
        session.hello["save_version"].as_u64() == Some(u64::from(version)),
        "The installed game writes another version"
    );
    let sample = work.join("sample.save");
    let reload = work.join("reload.save");
    let check = |file: &Path| -> Result<Save> {
        let raw = bounded_read(file, MAX_SAVE)?;
        ensure!(
            format_version(&raw) == Some(version),
            "Unexpected save envelope"
        );
        let saved = decode_named(raw, version)?;
        ensure!(saved.active.is_empty(), "Probe must be vanilla");
        Ok(saved)
    };
    session.write_sample(&sample)?;
    let first = check(&sample)?;
    session.send(serde_json::json!({"Load":{"path":sample}}))?;
    session.write_sample(&reload)?;
    ensure!(
        check(&reload)?.summary == first.summary,
        "Native sample did not survive reload"
    );
    Ok(())
}

#[cfg(test)]
#[test]
#[ignore = "Installed native runner, synthetic sandbox only"]
fn native_probe_round_trip() -> Result<()> {
    let temp = tempfile::tempdir()?;
    native_probe(
        Path::new(&std::env::var("NORYX_TEST_GAME")?),
        temp.path(),
        std::env::var("NORYX_TEST_FORMAT")?.parse()?,
    )
}

pub fn decode(raw: Vec<u8>) -> Result<Save> {
    ensure!(
        raw.len() > 5 && raw.len() as u64 <= MAX_SAVE,
        "Invalid save size"
    );
    let version = format_version(&raw)
        .context("Invalid save header: expected CSIM magic and a numeric version byte")?;
    if legacy_header(&raw) {
        return Err(LegacyFormat(version).into());
    }
    ensure!(
        (schema::FIRST..=schema::LAST).contains(&version) || PROBED.get() == Some(&version),
        "Unsupported CSIM save version {version}. Editing is blocked. Check for a Tools update. The original is unchanged."
    );
    decode_named(raw, version).with_context(|| {
        format!("Cannot safely edit CSIM save version {version}. The original is unchanged.")
    })
}

fn decode_named(raw: Vec<u8>, version: u8) -> Result<Save> {
    let mut cursor = Cursor::new(&raw[5..]);
    let count = rmp::decode::read_map_len(&mut cursor).context("Expected named save map")?;
    ensure!((100..=1024).contains(&count), "Unsupported save layout");
    let mut keys = BTreeSet::new();
    let mut mods = None;
    let mut span = None;
    let mut summary = serde_json::Map::new();
    let mut spans = BTreeMap::new();
    for _ in 0..count {
        let key = rmpv::decode::read_value_with_max_depth(&mut cursor, 8)?;
        let key = key.as_str().context("Non-string root key")?.to_owned();
        ensure!(keys.insert(key.clone()), "Duplicate save root field {key}");
        let start = cursor.position() as usize + 5;
        let value = rmpv::decode::read_value_with_max_depth(&mut cursor, 128)?;
        schema::check(version, &key, &value)
            .with_context(|| format!("Unsupported section '{key}'"))?;
        let end = cursor.position() as usize + 5;
        spans.insert(key.clone(), (start, end));
        if key == "mods" {
            span = Some((start, end));
            mods = Some(value.clone());
        }
        summarize(&mut summary, &key, &value);
    }
    ensure!(
        cursor.position() as usize + 5 == raw.len(),
        "Unexpected trailing save data"
    );
    schema::required(version, &keys)?;
    let mods = mods.context("Missing mod registry")?;
    ensure!(
        field(&mods, "gameplay_modded_ever")?.is_bool(),
        "Invalid modded marker"
    );
    let active: Vec<ActivePack> = rmpv::ext::from_value(field(&mods, "active")?.clone())?;
    ensure!(active.len() <= 256, "Too many active mods");
    ensure!(
        active
            .iter()
            .all(|pack| !pack.id.trim().is_empty() && !pack.version.trim().is_empty()),
        "Invalid mod identity"
    );
    let unique: BTreeSet<_> = active.iter().map(|p| &p.id).collect();
    ensure!(unique.len() == active.len(), "Duplicate active pack IDs");
    Ok(Save {
        source_hash: hash(&raw),
        raw,
        mods,
        active,
        summary: summary.into(),
        span: span.context("Missing mods span")?,
        spans,
    })
}

fn summarize(summary: &mut serde_json::Map<String, serde_json::Value>, key: &str, value: &Value) {
    if [
        "scenario_id",
        "now",
        "cash",
        "reputation",
        "game_status",
        "current_site",
    ]
    .contains(&key)
    {
        summary.insert(key.to_owned(), serde_json::json!(format!("{value}")));
    }
    if ["customers", "pool", "switches", "racks", "units"].contains(&key) {
        let length = value
            .as_array()
            .map(Vec::len)
            .or_else(|| value.as_map().map(Vec::len));
        summary.insert(format!("{key}_entries"), serde_json::json!(length));
    }
}

pub(crate) fn identify_new_run(save: &Save, id: &str) -> Result<Save> {
    let &(start, end) = save
        .spans
        .get("thread_id")
        .context("Missing run identifier")?;
    let previous = rmpv::decode::read_value(&mut Cursor::new(&save.raw[start..end]))?;
    ensure!(
        previous.as_str() == Some(""),
        "The runner returned an existing run"
    );
    let mut bytes = save.raw[..start].to_vec();
    rmpv::encode::write_value(&mut bytes, &Value::from(id))?;
    bytes.extend_from_slice(&save.raw[end..]);
    decode(bytes)
}

pub fn add(save: &Save, packs: &[ActivePack]) -> Result<Vec<u8>> {
    change(save, packs, &[])
}

pub fn change(save: &Save, packs: &[ActivePack], removals: &[String]) -> Result<Vec<u8>> {
    ensure!(
        !packs.is_empty() || !removals.is_empty(),
        "Select a mod change"
    );
    ensure!(
        packs.len() <= 128 && removals.len() <= 128,
        "Too many mod changes"
    );
    let removed: BTreeSet<_> = removals.iter().collect();
    ensure!(removed.len() == removals.len(), "Duplicate removal");
    ensure!(
        removals
            .iter()
            .all(|id| save.active.iter().any(|p| &p.id == id)),
        "Removal is not registered in the save"
    );
    let mut mods = save.mods.clone();
    let registry = field(&mods, "active")?
        .as_array()
        .context("Invalid active registry")?;
    ensure!(
        registry.len() == save.active.len(),
        "Invalid registry count"
    );
    // Serde supports both named-map and compact-array records. Use the already decoded ID,
    // while retaining each untouched original record in its own representation.
    let mut active: Vec<Value> = registry
        .iter()
        .zip(&save.active)
        .filter(|(_, record)| !removed.contains(&record.id))
        .map(|(value, _)| value.clone())
        .collect();
    let mut ids: BTreeSet<_> = save.active.iter().map(|p| p.id.clone()).collect();
    for pack in packs {
        ensure!(
            ids.insert(pack.id.clone()),
            "Pack already registered: {}",
            pack.id
        );
        // Match the native writer by naming the fields of each new registration.
        // Keep untouched original map/sequence entries above; name every new field.
        active.push(rmpv::ext::to_value(serde_json::to_value(pack)?)?);
    }
    set(&mut mods, "active", Value::Array(active))?;
    set(&mut mods, "gameplay_modded_ever", true.into())?;
    let mut encoded = Vec::new();
    rmpv::encode::write_value(&mut encoded, &mods)?;
    let (begin, end) = save.span;
    let mut output = Vec::with_capacity(save.raw.len() + encoded.len());
    output.extend_from_slice(&save.raw[..begin]);
    output.extend_from_slice(&encoded);
    output.extend_from_slice(&save.raw[end..]);
    let checked = decode(output.clone())?;
    ensure!(
        checked.summary == save.summary,
        "Migration changed saved progress"
    );
    ensure!(
        checked.active.len() == save.active.len() + packs.len() - removals.len(),
        "Wrong mod count"
    );
    ensure!(
        output[..begin] == save.raw[..begin],
        "Prefix preservation failed"
    );
    ensure!(
        output[checked.span.1..] == save.raw[end..],
        "Suffix preservation failed"
    );
    if field(&checked.mods, "gameplay_modded_ever")?.as_bool() != Some(true) {
        bail!("Modded marker did not persist");
    }
    Ok(output)
}

/// The editor changes only cash and the durable edited-game marker.
pub fn cash(save: &Save) -> Result<i64> {
    let (begin, end) = save.spans.get("cash").context("Cash field missing")?;
    rmpv::decode::read_value(&mut Cursor::new(&save.raw[*begin..*end]))?
        .as_i64()
        .context("Cash is not a supported signed integer amount")
}
pub fn edit_cash(save: &Save, amount: i64) -> Result<Vec<u8>> {
    let _ = cash(save)?;
    let mut mods = save.mods.clone();
    set(&mut mods, "gameplay_modded_ever", true.into())?;
    let mut edits = Vec::new();
    for (key, value) in [("cash", amount.into()), ("mods", mods)] {
        let span = *save.spans.get(key).context("Missing editor field")?;
        let mut bytes = Vec::new();
        rmpv::encode::write_value(&mut bytes, &value)?;
        edits.push((span, bytes));
    }
    edits.sort_by_key(|(span, _)| span.0);
    let mut output = Vec::with_capacity(save.raw.len() + 16);
    let mut cursor = 0;
    for ((begin, end), value) in edits {
        output.extend_from_slice(&save.raw[cursor..begin]);
        output.extend_from_slice(&value);
        cursor = end;
    }
    output.extend_from_slice(&save.raw[cursor..]);
    let checked = decode(output)?;
    ensure!(cash(&checked)? == amount, "Edited cash verification failed");
    ensure!(
        field(&checked.mods, "gameplay_modded_ever")?.as_bool() == Some(true),
        "Edited marker missing"
    );
    ensure!(
        field(&save.mods, "active")? == field(&checked.mods, "active")?,
        "Editor changed mod registrations"
    );
    for (key, &(start, end)) in &save.spans {
        if key == "cash" || key == "mods" {
            continue;
        }
        let &(new_start, new_end) = checked.spans.get(key).context("Field lost during edit")?;
        ensure!(
            save.raw[start..end] == checked.raw[new_start..new_end],
            "Editor changed unrelated field {key}"
        );
    }
    Ok(checked.raw)
}

pub fn content_references(save: &Save, id: &str) -> Result<Vec<String>> {
    let roots = [
        "scenario_id",
        "pool",
        "switches",
        "deliveries",
        "cart",
        "modules",
        "gateways",
        "security_appliances",
        "patch_panels",
        "racks",
        "spares",
        "pending_spare_orders",
        "components",
        "customers",
        "prospects",
        "archetype_catalog",
        "unlocked_services",
        "service_control_planes",
        "service_settings",
        "mod_runtime",
        "mod_panels",
        "mod_toasts",
    ];
    let mut found = Vec::new();
    let prefix = format!("{id}:");
    // Newer layouts can add collections that also refer to hardware. Never
    // ignore them when deciding whether removal is safe.
    let modern = save.raw[4] >= 69;
    for root in save
        .spans
        .keys()
        .map(String::as_str)
        .filter(|key| modern || roots.contains(key))
    {
        let Some((begin, end)) = save.spans.get(root) else {
            continue;
        };
        let value = rmpv::decode::read_value_with_max_depth(
            &mut Cursor::new(&save.raw[*begin..*end]),
            128,
        )?;
        let mut stack = if root == "mods" {
            value
                .as_map()
                .context("Unsupported mod registry")?
                .iter()
                .filter(|(k, _)| k.as_str() != Some("active"))
                .map(|(_, v)| v)
                .collect::<Vec<_>>()
        } else {
            vec![&value]
        };
        let mut exhausted = false;
        for _ in 0..2_000_000 {
            let Some(value) = stack.pop() else {
                exhausted = true;
                break;
            };
            if value
                .as_str()
                .is_some_and(|s| s == id || s.starts_with(&prefix))
            {
                found.push(root.to_owned());
                exhausted = true;
                break;
            }
            match value {
                Value::Array(values) => stack.extend(values),
                Value::Map(rows) => {
                    for (key, value) in rows {
                        stack.push(key);
                        stack.push(value);
                    }
                }
                _ => {}
            }
            ensure!(stack.len() <= 2_000_000, "Reference scan exceeds bounds");
        }
        ensure!(
            exhausted || stack.is_empty(),
            "Reference scan exceeds node bound"
        );
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let mods = Value::Map(vec![
            ("active".into(), Value::Array(Vec::new())),
            ("gameplay_modded_ever".into(), false.into()),
            (
                "future_registry_field".into(),
                Value::Binary(vec![1, 2, 255]),
            ),
        ]);
        let mut rows = vec![
            ("mods".into(), mods),
            ("scenario_id".into(), "test:original".into()),
            ("cash".into(), 123456789012345678u64.into()),
            ("customers".into(), Value::Array(vec![Value::F32(0.7)])),
            ("config".into(), Value::Map(Vec::new())),
            ("base_config".into(), Value::Map(Vec::new())),
            (
                "pool".into(),
                Value::Map(vec![(
                    Value::Array(vec![1.into(), 2.into()]),
                    Value::F32(1.25),
                )]),
            ),
        ];
        for index in 0..100 {
            rows.push((
                format!("untouched_{index}").into(),
                Value::Binary(vec![0, 0x80, 0xff]),
            ));
        }
        let mut bytes = b"CSIMC".to_vec();
        rmpv::encode::write_value(&mut bytes, &Value::Map(rows)).expect("Fixture encoding");
        bytes
    }

    fn pack() -> ActivePack {
        ActivePack {
            id: "com.test.hardware".into(),
            version: "0.1.0".into(),
            affects_gameplay: true,
            hash: format!("sha256:{}", "0".repeat(64)),
            workshop_id: 123,
            client_required: true,
            kinds: vec!["content".into()],
        }
    }

    #[test]
    fn version_68_changes_preserve_header_unknown_fields_and_every_non_mod_byte() {
        let mut bytes = fixture();
        bytes[..5].copy_from_slice(b"CSIMD");
        let original = decode(bytes).unwrap();
        let added = decode(add(&original, &[pack()]).unwrap()).unwrap();
        assert!(
            field(&added.mods, "active").unwrap().as_array().unwrap()[0].is_map(),
            "New additions use native named records"
        );
        let removed = decode(change(&added, &[], &[pack().id]).unwrap()).unwrap();
        for value in [&added, &removed] {
            assert_eq!(&value.raw[..5], b"CSIMD");
            assert_eq!(&value.raw[..value.span.0], &original.raw[..original.span.0]);
            assert_eq!(&value.raw[value.span.1..], &original.raw[original.span.1..]);
            assert_eq!(
                field(&value.mods, "future_registry_field").unwrap(),
                field(&original.mods, "future_registry_field").unwrap()
            );
            assert_eq!(value.summary, original.summary);
        }
        assert!(removed.active.is_empty());
        let mut unknown = fixture();
        unknown[..5].copy_from_slice(b"CSIMZ");
        let error = decode(unknown).err().unwrap().to_string();
        assert!(error.contains("save version 90") && !error.contains("CSIMZ"));
    }

    #[test]
    fn addition_preserves_exact_unrelated_bytes_and_unknown_registry_fields() {
        let before = decode(fixture()).expect("Input save");
        let output = add(&before, &[pack()]).expect("Addition");
        let after = decode(output).expect("Output save");
        assert_eq!(before.summary, after.summary);
        assert_eq!(
            field(&before.mods, "future_registry_field").unwrap(),
            field(&after.mods, "future_registry_field").unwrap()
        );
        assert_eq!(&before.raw[..before.span.0], &after.raw[..after.span.0]);
        assert_eq!(&before.raw[before.span.1..], &after.raw[after.span.1..]);
        assert_eq!(after.active[0].id, "com.test.hardware");
    }

    #[test]
    fn adding_more_never_removes_or_changes_existing_mods() {
        let before = decode(fixture()).unwrap();
        let first = decode(add(&before, &[pack()]).unwrap()).unwrap();
        let mut second_pack = pack();
        second_pack.id = "com.test.second".into();
        let second = decode(add(&first, &[second_pack]).unwrap()).unwrap();
        assert_eq!(
            field(&first.mods, "active").unwrap().as_array().unwrap()[0],
            field(&second.mods, "active").unwrap().as_array().unwrap()[0]
        );
        assert_eq!(second.active.len(), 2);
        assert!(add(&first, &[pack()]).is_err());
    }

    #[test]
    fn unsupported_truncated_duplicate_and_trailing_data_fail_closed() {
        let mut old = fixture();
        old[4] = b'B';
        assert!(decode(old).is_err());
        let mut truncated = fixture();
        truncated.truncate(100);
        assert!(decode(truncated).is_err());
        let mut trailing = fixture();
        trailing.push(0);
        assert!(decode(trailing).is_err());
        let raw = fixture();
        let mut cursor = Cursor::new(&raw[5..]);
        let Value::Map(mut rows) = rmpv::decode::read_value(&mut cursor).unwrap() else {
            panic!("Map");
        };
        rows.push(("cash".into(), 99.into()));
        let mut duplicate = b"CSIMC".to_vec();
        rmpv::encode::write_value(&mut duplicate, &Value::Map(rows)).unwrap();
        assert!(decode(duplicate).is_err());
    }

    #[test]
    fn removal_changes_only_requested_registry_entries_and_keeps_modded_marker() {
        let before = decode(fixture()).unwrap();
        let mut other = pack();
        other.id = "com.test.keep".into();
        let registered = decode(add(&before, &[pack(), other]).unwrap()).unwrap();
        let changed =
            decode(change(&registered, &[], &["com.test.hardware".into()]).unwrap()).unwrap();
        assert_eq!(changed.active.len(), 1);
        assert_eq!(changed.active[0].id, "com.test.keep");
        assert_eq!(changed.summary, registered.summary);
        assert_eq!(
            field(&changed.mods, "gameplay_modded_ever")
                .unwrap()
                .as_bool(),
            Some(true)
        );
        assert_eq!(
            &registered.raw[registered.span.1..],
            &changed.raw[changed.span.1..]
        );
        assert!(change(&registered, &[], &["com.missing".into()]).is_err());
    }

    #[test]
    fn content_scan_finds_scenario_and_nested_hardware_references() {
        let raw = fixture();
        let Value::Map(mut rows) = rmpv::decode::read_value(&mut Cursor::new(&raw[5..])).unwrap()
        else {
            panic!("Map");
        };
        let pool = rows
            .iter_mut()
            .find(|r| r.0.as_str() == Some("pool"))
            .unwrap();
        pool.1 = Value::Array(vec![Value::Map(vec![(
            "sku".into(),
            "com.test.hardware:host".into(),
        )])]);
        let mut updated = b"CSIMC".to_vec();
        rmpv::encode::write_value(&mut updated, &Value::Map(rows)).unwrap();
        let save = decode(updated).unwrap();
        assert_eq!(
            content_references(&save, "com.test.hardware").unwrap(),
            vec!["pool"]
        );
        assert_eq!(
            content_references(&save, "test").unwrap(),
            vec!["scenario_id"]
        );
        assert!(
            content_references(&save, "com.test.unused")
                .unwrap()
                .is_empty()
        );
    }
}

/// Known historical envelope sequence, never future/newer or arbitrary file headers.
pub fn legacy_header(raw: &[u8]) -> bool {
    header::legacy(raw)
}

pub mod analysis;
pub mod editing;
impl Save {
    pub fn section(&self, key: &str) -> Result<Value> {
        let &(begin, end) = self
            .spans
            .get(key)
            .with_context(|| format!("Snapshot section {key} is unavailable"))?;
        rmpv::decode::read_value_with_max_depth(&mut Cursor::new(&self.raw[begin..end]), 128)
            .context("Invalid snapshot section")
    }
}
