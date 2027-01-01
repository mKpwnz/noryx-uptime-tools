//! Creates only new sandbox worlds from native SDK templates. Existing saves are never inputs.
mod profiles;

use crate::{native::Session, progress::Reporter, save};
use anyhow::{Context, Result, ensure};
use rmpv::Value as Msg;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    io::{Cursor, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Site {
    pub id: String,
    pub name: String,
    pub default_edd: String,
    pub rack_depth_m: f64,
    pub rack_capacity_u: u64,
    pub template: PathBuf,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Edd {
    pub name: String,
    pub wan_ports: u64,
    pub chassis_depth_m: f64,
    pub rack_units: u64,
    pub max_gbps: u64,
    pub starting_line: String,
    pub starting_gbps: f64,
    pub upgrades: Vec<Line>,
    pub template: PathBuf,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Line {
    pub name: String,
    pub gbps: f64,
    pub monthly_dollars: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Options {
    pub sites: Vec<Site>,
    pub edds: Vec<Edd>,
    pub game_version: String,
    #[serde(default)]
    pub profile_warning: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Request {
    pub title: String,
    pub site: String,
    pub edd: String,
    pub cash: f64,
    pub seed: u64,
}

pub fn workspace(cache: &Path) -> Result<PathBuf> {
    fs::create_dir_all(cache)?;
    save::regular_path(cache)?;
    let path = cache.join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&path)?;
    Ok(path)
}

fn field<'a>(value: &'a Msg, key: &str) -> Result<&'a Msg> {
    value
        .as_map()
        .and_then(|map| {
            map.iter()
                .find(|(name, _)| name.as_str() == Some(key))
                .map(|(_, value)| value)
        })
        .with_context(|| format!("Native save field {key} missing"))
}

fn set(value: &mut Msg, key: &str, replacement: Msg) -> Result<()> {
    let map = map_mut(value).context("Expected native map")?;
    let (_, target) = map
        .iter_mut()
        .find(|(name, _)| name.as_str() == Some(key))
        .with_context(|| format!("Native field {key} missing"))?;
    *target = replacement;
    Ok(())
}

fn number(value: &Msg) -> Result<f64> {
    value
        .as_f64()
        .or_else(|| value.as_u64().map(|value| value as f64))
        .context("Expected native number")
}

fn world(path: &Path) -> Result<Msg> {
    let bytes = save::bounded_read(path, save::MAX_SAVE)?;
    save::read(path)?;
    Ok(rmpv::decode::read_value(&mut Cursor::new(&bytes[5..]))?)
}

fn first_edd(value: &Msg) -> Result<&Msg> {
    let edds = field(value, "edds")?
        .as_array()
        .context("Expected native EDD list")?;
    ensure!(
        edds.len() == 1,
        "This game build does not provide one starter EDD"
    );
    Ok(&edds[0])
}

fn boot_overrides(site: &str, cash: f64) -> Value {
    json!({"site":site,"starting_cash_dollars":cash,"difficulty":"normal","lock_churn":false,"tuning":{}})
}

pub fn options(game: &Path, cache: &Path, progress: Reporter<'_>) -> Result<Options> {
    let folder = workspace(cache)?;
    crate::progress::phase(
        progress,
        "catalog",
        "Reading native sandbox maps and line catalog",
    );
    let mut discovery = Session::start(game, &folder)?;
    let catalog = discovery.boot(Value::Null, 7)?;
    let game_version = discovery.hello["engine_version"]
        .as_str()
        .context("Missing engine version")?
        .to_owned();
    let sites = catalog["sites"]
        .as_array()
        .context("Native site catalog unavailable")?;
    let lines = catalog["uplinks"]
        .as_array()
        .context("Native line catalog unavailable")?;
    ensure!(
        !sites.is_empty() && sites.len() <= 32 && lines.len() <= 128,
        "Unsupported native catalog size"
    );
    let mut result = Options {
        sites: Vec::new(),
        edds: Vec::new(),
        game_version,
        profile_warning: None,
    };
    crate::progress::phase(
        progress,
        "templates",
        "Reading starter EDD templates for each native map",
    );
    for (index, site) in sites.iter().enumerate() {
        let id = site["id"].as_str().context("Native site ID missing")?;
        let name = site["display_name"].as_str().unwrap_or(id).to_owned();
        progress(&format!(
            "Reading {name}: native EDD, start line and compatible upgrades"
        ));
        let job = folder.join(format!("site-{index}"));
        fs::create_dir(&job)?;
        let mut session = Session::start(game, &job)?;
        session.boot(boot_overrides(id, 100000.), 7)?;
        let template = job.join("template.save");
        session.save(&template)?;
        let data = world(&template)?;
        let edd = profile(&data, template.clone(), lines)?;
        result.sites.push(Site {
            id: id.into(),
            name,
            default_edd: edd.name.clone(),
            rack_depth_m: number(field(
                &field(&data, "racks")?.as_array().context("Racks missing")?[0],
                "depth_m",
            )?)?,
            rack_capacity_u: field(
                &field(&data, "racks")?.as_array().context("Racks missing")?[0],
                "capacity_u",
            )?
            .as_u64()
            .context("Rack height missing")?,
            template,
        });
        if !result.edds.iter().any(|old| old.name == edd.name) {
            result.edds.push(edd);
        }
    }
    crate::progress::phase(progress, "extra", "Reading additional native EDDs");
    if let Err(error) = profiles::additional(game, &folder, lines, &mut result, progress) {
        result.profile_warning = Some(format!("Optional EDD profile unavailable: {error:#}"));
    }
    Ok(result)
}

fn profile(data: &Msg, template: PathBuf, lines: &[Value]) -> Result<Edd> {
    let edd = first_edd(data)?;
    let sku = field(edd, "sku")?;
    let mut wan_ports = 0;
    let mut max_gbps = 0;
    let groups = field(sku, "ports")?
        .as_array()
        .context("EDD port groups missing")?;
    ensure!(groups.len() <= 32, "Too many EDD port groups");
    for group in groups {
        if field(group, "role")?.as_str() == Some("Wan") {
            wan_ports += field(group, "count")?
                .as_u64()
                .context("Invalid WAN count")?;
            max_gbps = max_gbps.max(
                field(group, "link_capacity_gbps")?
                    .as_u64()
                    .context("Invalid WAN capacity")?,
            );
        }
    }
    ensure!(
        wan_ports > 0 && wan_ports <= 64 && max_gbps > 0,
        "Unsupported EDD WAN shape"
    );
    let uplink = field(edd, "uplinks")?
        .as_array()
        .and_then(|rows| rows.first())
        .context("Native starting line missing")?;
    let starting_gbps = number(field(uplink, "link_capacity_gbps")?)?;
    let upgrades = lines
        .iter()
        .filter_map(|line| {
            let gbps = line["link_capacity_gbps"].as_f64()?;
            (gbps > starting_gbps && gbps <= max_gbps as f64).then(|| Line {
                name: line["name"].as_str().unwrap_or("").to_owned(),
                gbps,
                monthly_dollars: line["monthly_cost_dollars"].as_f64().unwrap_or(0.),
            })
        })
        .collect();
    Ok(Edd {
        name: field(sku, "name")?
            .as_str()
            .context("EDD name missing")?
            .into(),
        wan_ports,
        chassis_depth_m: number(field(sku, "chassis_depth_m")?)?,
        rack_units: field(sku, "form")
            .ok()
            .and_then(|form| field(form, "Rack").ok())
            .and_then(|rack| field(rack, "u_size").ok())
            .and_then(Msg::as_u64)
            .unwrap_or(1),
        max_gbps,
        starting_line: field(uplink, "name")?
            .as_str()
            .context("Line name missing")?
            .into(),
        starting_gbps,
        upgrades,
        template,
    })
}

fn fresh(value: &Msg) -> Result<()> {
    ensure!(
        field(value, "scenario_id")?.as_str() == Some("sandbox")
            && field(value, "now")?.as_u64() == Some(0),
        "Only a new native sandbox can be customized"
    );
    fresh_equipment(value)
}

fn fresh_equipment(value: &Msg) -> Result<()> {
    for name in ["customers", "units", "switches", "gateways", "deliveries"] {
        ensure!(
            matches!(field(value, name)?, Msg::Array(values) if values.is_empty())
                || matches!(field(value, name)?, Msg::Map(values) if values.is_empty()),
            "Native sandbox is not empty: {name}"
        );
    }
    ensure!(
        field(field(value, "pool")?, "hosts")?
            .as_array()
            .is_some_and(Vec::is_empty),
        "Native sandbox contains starter hosts"
    );
    let ports = field(value, "ports")?
        .as_map()
        .context("Native ports missing")?;
    validate_starter_ports(ports)?;
    ensure!(
        field(first_edd(value)?, "id")?.as_u64() == Some(1),
        "Unexpected starter EDD identity"
    );
    Ok(())
}

fn validate_starter_ports(ports: &[(Msg, Msg)]) -> Result<()> {
    // The native port index is u16. Large EDD profiles can exceed 128 ports.
    ensure!(
        ports.len() <= usize::from(u16::MAX) + 1,
        "Starter port index space exhausted"
    );
    let mut ids = std::collections::BTreeSet::new();
    for (id, port) in ports {
        let id = id.as_u64().context("Invalid starter port ID")?;
        ensure!(ids.insert(id), "Duplicate starter port ID {id}");
        ensure!(
            field(port, "index")?
                .as_u64()
                .is_some_and(|index| u16::try_from(index).is_ok()),
            "Invalid starter port index for port {id}"
        );
        ensure!(
            field(field(port, "owner")?, "Edd")?.as_u64() == Some(1),
            "Port {id} does not belong to the starter EDD"
        );
    }
    Ok(())
}

// Current runners store routing on the cable. Preserve the target map's
// original feed and strip. Wall racks have no starter cable at all.
fn native_power(target: &mut Msg, profile: &Msg, replacement: Msg, mut ports: Msg) -> Result<()> {
    let mut cables = field(target, "cables")?.clone();
    let rows = array_mut(&mut cables).context("Unknown cable layout")?;
    ensure!(rows.len() <= 1, "Unexpected starter cabling");
    let mut wired = false;
    for (id, port) in map_mut(&mut ports).context("Missing EDD ports")? {
        let wire = !wired && !rows.is_empty() && field(port, "kind")?.as_str() == Some("Power");
        let mut connections = vec![];
        if wire {
            let cable = &mut rows[0];
            ensure!(
                field(cable, "kind")?.as_str() == Some("Power")
                    && field(cable, "id")?.as_u64() == Some(1),
                "Unexpected native power feed"
            );
            let mut a = field(cable, "a")?.clone();
            let mut endpoint = field(&a, "EddPort")?.clone();
            ensure!(
                field(&endpoint, "edd_id")?.as_u64() == Some(1),
                "Unexpected EDD endpoint"
            );
            set(&mut endpoint, "port", field(port, "index")?.clone())?;
            set(&mut a, "EddPort", endpoint)?;
            set(cable, "a", a)?;
            let previous = field(cable, "a_port")?.clone();
            let mut route = field(cable, "route")?.clone();
            let anchors = array_mut(&mut route).context("Unknown power route")?;
            ensure!(
                anchors.len() == 2
                    && field(&anchors[0], "Port")? == &previous
                    && field(&anchors[1], "Strip")?.is_map(),
                "Unknown power route anchors"
            );
            set(&mut anchors[0], "Port", id.clone())?;
            set(cable, "route", route)?;
            set(cable, "a_port", id.clone())?;
            connections.push(Msg::from(1u64));
            wired = true;
        }
        set(port, "connected", Msg::Array(connections))?;
        set(port, "state", Msg::from(if wire { "Up" } else { "Down" }))?;
    }
    ensure!(rows.is_empty() || wired, "EDD power connection missing");
    set(target, "edds", Msg::Array(vec![replacement]))?;
    set(target, "ports", ports)?;
    set(
        target,
        "next_port_id",
        field(profile, "next_port_id")?.clone(),
    )?;
    set(target, "cables", cables)
}

fn configure_edd(target: &mut Msg, profile_world: &Msg, edd: &Edd, all: &Options) -> Result<()> {
    fresh(target)?;
    fresh_equipment(profile_world)?;
    let old = first_edd(target)?.clone();
    let mut replacement = first_edd(profile_world)?.clone();
    set(
        &mut replacement,
        "placement",
        field(&old, "placement")?.clone(),
    )?;
    let racks = field(target, "racks")?
        .as_array()
        .context("No map fixture rack")?;
    ensure!(racks.len() == 1, "Unsupported starter rack layout");
    let fixture = &racks[0];
    let depth = number(field(fixture, "depth_m")?)?;
    ensure!(
        number(field(field(&replacement, "sku")?, "chassis_depth_m")?)? <= depth + 0.00001,
        "EDD does not fit the map fixture"
    );
    let capacity = field(fixture, "capacity_u")?
        .as_u64()
        .context("Rack capacity missing")?;
    ensure!(
        edd.rack_units > 0 && edd.rack_units <= capacity,
        "EDD exceeds rack height"
    );
    let mut placement = field(&replacement, "placement")?.clone();
    if let Ok(rack) = field(&placement, "Rack") {
        let mut rack = rack.clone();
        set(
            &mut rack,
            "start_u",
            Msg::from(capacity - edd.rack_units + 1),
        )?;
        set(&mut placement, "Rack", rack)?;
        set(&mut replacement, "placement", placement)?;
    }
    let mut ports = field(profile_world, "ports")?.clone();
    if field(fixture, "threads").is_err() {
        return native_power(target, profile_world, replacement, ports);
    }
    let power = map_mut(&mut ports)
        .context("Ports missing")?
        .iter_mut()
        .find(|(_, port)| field(port, "kind").is_ok_and(|kind| kind.as_str() == Some("Power")))
        .context("EDD power port missing")?;
    let power_id = power.0.clone();
    set(&mut power.1, "connected", Msg::Array(vec![Msg::from(1u64)]))?;
    set(&mut power.1, "state", Msg::from("Up"))?;
    let source_world = all
        .sites
        .iter()
        .find_map(|site| {
            world(&site.template).ok().filter(|value| {
                field(value, "cables")
                    .ok()
                    .and_then(Msg::as_array)
                    .is_some_and(|cables| !cables.is_empty())
            })
        })
        .context("Native power cable template unavailable")?;
    let mut cable = field(&source_world, "cables")?
        .as_array()
        .and_then(|cables| cables.first())
        .context("Native power cable missing")?
        .clone();
    let mut fixture = fixture.clone();
    let source_rack = field(&source_world, "racks")?
        .as_array()
        .and_then(|racks| racks.first())
        .context("Native power routing missing")?;
    let mut routing = field(source_rack, "threads")?
        .as_array()
        .and_then(|threads| threads.first())
        .context("Native power routing missing")?
        .clone();
    let anchors = map_mut(&mut routing)
        .and_then(|map| {
            map.iter_mut()
                .find(|(key, _)| key.as_str() == Some("anchors"))
        })
        .and_then(|(_, value)| array_mut(value))
        .context("Native cable anchors missing")?;
    ensure!(anchors.len() <= 16, "Too many cable anchors");
    for anchor in anchors {
        if field(anchor, "Port").is_ok() {
            set(anchor, "Port", power_id.clone())?;
        }
        if let Ok(band) = field(anchor, "StripBand") {
            let mut band = band.clone();
            set(&mut band, "u_band", field(&fixture, "capacity_u")?.clone())?;
            set(anchor, "StripBand", band)?;
        }
    }
    set(&mut fixture, "threads", Msg::Array(vec![routing]))?;
    set(
        &mut cable,
        "a",
        Msg::Map(vec![(
            Msg::from("EddPort"),
            Msg::Map(vec![
                (Msg::from("edd_id"), Msg::from(1u64)),
                (Msg::from("port"), Msg::from(edd.wan_ports)),
            ]),
        )]),
    )?;
    set(&mut cable, "a_port", power_id)?;
    set(
        &mut cable,
        "b",
        Msg::Map(vec![(
            Msg::from("RackPower"),
            Msg::Map(vec![
                (Msg::from("rack_id"), field(&fixture, "id")?.clone()),
                (Msg::from("feed"), Msg::from(0u64)),
            ]),
        )]),
    )?;
    set(target, "racks", Msg::Array(vec![fixture]))?;
    set(target, "edds", Msg::Array(vec![replacement]))?;
    set(target, "ports", ports)?;
    set(
        target,
        "next_port_id",
        field(profile_world, "next_port_id")?.clone(),
    )?;
    set(target, "cables", Msg::Array(vec![cable]))?;
    set(target, "next_cable_id", Msg::from(2u64))?;
    Ok(())
}

fn bind_progression(target: &mut Msg, site_id: &str, edd: &Edd) -> Result<()> {
    let mut progression = field(target, "progression")?.clone();
    let rows = map_mut(&mut progression)
        .and_then(|map| {
            map.iter_mut()
                .find(|(name, _)| name.as_str() == Some("steps"))
        })
        .and_then(|(_, value)| array_mut(value))
        .context("Native sandbox progression missing")?;
    ensure!(rows.len() <= 32, "Too many progression steps");
    let step = rows
        .iter_mut()
        .find(|row| field(row, "site").is_ok_and(|id| id.as_str() == Some(site_id)))
        .context("Native sandbox step missing")?;
    set(
        step,
        "edd",
        Msg::Map(vec![
            (Msg::from("sku"), Msg::from(edd.name.clone())),
            (
                Msg::from("uplinks"),
                Msg::Array(vec![Msg::from(edd.starting_line.clone())]),
            ),
        ]),
    )?;
    set(target, "progression", progression)
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new().create_new(true).write(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    ensure!(fs::read(path)? == bytes, "Sandbox file verification failed");
    Ok(())
}

pub fn create(
    game: &Path,
    cache: &Path,
    saves: &Path,
    options: &Options,
    request: &Request,
    progress: Reporter<'_>,
) -> Result<PathBuf> {
    ensure!(
        !request.title.trim().is_empty()
            && request.title.chars().count() <= 100
            && !request.title.chars().any(char::is_control),
        "Choose a title of 1–100 characters"
    );
    ensure!(
        request.cash.is_finite() && request.cash >= 0. && request.cash <= 1_000_000_000.,
        "Starting cash must be between 0 and 1 billion dollars"
    );
    ensure!(
        request.edd != "MMR EDD",
        "MMR EDD (16×400G) is unavailable because of an in-game issue. Choose another EDD."
    );
    let site = options
        .sites
        .iter()
        .find(|site| site.id == request.site)
        .context("Choose a current native map")?;
    let edd = options
        .edds
        .iter()
        .find(|edd| edd.name == request.edd)
        .context("Choose a current native EDD")?;
    let job = workspace(cache)?;
    crate::progress::phase(
        progress,
        "create",
        "Creating a new empty native sandbox with the chosen map and starting cash",
    );
    let mut session = Session::start(game, &job)?;
    session.boot(boot_overrides(&site.id, request.cash), request.seed)?;
    let original = job.join("native.save");
    session.save(&original)?;
    let mut data = world(&original)?;
    crate::progress::phase(
        progress,
        "configure",
        "Applying the selected EDD, start line and compatible upgrades",
    );
    configure_edd(&mut data, &world(&edd.template)?, edd, options)?;
    bind_progression(&mut data, &site.id, edd)?;
    let thread = uuid::Uuid::new_v4().to_string();
    set(&mut data, "thread_id", Msg::from(thread.clone()))?;
    let mut mods = field(&data, "mods")?.clone();
    set(&mut mods, "gameplay_modded_ever", Msg::Boolean(true))?;
    set(&mut data, "mods", mods)?;
    let native = save::bounded_read(&original, save::MAX_SAVE)?;
    let mut bytes = native[..5].to_vec();
    rmpv::encode::write_value(&mut bytes, &data)?;
    let configured = job.join("configured.save");
    write_new(&configured, &bytes)?;
    progress(&format!(
        "Binding {} to {} and {} compatible upgrades",
        edd.name,
        edd.starting_line,
        edd.upgrades.len()
    ));
    let verified = job.join("verified.save");
    crate::progress::phase(
        progress,
        "reload",
        "Reloading the configured sandbox in the native engine",
    );
    session.reload_and_save(&configured, &verified)?;
    verify(&world(&verified)?, request, edd)?;
    progress("Native reload passed: empty world, cash, EDD ports and upgrade limits verified");
    crate::progress::phase(
        progress,
        "publish",
        "Writing the new native save, title and receipt",
    );
    fs::create_dir_all(saves)?;
    save::regular_path(saves)?;
    let slot = format!("noryx-sandbox-{thread}");
    let output = saves.join(format!("{slot}.save"));
    write_new(&output, &save::bounded_read(&verified, save::MAX_SAVE)?)?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let metadata = json!({"meta_version":3,"save_version":session.hello["save_version"],"slot":slot,"note":request.title,
        "thread_id":thread,"scenario_id":"sandbox","scenario_title":"Sandbox","site":site.name,"cash":request.cash,
        "day":1,"saved_at":timestamp,"kind":"manual","customers":0});
    write_new(
        &output.with_extension("meta.json"),
        &serde_json::to_vec_pretty(&metadata)?,
    )?;
    let receipt = json!({"tool":"NORYX | Uptime Tools","version":env!("CARGO_PKG_VERSION"),"request":request,
        "edd":edd.name,"starting_line":edd.starting_line,"upgrades":edd.upgrades,"game_version":options.game_version,
        "native_reload_verified":true,"existing_saves_untouched":true,"fixed_map_fixtures_retained":true,"output_sha256":save::hash(&fs::read(&output)?)});
    write_new(
        &output.with_extension("creation.json"),
        &serde_json::to_vec_pretty(&receipt)?,
    )?;
    crate::progress::phase(
        progress,
        "register",
        "Backing up the run index and registering the new sandbox",
    );
    register_thread(
        saves,
        &output,
        &thread,
        &request.title,
        timestamp,
        "sandbox",
        "Sandbox",
    )?;
    progress("New sandbox saved and ready to load in Uptime");
    Ok(output)
}

fn verify(data: &Msg, request: &Request, edd: &Edd) -> Result<()> {
    fresh(data)?;
    ensure!(
        field(data, "current_site")?.as_str() == Some(&request.site),
        "Native map differs from selection"
    );
    ensure!(
        (number(field(data, "cash")?)? / 100_000_000. - request.cash).abs() < 0.01,
        "Native starting cash differs"
    );
    let current = first_edd(data)?;
    ensure!(
        field(field(current, "sku")?, "name")?.as_str() == Some(&edd.name),
        "Native EDD differs"
    );
    let uplink = field(current, "uplinks")?
        .as_array()
        .and_then(|rows| rows.first())
        .context("Starting line lost")?;
    ensure!(
        field(uplink, "name")?.as_str() == Some(&edd.starting_line),
        "Native start line differs"
    );
    let actual = profile(data, PathBuf::new(), &[])?;
    ensure!(
        actual.wan_ports == edd.wan_ports && actual.max_gbps == edd.max_gbps,
        "Native EDD ports differ"
    );
    ensure!(
        field(field(data, "mods")?, "gameplay_modded_ever")?.as_bool() == Some(true),
        "Custom sandbox modded marker lost"
    );
    Ok(())
}

fn map_mut(value: &mut Msg) -> Option<&mut Vec<(Msg, Msg)>> {
    if let Msg::Map(values) = value {
        Some(values)
    } else {
        None
    }
}

fn array_mut(value: &mut Msg) -> Option<&mut Vec<Msg>> {
    if let Msg::Array(values) = value {
        Some(values)
    } else {
        None
    }
}

pub(crate) fn register_thread(
    saves: &Path,
    destination: &Path,
    id: &str,
    title: &str,
    timestamp: u64,
    scenario: &str,
    scenario_title: &str,
) -> Result<()> {
    let index = saves.join("threads.json");
    let before = if index.exists() {
        Some(save::bounded_read(&index, 2 * 1024 * 1024)?)
    } else {
        None
    };
    let mut document: Value = if let Some(bytes) = &before {
        serde_json::from_slice(bytes)?
    } else {
        json!({"version":1,"threads":{}})
    };
    let threads = document["threads"].as_object_mut().context(
        "Unsupported thread index; new files were saved but run-name registration failed",
    )?;
    ensure!(!threads.contains_key(id), "Thread ID already exists");
    threads.insert(id.to_owned(), json!({"name":title,"scenario_id":scenario,"scenario_title":scenario_title,"created_at":timestamp,"last_played_at":timestamp}));
    let temporary = saves.join(format!("threads.noryx-{id}.json"));
    write_new(&temporary, &serde_json::to_vec_pretty(&document)?)?;
    if let Some(bytes) = &before {
        write_new(&destination.with_extension("threads-backup.json"), bytes)?;
        ensure!(
            save::bounded_read(&index, 2 * 1024 * 1024)? == *bytes,
            "Run index changed during creation; new save is preserved, refresh before retrying"
        );
    } else {
        ensure!(
            !index.exists(),
            "Run index appeared during creation; new save is preserved"
        );
    }
    fs::rename(&temporary, &index).context("New save written, but run-name registration failed")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edd_profile_derives_only_faster_compatible_lines() {
        let data = rmpv::ext::to_value(json!({"edds":[{"sku":{"name":"Test EDD","chassis_depth_m":0.4,"form":{"Rack":{"u_size":1}},"ports":[{"role":"Wan","count":4,"link_capacity_gbps":200}]},
            "uplinks":[{"name":"Metro Ethernet","link_capacity_gbps":25}]}]})).unwrap();
        let lines = vec![
            json!({"name":"Slow","link_capacity_gbps":10}),
            json!({"name":"Fits","link_capacity_gbps":100}),
            json!({"name":"Too fast","link_capacity_gbps":400}),
        ];
        let result = profile(&data, PathBuf::new(), &lines).unwrap();
        assert_eq!(result.wan_ports, 4);
        assert_eq!(result.upgrades.len(), 1);
        assert_eq!(result.upgrades[0].name, "Fits");
        assert_eq!(result.starting_line, "Metro Ethernet");
    }

    #[test]
    fn large_starter_edd_checks_every_port() {
        let mut ports: Vec<_> = (0..256u64)
            .map(|i| {
                (
                    Msg::from(i + 1),
                    rmpv::ext::to_value(json!({"owner":{"Edd":1},"index":i})).unwrap(),
                )
            })
            .collect();
        validate_starter_ports(&ports).unwrap();
        ports[255].0 = Msg::from(1u64);
        assert!(validate_starter_ports(&ports).is_err());
        ports[255].0 = Msg::from(256u64);
        ports[255].1 = rmpv::ext::to_value(json!({"owner":{"Edd":2},"index":255})).unwrap();
        assert!(validate_starter_ports(&ports).is_err());
        ports[255].1 = rmpv::ext::to_value(json!({"owner":{"Edd":1},"index":65536})).unwrap();
        assert!(validate_starter_ports(&ports).is_err());
    }

    #[test]
    fn invalid_starting_cash_is_rejected_before_native_or_file_work() {
        let options = Options {
            sites: vec![],
            edds: vec![],
            game_version: "test".into(),
            profile_warning: None,
        };
        for cash in [-1., f64::NAN, f64::INFINITY, 1_000_000_001.] {
            let request = Request {
                title: "Test".into(),
                site: "".into(),
                edd: "".into(),
                cash,
                seed: 0,
            };
            let result = create(
                Path::new(""),
                Path::new(""),
                Path::new(""),
                &options,
                &request,
                &|_| {},
            );
            assert!(result.unwrap_err().to_string().contains("Starting cash"));
        }
    }
    #[test]
    fn mmr_is_refused_before_any_native_session_or_write() {
        let options = Options {
            sites: vec![],
            edds: vec![],
            game_version: "test".into(),
            profile_warning: None,
        };
        let request = Request {
            title: "Test".into(),
            site: "campus".into(),
            edd: "MMR EDD".into(),
            cash: 100000.,
            seed: 1,
        };
        let error = create(
            Path::new(""),
            Path::new(""),
            Path::new(""),
            &options,
            &request,
            &|_| {},
        )
        .unwrap_err();
        assert!(error.to_string().contains("MMR EDD"));
    }
}
