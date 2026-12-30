//! Native cart orders. Keep the pack identity and never use a player's deliveries.
use super::*;

pub(super) fn bundle(kind: &str) -> bool {
    matches!(kind, "Blanking panel" | "Cable manager")
}

struct Line {
    count: i64,
    unit: i64,
    size: i64,
    delivery: Option<u64>,
    remaining: i64,
}
#[derive(Default)]
pub(super) struct Cart {
    lines: BTreeMap<(u64, String), Line>,
    version: u64,
    pub(super) excess: i64,
    credit: i64,
    mounted: Vec<(String, u8)>,
    pub(super) purchased: usize,
}

impl Cart {
    pub(super) fn quote(
        devices: &[Device],
        targets: &[Target],
        catalog: &Json,
        before: &save::Save,
    ) -> Result<Self> {
        let mut cart = Self::default();
        for target in targets {
            for d in devices
                .iter()
                .filter(|d| bundle(&d.kind) && !target.matched.contains(&d.start))
            {
                let row = pick(catalog, "cable_managers", d)?;
                let name = row["name"]
                    .as_str()
                    .context("Missing cable accessory SKU")?;
                let unit =
                    crate::explorer::unit_price(row).context("Cannot verify accessory price")?;
                let size = row["pack_units"]
                    .as_i64()
                    .filter(|v| (1..=1000).contains(v))
                    .context("Unknown pack size")?;
                ensure!(
                    row["blank"].as_bool() == Some(d.kind == "Blanking panel"),
                    "Accessory type changed for {}",
                    d.name
                );
                let line = cart
                    .lines
                    .entry((target.az, name.to_owned()))
                    .or_insert(Line {
                        count: 0,
                        unit,
                        size,
                        delivery: None,
                        remaining: 0,
                    });
                line.count += 1;
                cart.mounted.push((name.to_owned(), d.start));
            }
        }
        if !cart.lines.is_empty() {
            let original = before.section("cart")?;
            ensure!(
                original["lines"].as_array().is_some_and(Vec::is_empty),
                "Empty the in-game cart before placing bundled accessories. Your cart was preserved."
            );
            cart.version = original["version"]
                .as_u64()
                .context("Missing cart version")?;
            for line in cart.lines.values() {
                let unused = (line.size - line.count % line.size) % line.size;
                cart.excess = unused
                    .checked_mul(line.unit)
                    .and_then(|v| cart.excess.checked_add(v))
                    .context("Accessory price exceeds limit")?;
            }
        }
        Ok(cart)
    }

    pub(super) fn delivery(&mut self, session: &mut Session, name: &str, az: u64) -> Result<u64> {
        let line = self
            .lines
            .get_mut(&(az, name.to_owned()))
            .context("Accessory not quoted")?;
        if line.remaining == 0 {
            command(
                session,
                json!({"CartAddItem":{"buy_id":format!("cable_manager:{name}"),"qty":1,"az_id":az}}),
            )?;
            self.version = self
                .version
                .checked_add(1)
                .context("Cart version overflow")?;
            let order = command(
                session,
                json!({"PurchaseCart":{"cart_version":self.version,"az_id":az}}),
            )?;
            self.version = self
                .version
                .checked_add(1)
                .context("Cart version overflow")?;
            ensure!(
                order["created"].as_array().is_some_and(|v| v.len() == 1),
                "Unexpected accessory deliveries"
            );
            line.delivery = Some(
                order["created"][0]["Delivery"]
                    .as_u64()
                    .context("Missing pack delivery")?,
            );
            line.remaining = line.size;
            self.purchased += 1;
        }
        line.remaining -= 1;
        line.count -= 1;
        line.delivery.context("Missing delivery")
    }

    pub(super) fn return_unused(&mut self, session: &mut Session) -> Result<()> {
        for line in self.lines.values() {
            ensure!(line.count == 0, "Incomplete accessory order");
            if line.remaining == 0 {
                continue;
            }
            let delivery = line.delivery.context("Missing return delivery")?;
            let result = command(
                session,
                json!({"SellBoxedDelivery":{"delivery_id":delivery}}),
            )?;
            let credit = result["msg_args"]
                .as_array()
                .and_then(|args| args.iter().find(|arg| arg["key"] == "credit"))
                .and_then(|arg| arg["number"].as_f64())
                .context("Missing native return amount")?;
            let refund = (credit * crate::editor::UNITS as f64).round() as i64;
            ensure!(
                credit.is_finite()
                    && credit >= 0.
                    && refund
                        <= line
                            .unit
                            .checked_mul(line.remaining)
                            .context("Return overflow")?,
                "Invalid return amount"
            );
            self.credit = self
                .credit
                .checked_add(refund)
                .context("Return credit overflow")?;
        }
        Ok(())
    }

    pub(super) fn verify_accessories(&self, before: &save::Save, saved: &save::Save) -> Result<()> {
        let old_devices = before.section("cable_managers")?;
        let devices = saved.section("cable_managers")?;
        let old = old_devices
            .as_array()
            .context("Unsupported accessory inventory")?;
        let rows = devices.as_array().context("Missing accessory inventory")?;
        let count = u64::try_from(self.mounted.len())?;
        let first = before
            .section("next_cable_manager_id")?
            .as_u64()
            .context("Unknown accessory counter")?;
        ensure!(
            rows.starts_with(old)
                && rows.len() - old.len() == self.mounted.len()
                && saved.section("next_cable_manager_id")?.as_u64()
                    == Some(
                        first
                            .checked_add(count)
                            .context("Accessory counter overflow")?
                    ),
            "Accessory inventory changed unexpectedly"
        );
        for (index, (row, (name, unit))) in rows[old.len()..].iter().zip(&self.mounted).enumerate()
        {
            ensure!(
                row["id"].as_u64() == Some(first + index as u64)
                    && row["sku"]["name"].as_str() == Some(name)
                    && row["start_u"].as_u64() == Some((*unit).into())
                    && row["inv"].as_str() == Some("Mounted"),
                "Unexpected accessory placement"
            );
        }
        let disposal = before
            .section("total_asset_disposal")?
            .as_i64()
            .and_then(|v| v.checked_add(self.credit))
            .context("Invalid resale ledger")?;
        ensure!(
            saved.section("total_asset_disposal")?.as_i64() == Some(disposal),
            "Unexpected resale proceeds"
        );
        if self.lines.is_empty() {
            ensure!(
                before.section("sale_history")? == saved.section("sale_history")?,
                "Unexpected sales"
            );
            return Ok(());
        }
        let old = before.section("sale_history")?;
        let new = saved.section("sale_history")?;
        let prior = old.as_array().context("Unsupported sales history")?;
        let rows = new.as_array().context("Missing sales history")?;
        ensure!(rows.starts_with(prior), "Existing sale history changed");
        let mut returned = BTreeMap::new();
        let mut amount = 0i64;
        for row in &rows[prior.len()..] {
            let name = row["sku_name"].as_str().context("Unknown return")?;
            let line = self
                .lines
                .iter()
                .find(|((_, sku), _)| sku == name)
                .map(|(_, l)| l)
                .context("Unrelated sale")?;
            ensure!(
                row["kind"].as_str() == Some("CableManager")
                    && row["capex_microcents"].as_i64() == Some(line.unit),
                "Unexpected returned product"
            );
            let proceeds = row["resale_microcents"]
                .as_i64()
                .filter(|v| *v >= 0 && *v <= line.unit)
                .context("Invalid resale price")?;
            amount = amount.checked_add(proceeds).context("Return overflow")?;
            *returned.entry(name).or_insert(0i64) += 1;
        }
        ensure!(
            amount == self.credit
                && self.lines.keys().all(|(_, name)| returned
                    .get(name.as_str())
                    .copied()
                    .unwrap_or(0)
                    == self
                        .lines
                        .iter()
                        .filter(|((_, sku), _)| sku == name)
                        .map(|(_, l)| l.remaining)
                        .sum::<i64>()),
            "Incorrect returned quantity or amount"
        );
        Ok(())
    }
    pub(super) fn settle(
        &self,
        before: &save::Save,
        saved: save::Save,
        expected: i64,
    ) -> Result<save::Save> {
        if self.lines.is_empty() {
            return Ok(saved);
        }
        ensure!(
            saved.section("cart")?["version"].as_u64() == Some(self.version),
            "Unexpected cart revision"
        );
        ensure!(
            save::cash(&saved)?
                == expected
                    .checked_add(self.credit)
                    .context("Balance overflow")?,
            "Unexpected pack price or return amount"
        );
        let restored = saved.restore_rack_cart(before)?;
        if self.credit == 0 {
            return Ok(restored);
        }
        // The temporary float covered every unused unit at full price. Remove
        // the runner's resale proceeds as well, so no return creates money.
        save::decode(save::edit_cash(&restored, expected)?)
    }
}
