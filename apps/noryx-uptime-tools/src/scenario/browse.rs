//! Read scenario declarations without staging packages or running mod code.
use super::*;

#[derive(Default, Clone)]
pub struct Choices {
    pub items: Vec<Scenario>,
    pub owners: Vec<Option<usize>>,
    pub skipped: usize,
    pub origins: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename = "ScenarioFile")]
struct Declaration {
    id: String,
    title: String,
    #[serde(default = "released")]
    released: bool,
}
fn released() -> bool {
    true
}

fn declaration(path: &Path, pack: &Pack) -> Result<Option<Scenario>> {
    let bytes = save::bounded_read(path, 4 << 20)?;
    let d: Declaration = ron::de::from_bytes(&bytes)?;
    ensure!(
        d.id.split_once(':')
            .is_some_and(|(id, local)| id == pack.manifest.id && !local.is_empty())
            && d.id.len() <= 128
            && d.id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.:".contains(&c)),
        "Invalid scenario ID"
    );
    let title = d.title.split_whitespace().collect::<Vec<_>>().join(" ");
    ensure!(!title.is_empty() && title.len() <= 512, "Invalid title");
    Ok(d.released.then_some(Scenario { id: d.id, title }))
}

impl Choices {
    #[cfg(test)]
    pub fn scan(game: &Path, cache: &Path, packs: &[Pack]) -> Result<Self> {
        Self::with_origins(game, cache, packs, packs.iter().map(Pack::origin).collect())
    }
    pub fn with_origins(
        game: &Path,
        cache: &Path,
        packs: &[Pack],
        origins: Vec<String>,
    ) -> Result<Self> {
        ensure!(origins.len() == packs.len(), "Invalid source list");
        let items = Selection::default().list(game, cache)?.items;
        let mut result = Self {
            owners: vec![None; items.len()],
            items,
            skipped: 0,
            origins,
        };
        for (i, p) in packs.iter().enumerate().filter(|(_, p)| {
            p.manifest.kind.iter().any(|k| k == "content")
                && p.manifest.content.iter().any(|c| c == "scenarios")
        }) {
            let dir = p.path.join("scenarios");
            let Ok(entries) = save::regular_path(&dir).and_then(|_| Ok(fs::read_dir(&dir)?)) else {
                result.skipped += 1;
                continue;
            };
            let mut rows = Vec::new();
            for entry in entries.take(1025) {
                let Ok(entry) = entry else {
                    result.skipped += 1;
                    continue;
                };
                let path = entry.path();
                if path.extension().is_none_or(|e| e != "ron") {
                    continue;
                }
                match declaration(&path, p) {
                    Ok(Some(s)) if result.items.len() + rows.len() < 2048 => rows.push(s),
                    Ok(None) => {}
                    _ => result.skipped += 1,
                }
            }
            rows.sort_by(|a, b| a.title.cmp(&b.title));
            for item in rows {
                result.items.push(item);
                result.owners.push(Some(i));
            }
        }
        Ok(result)
    }
}

impl Selection {
    /// Rebuild the closure from the chosen source and user extras every time.
    /// Never pick the first of several equally plausible copies.
    pub fn resolve(&mut self, owner: Option<usize>, extras: &BTreeSet<usize>) -> Result<()> {
        self.enabled.clear();
        self.sources.clear();
        self.lua_allowed = false;
        let mut pending = Vec::new();
        for i in owner.into_iter().chain(extras.iter().copied()) {
            let p = self.packs.get(i).context("Rescan installed mods")?.clone();
            ensure!(
                !self.enabled.contains(&p.manifest.id),
                "Choose one copy of {}",
                p.manifest.id
            );
            self.select(&p);
            pending.push(i);
        }
        while let Some(i) = pending.pop() {
            ensure!(self.enabled.len() <= 128, "Too many required mods");
            let parent = self.packs[i].clone();
            for (id, range) in &parent.manifest.dependencies {
                let req = plan::dependency_range(range)?;
                let valid = |p: &Pack| {
                    p.manifest.id == *id
                        && p.manifest.run_supported()
                        && semver::Version::parse(&p.manifest.version)
                            .is_ok_and(|v| req.matches(&v))
                };
                if self.enabled.contains(id) {
                    ensure!(
                        self.packs.iter().any(|p| self.selected(p) && valid(p)),
                        "{} needs {id} {range}. Choose a compatible copy.",
                        parent.manifest.id
                    );
                    continue;
                }
                let copies = self
                    .packs
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| valid(p))
                    .collect::<Vec<_>>();
                let same = copies
                    .iter()
                    .filter(|(_, p)| p.path.parent() == parent.path.parent())
                    .collect::<Vec<_>>();
                let &(j, p) = match (same.as_slice(), copies.as_slice()) {
                    ([one], _) => *one,
                    (_, [one]) => one,
                    (_, []) => anyhow::bail!(
                        "{} needs {id} {range}. No compatible copy found.",
                        parent.manifest.id
                    ),
                    _ => anyhow::bail!(
                        "Choose a source for {id} {range} required by {}.",
                        parent.manifest.id
                    ),
                };
                let p = p.clone();
                self.select(&p);
                pending.push(j);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore]
    fn installed_choices() -> Result<()> {
        let env = |name| std::env::var(name).map(PathBuf::from);
        let game = env("NORYX_TEST_GAME")?;
        let root = env("NORYX_TEST_ROOT")?;
        let packs = packs::scan_roots(&[env("NORYX_TEST_MODS")?, env("NORYX_TEST_WORKSHOP")?])?;
        let choices = Choices::scan(&game, &root, &packs)?;
        eprintln!(
            "{} choices, {} skipped",
            choices.items.len(),
            choices.skipped
        );
        let mut selection = Selection {
            packs,
            ..Default::default()
        };
        let mut sources = BTreeSet::new();
        let private = sandbox::workspace(&root)?;
        let mut runs = 0;
        for (item, owner) in choices.items.iter().zip(choices.owners) {
            selection.resolve(owner, &BTreeSet::new())?;
            if item.id.ends_with(":small-dc-extreme") {
                let source = selection.packs[owner.unwrap()].path.parent();
                assert!(
                    selection
                        .packs
                        .iter()
                        .filter(|p| selection.selected(p))
                        .all(|p| p.path.parent() == source)
                );
                sources.insert(source.map(Path::to_owned));
                assert_eq!(selection.enabled.len(), 2);
                assert!(!selection.lua_allowed);
            } else if owner.is_none() {
                assert!(selection.enabled.is_empty());
            }
            if item.id.ends_with(":small-dc-extreme")
                || item.id.ends_with(":arm-sandbox-balanced")
                || (owner.is_none() && runs == 0)
            {
                if !selection.scripts().is_empty() {
                    assert!(selection.check().is_err());
                    selection.lua_allowed = true;
                }
                let catalog = selection.list(&game, &private)?;
                ensure!(
                    catalog.items.contains(item),
                    "Scenario mismatch for {}",
                    item.id
                );
                let request = Request {
                    title: "Choice test".into(),
                    scenario: item.clone(),
                    catalog,
                    saves: private.join("saves"),
                };
                let output = selection.create(&game, &private, &request, &|_| {})?;
                let saved = save::read(&output)?;
                ensure!(
                    saved.active.len() == selection.enabled.len(),
                    "Unexpected package set"
                );
                eprintln!(
                    "Verified {} with {} active packages",
                    item.id,
                    saved.active.len()
                );
                runs += 1;
            }
        }
        assert_eq!(sources.len(), 2);
        assert!(runs >= 4);
        let local = env("NORYX_TEST_MODS")?;
        let extra = selection
            .packs
            .iter()
            .position(|p| p.path.starts_with(&local) && p.manifest.id == "com.noryx.hardware.arm")
            .context("Missing optional local pack")?;
        let mixed = Choices::scan(&game, &root, &selection.packs)?;
        let (i, scenario) = mixed
            .items
            .iter()
            .enumerate()
            .find(|(i, s)| {
                s.id.ends_with(":arm-sandbox-balanced")
                    && mixed.origins[mixed.owners[*i].unwrap()].starts_with("Workshop")
            })
            .context("Missing Workshop scenario")?;
        selection.resolve(mixed.owners[i], &BTreeSet::from([extra]))?;
        assert_eq!(selection.enabled.len(), 2);
        assert!(!selection.lua_allowed);
        selection.lua_allowed = true;
        let catalog = selection.list(&game, &private)?;
        let request = Request {
            title: "Mixed sources".into(),
            scenario: scenario.clone(),
            catalog,
            saves: private.join("saves"),
        };
        let output = selection.create(&game, &private, &request, &|_| {})?;
        assert_eq!(save::read(&output)?.active.len(), 2);
        eprintln!("Verified Workshop scenario with optional local hardware");
        assert!(
            choices
                .items
                .iter()
                .any(|s| s.id.contains("arm-sandbox-balanced"))
        );
        Ok(())
    }
}
