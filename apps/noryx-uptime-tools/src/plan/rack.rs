//! Native purchase and mounting in a disposable copy. No save structure is synthesized.
use super::*;
use crate::{native::Session, scenario::Selection};
use anyhow::bail;
use rmpv::Value;
use serde_json::Value as Json;

#[derive(Clone, Debug)]
pub struct Target {
    pub id: u64,
    pub name: String,
    pub az: u64,
    pub size: u8,
    pub anchor: Option<&'static str>,
    pub occupied: Option<u64>,
    pub kept: Vec<String>,
    pub matched: BTreeSet<u8>,
    pub blocked: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Device {
    pub start: u8,
    pub height: u8,
    pub kind: String,
    pub name: String,
    pub sku: String,
    pub package: String,
    pub version: String,
    pub workshop: u64,
    pub cassettes: u8,
}
#[test]
#[ignore = "Installed runner, synthetic Lua mod, isolated saves"]
fn rack_lua_purchase() -> Result<()> {
    use crate::scenario::Request;
    let game = PathBuf::from(std::env::var("NORYX_TEST_GAME")?);
    let temp = tempfile::tempdir_in(std::env::var("NORYX_TEST_ROOT")?)?;
    let root = temp.path();
    let dir = root.join("mods/probe");
    fs::create_dir_all(dir.join("logic"))?;
    fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec(
            &json!({"manifest_version":1,"id":"com.noryx.tools.probe","version":"0.0.1","api_version":"v1alpha1","api_minor":14,"game_version":">=0.1.0, <1.0.0","kind":["script"],"affects_gameplay":false,"state_schema":1,"script":{"runtime":"lua","entry":"logic/main.lua"}}),
        )?,
    )?;
    fs::write(
        dir.join("logic/main.lua"),
        "return { init = function(ctx) end, step = function(ctx) ctx:save_state({probe=16}) end }",
    )?;
    let packs = packs::scan(&root.join("mods"))?;
    let mut selection = Selection {
        packs: packs.clone(),
        ..Default::default()
    };
    selection.select(&packs[0]);
    selection.lua_allowed = true;
    let catalog = selection.list(&game, root)?;
    let scenario = catalog
        .items
        .iter()
        .find(|s| s.id == "demo")
        .context("Demo")?
        .clone();
    let saves = root.join("saves/branches/beta");
    fs::create_dir_all(&saves)?;
    let source = selection.create(
        &game,
        root,
        &Request {
            scenario,
            catalog,
            title: "Synthetic probe".into(),
            saves,
        },
        &|_| {},
    )?;
    let saved = save::read(&source)?;
    let catalog = selection.rack_session(&game, root, &saved, &|_| {})?.2;
    let row = &catalog["switches"][0];
    let sku = ["model_sku", "kind_id", "buy_id", "model_file", "name"]
        .into_iter()
        .filter_map(|k| row[k].as_str())
        .find(|s| !s.is_empty())
        .unwrap();
    let device = Device {
        start: 1,
        height: row["u_size"].as_u64().unwrap() as u8,
        kind: "Switch".into(),
        sku: sku.into(),
        name: row["name"].as_str().unwrap().into(),
        package: "Vanilla".into(),
        version: String::new(),
        workshop: 0,
        cassettes: 0,
    };

    let size = saved.section("racks")?.as_array().unwrap()[0]["capacity_u"]
        .as_u64()
        .unwrap() as u8;
    let devices = vec![device];
    let info = inspect(&source, size, &packs, &game, &devices)?;
    assert_eq!(info.changes.scripts.len(), 1);
    let target = info
        .targets
        .iter()
        .find(|r| r.blocked.is_none())
        .with_context(|| format!("no free rack: {:?}", info.targets))?
        .id;
    let make = |allow_lua| Order {
        allow_lua,
        approved: info.changes.clone(),
        hash: info.hash.clone(),
        source: source.clone(),
        installed: packs.clone(),
        game: game.clone(),
        cache: root.into(),
        devices: devices.clone(),
        size,
        racks: BTreeSet::from([target]),
        title: "Lua rack".into(),
    };
    assert!(
        make(false)
            .review()
            .err()
            .context("missing consent")?
            .to_string()
            .contains("Allow")
    );
    let messages = std::cell::RefCell::new(Vec::new());
    let report = |message: &str| messages.borrow_mut().push(message.to_owned());
    let review = make(true).review_with_progress(&report)?;
    let out = review.publish_with_progress(&report)?;
    let messages = messages.into_inner();
    let steps = messages
        .iter()
        .filter_map(|msg| msg.strip_prefix("@step:")?.split_once('|').map(|s| s.0))
        .collect::<Vec<_>>();
    assert_eq!(
        steps,
        [
            "read",
            "validate",
            "load",
            "catalog",
            "mount",
            "reload",
            "integrity",
            "revalidate",
            "backup",
            "write",
            "metadata",
            "verify"
        ]
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("Waiting for the Uptime runner"))
    );
    assert_eq!(out.parent(), source.parent());
    let result = save::read(&out)?;
    assert_eq!(
        saved.section("mod_runtime")?["mods"],
        result.section("mod_runtime")?["mods"]
    );
    assert_eq!(
        result.section("mod_runtime")?["unbatched_events"].as_u64(),
        Some(3)
    );
    assert_ne!(source, out);
    assert_eq!(fs::read(&source)?, saved.raw);
    // Start an independent scripted sandbox with a full event ring and two empty cabinets.
    let scratch = tempfile::tempdir_in(root)?;
    let mut runner = Session::profile_with_progress(
        &game,
        scratch.path(),
        &root.join("mods"),
        "sandbox",
        "com.noryx.tools.probe",
        &|_| {},
    )?;
    let catalog=runner.boot(json!({"site":"small_campus","starting_cash_dollars":100000000.,"difficulty":"normal","lock_churn":false,"tuning":{}}),7)?;
    let mut racks = BTreeSet::new();
    let _ = command(
        &mut runner,
        json!({"BuySwitch":{"sku_name":catalog["switches"][0]["name"],"az_id":1}}),
    )?;
    for _ in 0..2 {
        let resp = command(
            &mut runner,
            json!({"BuyRack":{"az_id":1,"sku_name":"42U Full Rack"}}),
        )?;

        let id = resp["created"][0]["Rack"].as_u64().context("rack id")?;
        racks.insert(id);
        for slot in 0..64 {
            if command(
                &mut runner,
                json!({"InstallRack":{"rack_id":id,"slot":slot}}),
            )
            .is_ok()
            {
                break;
            }
        }
    }
    let file = scratch.path().join("equipped.save");
    runner.save(&file)?;
    let seeded = save::read(&file)?.with_history(500)?;
    let fixture = save::decode(save::edit_cash(&seeded, 99_659_017_683_421_237)?)?;
    let choices = targets(&fixture, 42, &[])?;
    let size = choices.iter().find(|r| racks.contains(&r.id)).unwrap().size;
    eprintln!("Multi-rack sandbox {size}U {:?}", racks);
    assert_eq!(fixture.section("events")?.as_array().unwrap().len(), 500);
    let runner_version = runner.hello["engine_version"].clone();
    drop(runner);

    let source2 = source.with_file_name("multi.save");
    write_new(&source2, &fixture.raw)?;
    let mut multi = make(true);
    multi.source = source2.clone();
    multi.hash = fixture.source_hash.clone();
    multi.size = size;
    multi.racks = racks.clone();
    let blank = catalog["cable_managers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "BP_Blank_1U")
        .unwrap();
    let sku = ["model_sku", "kind_id", "buy_id", "model_file", "name"]
        .into_iter()
        .filter_map(|k| blank[k].as_str())
        .find(|s| !s.is_empty())
        .unwrap();
    multi.devices.push(Device {
        start: 3,
        height: 1,
        kind: "Blanking panel".into(),
        sku: sku.into(),
        name: "BP_Blank_1U".into(),
        package: "Vanilla".into(),
        version: String::new(),
        workshop: 0,
        cassettes: 0,
    });

    let public = runner_version == "0.2.1";
    if public {
        assert!(
            !catalog["patch_panels"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["name"] == "MPO-T6")
        );
        let blank = multi.devices.last().unwrap().clone();
        for start in 4..=8 {
            multi.devices.push(Device {
                start,
                ..blank.clone()
            });
        }
    } else {
        multi.devices.push(Device {
            start: 4,
            height: 1,
            kind: "Patch panel".into(),
            sku: "mpo_tray_1u6".into(),
            name: "MPO-T6".into(),
            package: "Vanilla".into(),
            version: String::new(),
            workshop: 0,
            cassettes: 31,
        });
        for start in 5..=8 {
            let mut tray = multi.devices.last().unwrap().clone();
            tray.start = start;
            multi.devices.push(tray);
        }
    }
    assert_eq!(size, 42);
    for (key, kind, name, starts) in [
        ("appliances", "Appliance", "SIEM", vec![9, 11, 13, 15]),
        (
            "appliances",
            "Appliance",
            "400G Security Gateway Chassis",
            vec![17, 19, 21, 23],
        ),
        (
            "cable_managers",
            "Cable manager",
            "HCM_Finger_1U",
            (25..=41).collect(),
        ),
    ] {
        let row = catalog[key]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"].as_str().is_some_and(|n| n.contains(name)))
            .with_context(|| {
                format!(
                    "Missing {name} in {:?}",
                    catalog[key]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|r| &r["name"])
                        .collect::<Vec<_>>()
                )
            })?;
        let sku = ["model_sku", "kind_id", "buy_id", "model_file", "name"]
            .into_iter()
            .filter_map(|k| row[k].as_str())
            .find(|s| !s.is_empty())
            .unwrap();
        for start in starts {
            multi.devices.push(Device {
                start,
                height: row["u_size"].as_u64().unwrap() as u8,
                kind: kind.into(),
                sku: sku.into(),
                name: row["name"].as_str().unwrap().into(),
                package: "Vanilla".into(),
                version: String::new(),
                workshop: 0,
                cassettes: 0,
            });
        }
    }
    let inspected = inspect(&source2, size, &packs, &game, &multi.devices)?;
    assert!(!inspected.changes.scripts.is_empty());
    multi.approved = inspected.changes;
    let reviewed = multi.review()?;
    assert_eq!(reviewed.prices.len(), 64);
    assert_eq!(reviewed.cost, reviewed.prices.values().sum::<i64>());
    let expected = reviewed.balance - reviewed.cost;
    let copy = save::read(&reviewed.publish()?)?;
    assert_eq!(
        fixture.section("hauler_probe_logged")?,
        copy.section("hauler_probe_logged")?
    );
    assert_eq!(copy.section("events")?.as_array().unwrap().len(), 500);
    eprintln!(
        "Verified 64 mounted devices, 2 × 42U, {} pending events, {} modules",
        copy.section("mod_runtime")?["unbatched_events"],
        copy.section("modules")?.as_map().unwrap().len()
    );
    assert_eq!(save::cash(&copy)?, expected);
    assert_eq!(fs::read(&source2)?, fixture.raw);
    let installed = positions(&copy)?;
    for rack in racks {
        for u in [1, 3, 4, 5, 6, 7, 8] {
            assert!(installed.contains_key(&(rack, u)));
        }
    }
    // An earlier snapshot may have a different field order from the native writer.
    // The later snapshot must never become the source of the check.
    let mut registry = saved.mods.clone();
    if let Value::Map(fields) = &mut registry {
        fields.reverse();
    }
    let earlier = saved.test_registry(registry)?;
    let older = source.with_file_name("earlier.save");
    write_new(&older, &earlier.raw)?;
    let newer = source.with_file_name("newer.save");
    write_new(&newer, &result.raw)?;
    let mut order = make(true);
    order.source = older.clone();
    order.hash = earlier.source_hash.clone();
    let preview = order.review()?;
    assert_eq!(preview.balance, save::cash(&earlier)?);
    assert_eq!(fs::read(&older)?, earlier.raw);
    assert_eq!(fs::read(&newer)?, result.raw);
    drop(preview);
    let stale = make(true).review()?;
    fs::write(dir.join("logic/main.lua"), "return {}")?;
    assert!(stale.publish().is_err());
    assert!(make(true).review().is_err());
    Ok(())
}
#[test]
#[ignore = "Isolated starting racks"]
fn initial_equipment() -> Result<()> {
    let game = PathBuf::from(std::env::var("NORYX_TEST_GAME")?);
    for site in ["small_campus", "small_colo", "garage", "basement"] {
        let temp = tempfile::tempdir_in(std::env::var("NORYX_TEST_ROOT")?)?;
        let mut session = Session::start(&game, temp.path())?;
        let catalog=session.boot(json!({"site":site,"starting_cash_dollars":100000.,"difficulty":"normal","lock_churn":false,"tuning":{}}),7)?;
        let source = temp.path().join("initial.save");
        session.save(&source)?;
        let s = save::read(&source)?;
        eprintln!(
            "{} · CSIM {} · {}",
            session.hello["engine_version"], s.raw[4], site
        );
        for rack in s.section("racks")?.as_array().unwrap() {
            eprintln!(
                "{site} #{} AZ {} slot={} binding={} site_id={}",
                rack["id"], rack["az_id"], rack["floor_slot"], rack["binding_key"], rack["site_id"]
            );
        }
        let cap = s.section("racks")?.as_array().unwrap()[0]["capacity_u"]
            .as_u64()
            .unwrap() as u8;
        let row = &catalog["hosts"][0];
        let sku = ["model_sku", "kind_id", "buy_id", "model_file", "name"]
            .into_iter()
            .filter_map(|k| row[k].as_str())
            .find(|s| !s.is_empty())
            .unwrap();
        let device = Device {
            start: 1,
            height: row["u_size"].as_u64().unwrap() as u8,
            kind: "Server".into(),
            sku: sku.into(),
            name: row["name"].as_str().unwrap().into(),
            package: "Vanilla".into(),
            version: String::new(),
            workshop: 0,
            cassettes: 0,
        };
        let choices = targets(&s, cap, std::slice::from_ref(&device))?;
        assert!(
            choices.iter().all(|r| r.anchor.is_some()),
            "unmapped {site}"
        );
        let t = &choices[0];
        ensure!(
            t.blocked.is_none() && !t.kept.is_empty(),
            "Missing starting device"
        );
        let mut clash = device.clone();
        clash.start = cap;
        ensure!(
            targets(&s, cap, &[clash])?[0].blocked.is_some(),
            "Occupied position was not protected"
        );
        if site == "small_campus" {
            drop(session);
            let order = Order {
                approved: Changes::default(),
                allow_lua: false,
                source: source.clone(),
                hash: s.source_hash.clone(),
                game: game.clone(),
                installed: vec![],
                cache: temp.path().into(),
                devices: vec![device],
                size: cap,
                racks: BTreeSet::from([t.id]),
                title: "Placement test".into(),
            };
            let copy = save::read(&order.review()?.publish()?)?;
            ensure!(
                copy.section("patch_panels")? == s.section("patch_panels")?
                    && fs::read(&source)? == s.raw,
                "Panel or original changed"
            );
        }
    }
    Ok(())
}
mod cart;
pub(crate) mod floor;
mod requirements;
mod snapshot;
pub(crate) use snapshot::SnapshotCheck;
mod trays;
#[cfg(test)]
use requirements::inspect;
pub use requirements::{Changes, inspect_with_progress};

pub fn purchasable(kind: &str) -> bool {
    cart::bundle(kind)
        || TYPES
            .iter()
            .any(|(name, key, _, _)| *name == kind && !key.is_empty())
}
pub struct Order {
    pub allow_lua: bool,
    pub approved: Changes,
    pub source: PathBuf,
    pub hash: String,
    pub game: PathBuf,
    pub installed: Vec<Pack>,
    pub cache: PathBuf,
    pub devices: Vec<Device>,
    pub size: u8,
    pub racks: BTreeSet<u64>,
    pub title: String,
}
pub struct Review {
    plan: Plan,
    pub title: String,
    pub balance: i64,
    pub remaining: i64,
    pub cost: i64,
    pub prices: BTreeMap<(u64, u8), i64>,
}

const TYPES: [(&str, &str, &str, &str); 7] = [
    ("Server", "hosts", "pool", "Host"),
    ("Switch", "switches", "switches", "Switch"),
    (
        "Appliance",
        "appliances",
        "security_appliances",
        "Appliance",
    ),
    ("Gateway", "gateway_skus", "gateways", "Gateway"),
    ("Patch panel", "patch_panels", "patch_panels", "PatchPanel"),
    ("EDD", "", "edds", ""),
    (
        "Cable manager",
        "cable_managers",
        "cable_managers",
        "CableManager",
    ),
];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Mounted {
    kind: String,
    name: String,
    height: u64,
    preset: bool,
}
type Occupancy = BTreeMap<(u64, u64), Vec<Mounted>>;

fn positions(saved: &save::Save) -> Result<Occupancy> {
    let mut mounted = Occupancy::new();
    for (kind, _, key, _) in TYPES {
        let section = saved.section(key)?;
        let rows = if key == "pool" {
            save::field(&section, "hosts")?
        } else {
            &section
        };
        let devices: Vec<_> = match rows {
            Value::Array(a) => a.iter().collect(),
            Value::Map(m) => m.iter().map(|(_, v)| v).collect(),
            _ => bail!("Cannot verify occupied slots for {kind}"),
        };
        for d in devices {
            let location = if d["rack_id"].is_u64() {
                d
            } else if !d["placement"]["Rack"].is_nil() {
                &d["placement"]["Rack"]
            } else {
                &d["mount"]["Rack"]
            };
            if matches!(d["inv"].as_str(), Some("Boxed" | "Unboxed" | "Stored"))
                || !d["inv"]["Carried"].is_nil()
                || (location.is_nil() && d["inv"].as_str().is_some_and(|s| s != "Mounted"))
            {
                continue;
            }
            if location.is_nil()
                && (d["placement"]["Floor"].is_map() || d["mount"]["Floor"].is_map())
            {
                continue;
            }
            let rack = location["rack_id"]
                .as_u64()
                .with_context(|| format!("Unknown {kind} mounting location"))?;
            let start = location["start_u"].as_u64().context("Missing unit")?;

            let sku = &d["sku"];
            let name = sku["name"].as_str().unwrap_or_default();
            let height = sku["u_size"]
                .as_u64()
                .or_else(|| sku["form"]["Rack"]["u_size"].as_u64())
                .unwrap_or(0);
            let preset = kind == "EDD"
                || (kind == "Patch panel" && name == "MPO-P6" && sku["capex"].as_i64() == Some(0))
                || [
                    "preinstalled",
                    "preplaced",
                    "is_preinstalled",
                    "is_preplaced",
                ]
                .iter()
                .any(|key| d[*key].as_bool() == Some(true))
                || d["binding_key"].as_str().is_some_and(|s| !s.is_empty());
            mounted.entry((rack, start)).or_default().push(Mounted {
                kind: kind.into(),
                name: name.into(),
                height,
                preset,
            });
        }
    }
    for items in mounted.values_mut() {
        items.sort();
    }
    Ok(mounted)
}

#[test]
fn uplink_and_provisioned_slots_are_reserved() -> Result<()> {
    let mounted = |name: &str, kind: &str| Mounted {
        name: name.into(),
        kind: kind.into(),
        height: 1,
        preset: true,
    };
    let mut used = Occupancy::new();
    used.insert((1, 1), vec![mounted("MPO-P6", "Patch panel")]);
    used.insert((1, 4), vec![mounted("Host", "Server")]);
    used.insert(
        (2, 2),
        vec![mounted("Host", "Server"), mounted("Host", "Server")],
    );
    let mut device = Device {
        start: 2,
        height: 2,
        kind: "Server".into(),
        sku: "unit".into(),
        package: "Vanilla".into(),
        name: "Host".into(),
        version: String::new(),
        workshop: 0,
        cassettes: 0,
    };
    assert_eq!(
        check_fit(&used, 1, 42, std::slice::from_ref(&device))?
            .0
            .len(),
        2
    );
    assert!(check_fit(&used, 2, 42, &[]).is_err());
    device.start = 1;
    assert!(check_fit(&used, 1, 42, std::slice::from_ref(&device)).is_err());
    device.start = 4;
    device.height = 1;
    assert!(check_fit(&used, 1, 42, &[device])?.1.contains(&4));
    used.get_mut(&(1, 4)).unwrap()[0].preset = false;
    assert!(check_fit(&used, 1, 42, &[]).is_err());
    Ok(())
}
fn check_fit(
    used: &Occupancy,
    id: u64,
    size: u8,
    devices: &[Device],
) -> Result<(Vec<String>, BTreeSet<u8>)> {
    let mut kept = Vec::new();
    let mut matched = BTreeSet::new();
    let mut last = 0;
    for (&(_, start), items) in used.range((id, 0)..=(id, u64::MAX)) {
        ensure!(
            start > last && items.len() == 1,
            "Rack #{id} has overlapping hardware at U{start}. Choose a different rack."
        );
        let m = &items[0];
        ensure!(
            m.preset,
            "Rack #{id} already contains {} at U{start}. Only preinstalled equipment can stay.",
            m.name
        );
        ensure!(
            m.height > 0
                && start > 0
                && start <= u64::from(size)
                && m.height <= u64::from(size) + 1 - start,
            "Cannot verify the height of {} at U{start}.",
            m.name
        );
        last = start + m.height - 1;
        for d in devices {
            let at = u64::from(d.start);
            if at > last || at + u64::from(d.height) <= start {
                continue;
            }
            let key = if d.package == "Vanilla" {
                d.name.clone()
            } else {
                format!("{}:{}", d.package, d.sku)
            };
            ensure!(
                at == start
                    && m.height == u64::from(d.height)
                    && m.kind == d.kind
                    && m.name == key
                    && d.cassettes == 0
                    && !cart::bundle(&d.kind)
                    && d.sku != "mpo_tray_1u6",
                "Rack #{id} · {} at U{start}–{last} overlaps {} at U{}. Move the planned device or choose another rack.",
                m.name,
                d.name,
                d.start
            );
            matched.insert(d.start);
        }
        kept.push(format!("U{start} · {}", m.name));
    }
    Ok((kept, matched))
}
fn targets(saved: &save::Save, size: u8, devices: &[Device]) -> Result<Vec<Target>> {
    let used = positions(saved)?;
    let plan = floor::from_save(saved)?;
    let racks = saved.section("racks")?;
    let mut result = vec![];
    let mut ids = BTreeSet::new();
    for rack in racks.as_array().context("Unsupported racks")? {
        let id = rack["id"].as_u64().context("Unknown rack ID")?;
        ensure!(ids.insert(id), "Duplicate rack ID");
        let capacity = rack["capacity_u"]
            .as_u64()
            .and_then(|n| u8::try_from(n).ok())
            .context("Unknown rack capacity")?;
        let fit = if capacity != size {
            Err(anyhow::anyhow!(
                "Design requires {size}U. This rack has {capacity}U."
            ))
        } else if rack["pending_placement"].as_bool() != Some(false) {
            Err(anyhow::anyhow!(
                "Rack installation is incomplete or could not be verified."
            ))
        } else if !save::field(rack, "held_by")?.is_nil() {
            Err(anyhow::anyhow!("Rack is reserved by an in-game action."))
        } else {
            check_fit(&used, id, size, devices)
        };
        let (kept, matched, blocked) = match fit {
            Ok((kept, matched)) if !devices.is_empty() && matched.len() == devices.len() => (
                kept,
                matched,
                Some("All requested devices are already installed. No purchase needed.".into()),
            ),
            Ok((kept, matched)) => (kept, matched, None),
            Err(e) => (vec![], BTreeSet::new(), Some(e.to_string())),
        };
        let occupied = used
            .range((id, 0)..=(id, u64::MAX))
            .flat_map(|(_, m)| m.iter())
            .try_fold(0u64, |sum, m| {
                if m.height == 0 {
                    None
                } else {
                    sum.checked_add(m.height)
                }
            });
        result.push(Target {
            anchor: plan.locate(rack),
            occupied,
            id,
            name: rack["name"].as_str().unwrap_or("Rack").into(),
            az: rack["az_id"].as_u64().context("Unknown rack zone")?,
            size: capacity,
            kept,
            matched,
            blocked,
        });
    }
    let mut anchors = BTreeSet::new();
    let mut ambiguous = BTreeSet::new();
    for a in result.iter().filter_map(|t| t.anchor) {
        if !anchors.insert(a) {
            ambiguous.insert(a);
        }
    }
    for t in &mut result {
        if t.anchor.is_none_or(|a| ambiguous.contains(a)) {
            t.blocked=Some("The snapshot has no unique floor position for this rack. Check its location in Uptime.".into());
        }
    }
    result.sort_by_key(|r| (r.blocked.is_some(), !r.kept.is_empty()));
    Ok(result)
}
#[cfg(test)]
fn test_targets(source: &Path, hash: &str, size: u8) -> Result<Vec<Target>> {
    let saved = save::read(source)?;
    ensure!(
        saved.source_hash == hash,
        "Snapshot changed. Reopen it in the editor."
    );
    ensure!(
        saved.active.iter().all(|l| l.kinds == ["content"]),
        "Snapshots with scripts cannot be loaded by Rack Studio."
    );
    Ok(targets(&saved, size, &[])?
        .into_iter()
        .filter(|t| t.blocked.is_none() && t.kept.is_empty())
        .collect())
}
fn command(session: &mut Session, cmd: Json) -> Result<Json> {
    session.send(json!({"Command":{"cmd":cmd}}))?;
    let mut response = session.take("CommandResult")?;
    let result = response["result"].take();
    ensure!(
        result["ok"] == true,
        "Uptime declined: {}",
        result["message"].as_str().unwrap_or("Unknown reason")
    );
    Ok(result)
}

// Runner startup can settle income or expenses. The purchase budget is the
// live balance less our own temporary funding for unused pack units.
fn available_cash(saved: &save::Save, pack_float: i64) -> Result<i64> {
    save::cash(saved)?
        .checked_sub(pack_float)
        .context("Balance exceeds limit")
}

fn verify_world(
    source: &save::Save,
    candidate: save::Save,
    panels: &trays::Panels,
    after_purchase: bool,
) -> Result<save::Save> {
    // All runner checkpoints, including the temporary pack float, must restore
    // the same diagnostic field before comparing the rest of the world.
    let normalized = candidate
        .checked_rack_registry(source)?
        .preserve_rack_marker(source)?;
    let saved = &normalized;
    if !panels.is_empty() {
        trays::verify(source, saved, panels)?;
    }
    source.check_rack_roundtrip(saved, !panels.is_empty(), after_purchase)?;
    for key in [
        "scenario_id",
        "thread_id",
        "now",
        "customers",
        "units",
        "cables",
        "unlocked_services",
        "racks",
        "game_status",
    ] {
        ensure!(
            source.section(key)? == saved.section(key)?,
            "Uptime changed {key} during reload. No snapshot will be written."
        );
    }
    Ok(normalized)
}
fn pick<'a>(catalog: &'a Json, key: &str, d: &Device) -> Result<&'a Json> {
    let key_name = if d.package == "Vanilla" {
        d.name.clone()
    } else {
        format!("{}:{}", d.package, d.sku)
    };
    let mut rows = catalog[key]
        .as_array()
        .context("No purchase catalog")?
        .iter()
        .filter(|r| r["name"] == key_name && r["u_size"].as_u64() == Some(d.height.into()));
    let row = rows
        .next()
        .with_context(|| format!("{} is not sold in this run", d.name))?;
    ensure!(rows.next().is_none(), "Ambiguous product {}", d.name);
    let id = ["model_sku", "kind_id", "buy_id", "model_file"]
        .into_iter()
        .filter_map(|k| row[k].as_str())
        .find(|s| !s.is_empty());
    if d.package == "Vanilla" {
        ensure!(
            id.unwrap_or(&d.name) == d.sku,
            "Catalog identity changed for {}",
            d.name
        );
    } else {
        ensure!(
            row["display"]["pack_name"] == d.name,
            "Cannot verify mod SKU {}",
            d.name
        );
    }
    Ok(row)
}

impl Order {
    #[cfg(test)]
    pub fn review(self) -> Result<Review> {
        self.review_with_progress(&|_| {})
    }
    pub fn review_with_progress(self, progress: crate::progress::Reporter<'_>) -> Result<Review> {
        use crate::progress::phase;
        phase(
            progress,
            "read",
            "Checking the current snapshot and original balance",
        );
        ensure!(!self.devices.is_empty(), "Choose a populated design");
        let source = save::read(&self.source)?;
        ensure!(
            source.source_hash == self.hash,
            "Snapshot changed. Reopen it."
        );
        let balance = save::cash(&source)?;
        let mut plan = prepare_cash(&self.source, balance)?;
        ensure!(plan.source_bytes == source.raw, "Snapshot changed");
        let sdk = crate::platform::validator(&self.game);
        phase(
            progress,
            "validate",
            "Rechecking reviewed packages and dependencies",
        );
        let (mut selection, updates, changes) =
            requirements::resolve(&source, &self.installed, &sdk, &self.devices, progress)?;
        ensure!(
            changes == self.approved,
            "Required mod changes differ from your approval. Recheck the snapshot and review the new mod list."
        );
        ensure!(
            changes.scripts.is_empty() || self.allow_lua,
            "Allow the listed snapshot scripts before reviewing this placement."
        );
        selection.lua_allowed = self.allow_lua && !changes.scripts.is_empty();
        let marked = save::decode(std::mem::take(&mut plan.output_bytes))?;
        let marked = if updates.is_empty() {
            marked
        } else {
            save::decode(save::rack_locks(&marked, &updates)?)?
        };
        ensure!(!self.racks.is_empty(), "Choose at least one rack");
        let selected = targets(&marked, self.size, &self.devices)?
            .into_iter()
            .filter(|r| self.racks.contains(&r.id))
            .collect::<Vec<_>>();
        ensure!(
            selected.len() == self.racks.len(),
            "A selected rack is missing. Check the snapshot again."
        );
        for t in &selected {
            if let Some(reason) = &t.blocked {
                bail!("{} · {reason}", t.name);
            }
        }
        phase(progress, "load", "Preparing the isolated Uptime profile");
        let (mut temp, mut session, _) = selection
            .rack_session(&self.game, &self.cache, &marked, progress)
            .context("Opening the original snapshot in a private profile")?;
        let baseline = temp.path().join("loaded.save");
        session.save(&baseline)?;
        let before = verify_world(&marked, save::read(&baseline)?, &BTreeMap::new(), false)
            .context("Checking the initial snapshot copy")?;
        cart::Cart::default().verify_accessories(&marked, &before)?;
        let mut available = available_cash(&before, 0)?;
        session.send(json!({"Catalog":{}}))?;
        let catalog = session.take("Catalog")?["catalog"].take();
        phase(
            progress,
            "catalog",
            "Checking saved hardware, balance and store prices",
        );
        if updates
            .iter()
            .any(|u| source.active.iter().any(|old| old.id == u.id))
        {
            for section in [
                "pool",
                "components",
                "ports",
                "switches",
                "gateways",
                "security_appliances",
                "patch_panels",
            ] {
                ensure!(
                    marked.section(section)? == before.section(section)?,
                    "Uptime changed existing {section} when loading new mod versions. Placement stopped."
                );
            }
        }
        let mut expected = positions(&marked)?;
        ensure!(
            positions(&before)? == expected,
            "Hardware changed on reload"
        );
        let mut cart = cart::Cart::quote(&self.devices, &selected, &catalog, &before)?;
        // Only this disposable world receives the float needed for unused
        // units. Exclude that temporary amount from the real purchase budget.
        if cart.excess > 0 {
            let float = balance
                .checked_add(cart.excess)
                .context("Pack total exceeds limit")?;
            let funded = save::decode(save::edit_cash(&marked, float)?)?;
            // A plain Load does not retain the runner's selected pack profile.
            drop(session);
            drop(temp);
            (temp, session, _) = selection
                .rack_session(&self.game, &self.cache, &funded, progress)
                .context("Preparing accessory order")?;
            let check = temp.path().join("pack-ready.save");
            session.save(&check)?;
            let prepared = verify_world(&marked, save::read(&check)?, &BTreeMap::new(), false)
                .context("Checking the temporary accessory order")?;
            available = available_cash(&prepared, cart.excess)?;
            cart::Cart::default().verify_accessories(&marked, &prepared)?;
            ensure!(
                positions(&prepared)? == expected,
                "Hardware changed before checkout"
            );
            session.send(json!({"Catalog":{}}))?;
            let current = session.take("Catalog")?["catalog"].take();
            for (_, key, _, _) in TYPES {
                if !key.is_empty() {
                    ensure!(
                        catalog[key] == current[key],
                        "Purchase catalog changed. Repeat review."
                    );
                }
            }
        }
        let mut panels = trays::Panels::new();
        let mut cost = 0i64;
        let mut prices = BTreeMap::new();
        let mut items = Vec::new();
        phase(progress, "mount", "Applying the design to the private copy");
        let mut panel_zones = BTreeMap::new();
        for target in &selected {
            for (index, d) in self.devices.iter().enumerate() {
                progress(&format!(
                    "{} · Device {} of {} · U{} · {}",
                    target.name,
                    index + 1,
                    self.devices.len(),
                    d.start,
                    d.name
                ));
                if target.matched.contains(&d.start) {
                    prices.insert((target.id, d.start), 0);
                    continue;
                }
                ensure!(
                    d.package == "Vanilla"
                        || marked.active.iter().any(|p| p.id == d.package
                            && p.version == d.version
                            && p.workshop_id == d.workshop),
                    "{} requires its matching snapshot pack",
                    d.name
                );
                let kind = if cart::bundle(&d.kind) {
                    "Cable manager"
                } else {
                    d.kind.as_str()
                };
                let (_, key, _, entity) = TYPES
                    .iter()
                    .copied()
                    .find(|(k, key, _, _)| *k == kind && !key.is_empty())
                    .with_context(|| format!("{} is unavailable from the store", d.name))?;
                let row = pick(&catalog, key, d)?;
                let price =
                    crate::explorer::unit_price(row).context("No verified in-game unit price")?;
                let (price, mask) = trays::quote(d, &catalog, price)?;
                ensure!(
                    prices.insert((target.id, d.start), price).is_none(),
                    "Duplicate placement"
                );
                cost = cost.checked_add(price).context("Total exceeds limit")?;
                ensure!(
                    cost <= available,
                    "Insufficient cash for {} at U{} in {} (#{}). Select fewer racks or remove components.",
                    d.name,
                    d.start,
                    target.name,
                    target.id
                );
                let delivery = if entity == "CableManager" {
                    cart.delivery(
                        &mut session,
                        row["name"].as_str().context("Missing accessory SKU")?,
                        target.az,
                    )?
                } else {
                    let mut buy = json!({"sku_name":row["name"]});
                    if entity != "PatchPanel" {
                        buy["az_id"] = target.az.into();
                    }
                    let cmd = format!("Buy{entity}");
                    let purchase = command(&mut session, json!({(cmd):buy}))
                        .with_context(|| format!("Could not buy {}", d.name))?;
                    purchase["created"][0]["Delivery"]
                        .as_u64()
                        .context("Expected one native delivery")?
                };
                let result = command(
                    &mut session,
                    json!({"RackItem":{"delivery_id":delivery,"rack_id":target.id,"start_u":d.start}}),
                )?;
                ensure!(
                    result["created"][0][entity].is_u64(),
                    "Unexpected mounted device"
                );
                if mask != 0 {
                    let id = result["created"][0]["PatchPanel"]
                        .as_u64()
                        .context("Missing panel ID")?;
                    panel_zones.insert(id, target.az);
                    ensure!(panels.insert(id, mask).is_none(), "Duplicate patch panel");
                }
                ensure!(
                    expected
                        .insert(
                            (target.id, d.start.into()),
                            vec![Mounted {
                                kind: kind.into(),
                                name: row["name"]
                                    .as_str()
                                    .context("Missing purchase name")?
                                    .into(),
                                height: d.height.into(),
                                preset: false
                            }]
                        )
                        .is_none(),
                    "Occupied unit"
                );
                items.push(format!(
                    "Rack #{}   ·   U{}   ·   {}   ·   ${}",
                    target.id,
                    d.start,
                    d.name,
                    crate::editor::display_amount(price)
                ));
            }
        }
        if !panels.is_empty() {
            trays::fit(
                &mut session,
                &marked,
                &panels,
                &panel_zones,
                &temp.path().join("trays.save"),
            )?;
        }
        cart.return_unused(&mut session)?;
        let after = temp.path().join("mounted.save");
        session.save(&after)?;
        drop(session);
        let saved = cart.settle(&before, save::read(&after)?)?;
        let remaining = save::cash(&saved)?;
        ensure!(
            remaining >= 0,
            "Insufficient cash after checkout. Select fewer components."
        );
        let check = |candidate: save::Save| -> Result<save::Save> {
            let normalized = verify_world(&marked, candidate, &panels, true)?;
            let s = &normalized;
            cart.verify_accessories(&marked, s)?;
            let actual = positions(s)?;
            let mut required = expected.clone();
            for target in &selected {
                for d in &self.devices {
                    if target.matched.contains(&d.start) {
                        continue;
                    }
                    let key = (target.id, d.start.into());
                    if let Some([m]) = actual.get(&key).map(Vec::as_slice)
                        && m.height == 0
                    {
                        required.get_mut(&key).context("Missing planned slot")?[0].height = 0;
                    }
                }
            }
            ensure!(
                actual == required,
                "The installed devices or their rack positions differ from the design. Check for occupied units and try one rack at a time."
            );
            Ok(normalized)
        };
        let saved = check(saved).context("Checking the mounted rack and final balance")?;
        phase(
            progress,
            "reload",
            "Verifying the mounted rack in a fresh Uptime session",
        );
        let (_reload, mut runner, _) = selection
            .rack_session(&self.game, &self.cache, &saved, progress)
            .context("Reloading the purchased hardware")?;
        let reloaded = temp.path().join("verified.save");
        runner.save(&reloaded)?;
        let verified =
            check(save::read(&reloaded)?).context("Checking the reloaded purchase copy")?;
        if !changes.scripts.is_empty() {
            ensure!(
                saved.section("mod_runtime")? == verified.section("mod_runtime")?
                    && saved.section("events")? == verified.section("events")?,
                "Pending script events changed during reload. No snapshot will be written."
            );
        }
        plan.output_bytes = saved.raw;
        plan.edited_cash = Some(remaining);
        plan.installed = selection.packs;
        plan.sdk = sdk;
        plan.report = json!({"tool":"NORYX | Uptime Tools","tool_version":env!("CARGO_PKG_VERSION"),"scope":"rack_placement","available_at_checkout":available,
            "source_sha256":source.source_hash,"output_sha256":saved.source_hash,"before":balance,"after":remaining,"cost":cost,"racks":self.racks,
            "hardware":items,"accessory_packs":cart.purchased,"unused_unit_value":cart.excess,"mod_changes":changes.lines,"existing_lua":changes.scripts,"native_reload":true,"modded_achievements_marker":true});
        Ok(Review {
            plan,
            title: self.title,
            cost,
            balance: available,
            remaining,
            prices,
        })
    }
}
impl Review {
    #[cfg(test)]
    pub fn publish(self) -> Result<PathBuf> {
        self.publish_with_progress(&|_| {})
    }
    pub fn publish_with_progress(self, progress: crate::progress::Reporter<'_>) -> Result<PathBuf> {
        crate::progress::phase(
            progress,
            "integrity",
            "Checking the reviewed snapshot and destination",
        );
        let variant = automatic_edited_output(&self.plan.source, &self.title)?;
        crate::progress::phase(progress, "revalidate", "Rechecking all package hashes");
        let source = save::decode(self.plan.output_bytes.clone())?;
        ensure!(
            packs::locked(&self.plan.installed, &source.active, &self.plan.sdk).len()
                == source.active.len(),
            "A mod changed after the check. Refresh the mod list and recheck this snapshot before buying."
        );
        ensure!(
            self.plan.report["output_sha256"] == save::hash(&self.plan.output_bytes),
            "Review changed"
        );
        persist_verified(&self.plan, &variant.path, Some(&variant.title), progress)?;
        Ok(variant.path)
    }
}

#[test]
#[ignore = "Synthetic SDK sandbox, never an existing snapshot"]
fn rack_purchase_and_reload() -> Result<()> {
    let game = PathBuf::from(std::env::var("NORYX_TEST_GAME")?);
    let temp = tempfile::tempdir_in(std::env::var("NORYX_TEST_ROOT")?)?;
    let mut session = Session::start(&game, temp.path())?;
    let catalog=session.boot(json!({"site":"small_colo","starting_cash_dollars":100000.,"difficulty":"normal","lock_churn":false,"tuning":{}}),7)?;
    command(&mut session, json!({"BuyRack":{"az_id":1}}))?;
    command(&mut session, json!({"InstallRack":{"rack_id":3,"slot":6}}))?;
    let source = temp.path().join("initial.save");
    session.save(&source)?;
    let public = session.hello["engine_version"] == "0.2.1";
    drop(session);
    let original = save::read(&source)?;
    let original_cash = save::cash(&original)?;
    for amount in [
        original_cash / 2,
        original_cash,
        original_cash + original_cash / 3,
    ] {
        let changed = save::decode(save::edit_cash(&original, amount)?)?;
        assert_eq!(available_cash(&changed, 0)?, amount);
        assert_eq!(available_cash(&changed, amount / 4)?, amount - amount / 4);
    }
    let choices = test_targets(&source, &original.source_hash, 24)?;
    assert_eq!(choices.len(), 1);
    assert!(test_targets(&source, &original.source_hash, 42)?.is_empty());
    assert!(
        targets(&original, 42, &[])?
            .iter()
            .any(|t| t.id == 3 && t.blocked.as_deref().is_some_and(|r| r.contains("24U")))
    );
    let make = || Order {
        approved: Changes::default(),
        allow_lua: false,
        source: source.clone(),
        hash: original.source_hash.clone(),
        game: game.clone(),
        installed: vec![],
        cache: temp.path().into(),
        devices: TYPES[..5]
            .iter()
            .enumerate()
            .map(|(i, (kind, key, _, _))| {
                let row = &catalog[*key][0];
                let sku = ["model_sku", "kind_id", "buy_id", "model_file", "name"]
                    .into_iter()
                    .filter_map(|k| row[k].as_str())
                    .find(|s| !s.is_empty())
                    .unwrap();
                Device {
                    start: (i * 3 + 1) as u8,
                    height: row["u_size"].as_u64().unwrap() as u8,
                    kind: kind.to_string(),
                    name: row["name"].as_str().unwrap().into(),
                    sku: sku.into(),
                    package: "Vanilla".into(),
                    version: String::new(),
                    workshop: 0,
                    cassettes: 0,
                }
            })
            .collect(),
        size: 24,
        racks: BTreeSet::from([3]),
        title: "Studio test".into(),
    };
    let review = make().review()?;
    let balance = review.balance - review.cost;
    assert_eq!(review.prices.len(), 5);
    let path = review.publish()?;
    assert_eq!(save::cash(&save::read(&path)?)?, balance);
    assert_eq!(fs::read(&source)?, original.raw);
    assert_eq!(fs::read(sibling(&path, ".source-backup"))?, original.raw);
    assert!(test_targets(&path, &save::read(&path)?.source_hash, 24)?.is_empty());
    let mut trays = make();
    trays.devices = (1..=5)
        .map(|start| Device {
            start,
            height: 1,
            kind: "Patch panel".into(),
            name: "MPO-T6".into(),
            sku: "mpo_tray_1u6".into(),
            package: "Vanilla".into(),
            version: String::new(),
            workshop: 0,
            cassettes: [0, 1, 16, 10, 31][start as usize - 1],
        })
        .collect();
    if public {
        let denied = trays
            .review()
            .err()
            .context("Unexpected MPO-T6 purchase on 0.2.1")?;
        ensure!(
            format!("{denied:#}").contains("MPO-T6 is not sold"),
            "{denied:#}"
        );
        assert_eq!(fs::read(&source)?, original.raw);
    } else {
        let tray_order = trays.review()?;
        assert_eq!(tray_order.cost, (5 * 750 + 5 * 450) * crate::editor::UNITS);
        let tray_copy = save::read(&tray_order.publish()?)?;
        assert_eq!(tray_copy.section("modules")?.as_map().unwrap().len(), 10);
        assert_eq!(fs::read(&source)?, original.raw);
    }
    let mut accessories = make();
    accessories.devices.clear();
    for (i, name) in [
        "BP_Blank_1U",
        "HCM_Finger_1U",
        "BP_Blank_1U",
        "BP_Blank_1U",
        "BP_Blank_1U",
        "BP_Blank_1U",
        "BP_Blank_1U",
        "BP_Blank_2U",
    ]
    .into_iter()
    .enumerate()
    {
        let row = catalog["cable_managers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == name)
            .unwrap();
        accessories.devices.push(Device {
            start: (i + 1) as u8,
            height: row["u_size"].as_u64().unwrap() as u8,
            kind: if row["blank"] == true {
                "Blanking panel"
            } else {
                "Cable manager"
            }
            .into(),
            name: name.into(),
            sku: row["model_sku"].as_str().unwrap().into(),
            package: "Vanilla".into(),
            version: String::new(),
            workshop: 0,
            cassettes: 0,
        });
    }
    let exact = (6 * 5 + 24 + 8) * crate::editor::UNITS;
    // Simulate the runner regenerating diag_marker on the extra checkout load.
    let float = save::cash(&original)? + 100 * crate::editor::UNITS;
    let marked = save::decode(save::edit_cash(&original, save::cash(&original)?)?)?;
    let funded = save::edit_cash(&marked, float)?;
    let source_marker = marked.with_test_marker()?;
    let prepared = save::decode(funded.clone())?;
    let mismatch = source_marker
        .check_rack_roundtrip(&prepared, false, false)
        .unwrap_err();
    assert!(mismatch.to_string().contains("diag_marker"));
    let checked = verify_world(&source_marker, prepared, &BTreeMap::new(), false)?;
    assert_eq!(
        checked.section("diag_marker")?,
        source_marker.section("diag_marker")?
    );
    assert_eq!(save::cash(&checked)?, float);
    assert_eq!(
        available_cash(&checked, float - save::cash(&original)?)?,
        save::cash(&original)?
    );
    let case = |amount: i64| -> Result<Order> {
        let mut order = make();
        order.devices = accessories.devices.clone();
        order.source = temp.path().join(format!("cost-{amount}.save"));
        let raw = save::edit_cash(&original, amount)?;
        order.hash = save::hash(&raw);
        write_new(&order.source, &raw)?;
        Ok(order)
    };
    assert!(case(exact - 1)?.review().is_err());
    let priced = case(exact)?.review()?;
    assert_eq!(priced.cost, exact);
    let output = save::read(&priced.publish()?)?;
    assert_eq!(save::cash(&output)?, 0);
    for key in ["cart", "deliveries"] {
        assert_eq!(output.section(key)?, original.section(key)?);
    }
    assert_eq!(
        output.section("cable_managers")?.as_array().unwrap().len(),
        8
    );
    let mut pending = make();
    pending.devices = accessories.devices;
    let mut shopper = Session::start(&game, temp.path())?;
    shopper.boot(json!(null), 7)?;
    shopper.send(json!({"Load":{"path":source}}))?;
    command(
        &mut shopper,
        json!({"CartAddItem":{"buy_id":"cable_manager:BP_Blank_1U","qty":1,"az_id":1}}),
    )?;
    pending.source = temp.path().join("shopping.save");
    shopper.save(&pending.source)?;
    drop(shopper);
    let cart_save = save::read(&pending.source)?;
    pending.hash = cart_save.source_hash;
    let shopping = pending.source.clone();
    assert!(
        pending
            .review()
            .err()
            .context("Expected cart protection")?
            .to_string()
            .contains("Empty the in-game cart")
    );
    assert_eq!(fs::read(shopping)?, cart_save.raw);
    let mut poor = make();
    poor.source = temp.path().join("poor.save");
    let low = save::edit_cash(&original, 1)?;
    poor.hash = save::hash(&low);
    write_new(&poor.source, &low)?;
    assert!(
        poor.review()
            .err()
            .unwrap()
            .to_string()
            .contains("Insufficient cash")
    );
    let mut changed = make();
    changed.racks = BTreeSet::from([2]);
    assert!(changed.review().is_err());
    Ok(())
}

#[test]
#[ignore = "Installed Rack Utilities, synthetic sandbox only"]
fn rack_accessory_mod_purchase() -> Result<()> {
    let game = PathBuf::from(std::env::var("NORYX_TEST_GAME")?);
    let temp = tempfile::tempdir_in(std::env::var("NORYX_TEST_ROOT")?)?;
    let root = PathBuf::from(std::env::var("NORYX_PREVIEW_PACKS")?);
    let package = crate::explorer::Catalog::scan(&[root])
        .packages
        .into_iter()
        .find(|p| p.pack.manifest.id == "com.noryx.rack.utilities")
        .context("Missing Rack Utilities")?;
    let mut devices = vec![];
    let mut expected = 0;
    for kind in ["Blanking panel", "Cable manager"] {
        let model = package
            .models
            .iter()
            .find(|m| m.category == kind && m.units == Some(1))
            .context("Missing rack accessory")?;
        expected += model.price_units.context("Missing price")?;
        devices.push(Device {
            start: devices.len() as u8 + 1,
            height: 1,
            kind: kind.into(),
            name: model.name.clone(),
            sku: model.id.clone(),
            package: package.pack.manifest.id.clone(),
            version: package.pack.manifest.version.clone(),
            workshop: package.workshop.unwrap_or_default(),
            cassettes: 0,
        });
    }
    let installed = vec![package.pack];
    let mut session = Session::start(&game, temp.path())?;
    session.boot(json!({"site":"small_colo","starting_cash_dollars":100000.,"difficulty":"normal","lock_churn":false,"tuning":{}}),7)?;
    command(&mut session, json!({"BuyRack":{"az_id":1}}))?;
    command(&mut session, json!({"InstallRack":{"rack_id":3,"slot":6}}))?;
    let source = temp.path().join("initial.save");
    session.save(&source)?;
    drop(session);
    let check = inspect(&source, 24, &installed, &game, &devices)?;
    let order = Order {
        approved: check.changes,
        allow_lua: false,
        source,
        hash: check.hash,
        game,
        installed,
        cache: temp.path().into(),
        devices,
        size: 24,
        racks: BTreeSet::from([3]),
        title: "Accessories".into(),
    };
    let review = order.review()?;
    assert_eq!(review.cost, expected);
    assert_eq!(review.prices.len(), 2);
    let output = save::read(&review.publish()?)?;
    assert_eq!(save::cash(&output)?, check.balance - expected);
    Ok(())
}

#[test]
#[ignore = "Installed Workshop hardware and disposable synthetic sandbox"]
fn rack_mod_purchase() -> Result<()> {
    let game = PathBuf::from(std::env::var("NORYX_TEST_GAME")?);
    let temp = tempfile::tempdir_in(std::env::var("NORYX_TEST_ROOT")?)?;
    let root = PathBuf::from(std::env::var("NORYX_PREVIEW_PACKS")?);
    let package = crate::explorer::Catalog::scan(&[root])
        .packages
        .into_iter()
        .find(|p| p.pack.manifest.id == "com.noryx.hardware.servers")
        .context("Missing Server Collection")?;
    let model = package
        .models
        .iter()
        .find(|m| m.category == "Server" && m.units == Some(1))
        .context("No server")?;
    let pack = &package.pack;
    packs::hardware_only(&pack.path, &pack.manifest)?;
    let active = packs::active(
        pack,
        &packs::validate(&crate::platform::validator(&game), pack)?,
    )?;
    let mut session = Session::start(&game, temp.path())?;
    session.boot(json!({"site":"small_colo","starting_cash_dollars":100000000.,"difficulty":"normal","lock_churn":false,"tuning":{}}),7)?;
    command(&mut session, json!({"BuyRack":{"az_id":1}}))?;
    command(&mut session, json!({"InstallRack":{"rack_id":3,"slot":6}}))?;
    let sample = temp.path().join("initial.save");
    session.save(&sample)?;
    drop(session);
    let source = temp.path().join("with-pack.save");
    write_new(&source, &save::add(&save::read(&sample)?, &[active])?)?;
    let saved = save::read(&source)?;
    let order = Order {
        approved: Changes::default(),
        allow_lua: false,
        source,
        hash: saved.source_hash,
        game,
        installed: vec![pack.clone()],
        cache: temp.path().into(),
        devices: vec![Device {
            start: 1,
            height: 1,
            kind: "Server".into(),
            name: model.name.clone(),
            sku: model.id.clone(),
            package: pack.manifest.id.clone(),
            version: pack.manifest.version.clone(),
            workshop: package.workshop.unwrap_or_default(),
            cassettes: 0,
        }],
        size: 24,
        racks: BTreeSet::from([3]),
        title: "Mod test".into(),
    };
    let mut order = order;
    let original = save::read(&sample)?;
    let check = inspect(&sample, 24, &order.installed, &order.game, &order.devices)?;
    assert_eq!(check.changes.lines.len(), 1);
    let available = check
        .targets
        .iter()
        .filter(|t| t.blocked.is_none())
        .map(|t| t.id)
        .collect::<Vec<_>>();
    assert_eq!(available, [3]);
    assert!(check.targets.iter().any(
        |t| t.size != order.size && t.blocked.as_deref().is_some_and(|why| why.contains("24U"))
    ));
    assert_eq!(check.balance, save::cash(&original)?);
    let unchanged = order.source.clone();
    order.source = sample.clone();
    order.hash = check.hash;
    let run = |order: &Order, approval: Changes| -> Result<Review> {
        Order {
            approved: approval,
            allow_lua: false,
            source: order.source.clone(),
            hash: order.hash.clone(),
            game: order.game.clone(),
            installed: order.installed.clone(),
            cache: order.cache.clone(),
            devices: order.devices.clone(),
            size: order.size,
            racks: order.racks.clone(),
            title: order.title.clone(),
        }
        .review()
    };
    assert!(run(&order, Changes::default()).is_err());
    let path = run(&order, check.changes)?.publish()?;
    let placed = save::read(&path)?;
    assert_eq!(placed.active[0].hash, saved.active[0].hash);
    assert_eq!(fs::read(&sample)?, original.raw);
    assert_eq!(fs::read(sibling(&path, ".source-backup"))?, original.raw);
    let mut old = saved.active[0].clone();
    old.hash = format!("sha256:{}", "0".repeat(64));
    for (version, expected) in [
        (&pack.manifest.version[..], "Hash mismatch"),
        ("999.0.0", "Downgrades"),
    ] {
        old.version = version.into();
        let bad = temp.path().join(format!("bad-{version}.save"));
        write_new(&bad, &save::add(&original, &[old.clone()])?)?;
        let problem = inspect(&bad, 24, &order.installed, &order.game, &order.devices)
            .err()
            .context("Expected invalid lock to fail")?;
        assert!(problem.to_string().contains(expected), "{problem}");
    }
    old.version = "0.0.1".into();
    let legacy = temp.path().join("older-registration.save");
    write_new(&legacy, &save::add(&original, &[old])?)?;
    let check = inspect(&legacy, 24, &order.installed, &order.game, &order.devices)?;
    assert!(check.changes.lines[0].starts_with("Update"));
    order.source = legacy.clone();
    order.hash = check.hash;
    let path = run(&order, check.changes)?.publish()?;
    assert_eq!(save::read(&path)?.active[0].version, pack.manifest.version);
    assert_eq!(
        fs::read(sibling(&path, ".source-backup"))?,
        fs::read(&legacy)?
    );
    assert_eq!(save::read(&legacy)?.source_hash, order.hash);
    order.source = unchanged;
    order.hash = save::read(&order.source)?.source_hash;
    assert_eq!(order.review()?.prices.len(), 1);
    Ok(())
}
