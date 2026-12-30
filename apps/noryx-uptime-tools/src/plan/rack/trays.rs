//! Buy only the additional MPO-T6 cassettes, preserving the included module.
use super::*;

pub(super) type Panels = BTreeMap<u64, u8>;

pub(super) fn quote(d: &Device, catalog: &Json, base: i64) -> Result<(i64, u8)> {
    if d.package != "Vanilla" || d.sku != "mpo_tray_1u6" || d.kind != "Patch panel" {
        ensure!(d.cassettes == 0, "Unexpected cassette configuration");
        return Ok((base, 0));
    }
    ensure!(d.cassettes < 32, "Invalid MPO-T6 layout");
    let mask = d.cassettes.max(1);
    let mut rows = catalog["modules"]
        .as_array()
        .context("Missing module catalog")?
        .iter()
        .filter(|m| {
            m["name"] == "MPO Cassette 8xLC"
                && m["family"] == "Cassette"
                && m["model_file"] == "mpo_cassette_16f"
        });
    let unit = rows
        .next()
        .and_then(crate::explorer::unit_price)
        .context("No cassette price")?;
    ensure!(rows.next().is_none(), "Ambiguous MPO cassette");
    let total = unit
        .checked_mul(i64::from(mask.count_ones() - 1))
        .and_then(|v| base.checked_add(v))
        .context("Cassette price overflow")?;
    Ok((total, mask))
}

fn inventory(s: &save::Save) -> Result<BTreeMap<u64, Value>> {
    let Value::Map(rows) = s.section("modules")? else {
        bail!("Unknown module inventory")
    };
    let mut out = BTreeMap::new();
    for (key, v) in rows {
        let id = key.as_u64().context("Unknown module ID")?;
        ensure!(
            v["id"].as_u64() == Some(id) && out.insert(id, v).is_none(),
            "Ambiguous module ID"
        );
    }
    Ok(out)
}

// Never remove existing modules. Verify both immediately after purchase and on reload.
pub(super) fn verify(
    before: &save::Save,
    after: &save::Save,
    panels: &Panels,
) -> Result<BTreeMap<u64, u64>> {
    let mut added = inventory(after)?;
    for (id, m) in inventory(before)? {
        ensure!(
            added.remove(&id).as_ref() == Some(&m),
            "Existing module changed during placement"
        );
    }
    let next = before
        .section("next_module_id")?
        .as_u64()
        .context("No module counter")?;
    ensure!(
        next.checked_add(added.len() as u64)
            .context("Module overflow")?
            == after
                .section("next_module_id")?
                .as_u64()
                .context("Unknown module counter")?,
        "Unexpected module counter"
    );
    let mut remaining = panels.clone();
    let mut included = BTreeMap::new();
    for (i, (id, m)) in added.into_iter().enumerate() {
        let mount = &m["mount"];
        let owner = mount["owner"]["PatchPanel"]
            .as_u64()
            .context("Missing cassette owner")?;
        let bits = remaining
            .get_mut(&owner)
            .context("Unexpected module owner")?;
        let slot = mount["slot"].as_u64().context("Missing cassette slot")?;
        ensure!(
            id == next + i as u64
                && m["inv"].as_str() == Some("Mounted")
                && mount["family"].as_str() == Some("Cassette")
                && m["sku"]["name"].as_str() == Some("MPO Cassette 8xLC")
                && slot < 5
                && *bits & (1 << slot) != 0,
            "Unexpected MPO-T6 cassette or position"
        );
        *bits &= !(1 << slot);
        if slot == 0 {
            included.insert(owner, id);
        }
    }
    ensure!(
        remaining.values().all(|v| *v == 0),
        "Missing MPO-T6 cassette"
    );
    Ok(included)
}
pub(super) fn fit(
    session: &mut Session,
    before: &save::Save,
    panels: &Panels,
    zones: &BTreeMap<u64, u64>,
    path: &Path,
) -> Result<()> {
    session.save(path)?;
    let initial = panels.keys().map(|id| (*id, 1)).collect();
    let included = verify(before, &save::read(path)?, &initial)?;
    for (&id, &mask) in panels {
        let az = zones.get(&id).context("Missing panel zone")?;
        let device = json!({"kind":"PatchPanel","id":id});
        let first = mask.trailing_zeros();
        if first != 0 {
            let module = included.get(&id).context("Missing included cassette")?;
            command(session, json!({"RemoveModule":{"module_id":module}}))?;
            command(
                session,
                json!({"InstallModule":{"module_id":module,"device":device,"family":"Cassette","slot":first}}),
            )?;
        }
        for slot in first + 1..5 {
            if mask & (1 << slot) == 0 {
                continue;
            }
            let buy = command(
                session,
                json!({"BuyModule":{"sku_name":"MPO Cassette 8xLC","az_id":az}}),
            )?;
            let delivery = buy["created"][0]["Delivery"]
                .as_u64()
                .context("Missing cassette delivery")?;
            command(
                session,
                json!({"InstallBoxedModule":{"delivery_id":delivery,"device":device,"family":"Cassette","slot":slot}}),
            )?;
        }
    }
    Ok(())
}
