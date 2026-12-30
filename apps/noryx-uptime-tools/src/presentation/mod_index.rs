//! One immutable directory scan per set of roots, shared across background tasks.
use super::*;
use std::sync::{Arc, OnceLock};

#[derive(Default)]
pub(super) struct CatalogIndex {
    game: Option<PathBuf>,
    roots: Vec<PathBuf>,
    data: OnceLock<Inventory>,
    #[cfg(test)]
    scans: std::sync::atomic::AtomicUsize,
}
pub(super) struct Inventory {
    pub catalog: crate::explorer::Catalog,
    origins: BTreeMap<PathBuf, String>,
}

impl CatalogIndex {
    pub(super) fn new(discovery: &Discovery) -> Arc<Self> {
        Arc::new(Self {
            game: discovery.game.clone(),
            roots: discovery.mods.clone(),
            ..Self::default()
        })
    }
    fn refreshed_roots(roots: Vec<PathBuf>, candidates: &[PathBuf]) -> Vec<PathBuf> {
        let mut current = roots
            .into_iter()
            .filter(|root| !candidates.contains(root) || root.is_dir())
            .collect::<Vec<_>>();
        for candidate in candidates {
            if !current.contains(candidate) && candidate.is_dir() {
                current.push(candidate.clone());
            }
        }
        current
    }
    fn matches(&self, d: &Discovery) -> bool {
        self.game == d.game && self.roots == d.mods
    }
    // Workers only. Simultaneous requests join the same initialization.
    pub fn read(&self) -> &Inventory {
        self.data.get_or_init(|| {
            #[cfg(test)]
            self.scans
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let mut catalog = crate::explorer::Catalog::sources(&self.roots);
            let mut origins = BTreeMap::new();
            for entry in &mut catalog.packages {
                let p = &mut entry.pack;
                p.blocked = packs::hardware_only(&p.path, &p.manifest)
                    .err()
                    .map(|e| e.to_string());
                let label = if p
                    .path
                    .parent()
                    .and_then(std::path::Path::file_name)
                    .is_some_and(|id| id == "4813880")
                {
                    entry
                        .workshop
                        .map(|id| format!("Workshop #{id}"))
                        .unwrap_or_else(|| format!("Workshop · {}", p.path.display()))
                } else {
                    format!("Local · {}", p.path.display())
                };
                origins.insert(p.path.clone(), label);
            }
            Inventory { catalog, origins }
        })
    }
    pub fn origin(&self, pack: &Pack) -> String {
        self.data
            .get()
            .and_then(|d| d.origins.get(&pack.path))
            .cloned()
            .unwrap_or_else(|| pack.path.display().to_string())
    }
}
impl Inventory {
    pub fn packs(&self) -> Vec<Pack> {
        self.catalog
            .packages
            .iter()
            .map(|p| p.pack.clone())
            .collect()
    }
    pub fn for_save(&self, save: &save::Save, sdk: &std::path::Path) -> EditorPacks {
        let all = self.packs();
        let mut installed = packs::locked(&all, &save.active, sdk);
        let mut ids: BTreeSet<_> = save.active.iter().map(|a| a.id.as_str()).collect();
        let active = ids.clone();
        let mut alternatives = vec![];
        for candidate in &all {
            let id = candidate.manifest.id.as_str();
            if ids.insert(id) {
                installed.push(candidate.clone());
            } else if !active.contains(id) {
                alternatives.push(candidate.clone());
            }
        }
        installed.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        let mut blocks = BTreeMap::new();
        for active in &save.active {
            let result=installed.iter().find(|p|p.manifest.id==active.id)
                .ok_or_else(||anyhow::anyhow!("No verified copy of {} v{} matches the saved hash. Check your mod locations.",active.id,active.version))
                .and_then(|pack|plan::removal_check(save,pack));
            if let Err(error) = result {
                blocks.insert(active.id.clone(), error.to_string());
            }
        }
        EditorPacks {
            installed,
            alternatives,
            blocks,
        }
    }
}
pub(super) struct EditorPacks {
    pub installed: Vec<Pack>,
    pub alternatives: Vec<Pack>,
    pub blocks: BTreeMap<String, String>,
}

impl Manager {
    pub(super) fn ensure_index(&mut self, cx: &mut Context<Self>) -> Arc<CatalogIndex> {
        if !self.mod_index.matches(&self.discovery) {
            self.replace_index(CatalogIndex::new(&self.discovery), cx);
        }
        self.mod_index.clone()
    }
    pub(super) fn start_index(&mut self, cx: &mut Context<Self>) {
        let index = CatalogIndex::new(&self.discovery);
        self.replace_index(index.clone(), cx);
        cx.background_spawn(async move {
            index.read();
        })
        .detach();
    }
    fn replace_index(&mut self, index: Arc<CatalogIndex>, cx: &mut Context<Self>) {
        self.mod_index = index;
        self.runs.invalidate(cx);
        self.reset_explorer(cx);
        self.plan = None;
        self.avatars.clear();
    }
    pub(super) fn refresh_mod_button(&self, id: &'static str, cx: &Context<Self>) -> Control {
        self.ui
            .button(id, "Refresh mod list", false, !self.is_busy())
            .on_click(cx.listener(|this, _, _, cx| this.refresh_mods(cx)))
    }
    pub(super) fn refresh_mods(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        if !self.additions.is_empty() || !self.removals.is_empty() {
            self.fail(anyhow::anyhow!(
                "Save or undo pending mod changes in Savegame editor before refreshing."
            ));
            cx.notify();
            return;
        }
        let previous = self.mod_index.clone();
        let candidates = self.discovery.mod_candidates.clone();
        let game = self.discovery.game.clone();
        let roots = self.discovery.mods.clone();
        let sdk = self.discovery.sdk.clone().unwrap_or_default();
        let source = self
            .selected_save
            .clone()
            .zip(self.loaded.as_ref().map(|s| s.source_hash.clone()));
        let sender = self.begin_activity(loading::Operation::RefreshMods, cx);
        let minimum = cx.background_executor().timer(loading::MINIMUM_DISPLAY);
        self.plan = None;
        let id = self.activity_id;
        let task = cx.background_spawn(async move {
            let progress = |s: &str| drop(sender.try_send(s.to_owned()));
            crate::progress::phase(&progress, "scan", "Reading installed packages");
            let index = Arc::new(CatalogIndex {
                game,
                roots: CatalogIndex::refreshed_roots(roots, &candidates),
                ..Default::default()
            });
            let data = index.read();
            crate::progress::phase(&progress, "verify", "Checking current snapshot links");
            let editor = if let Some((path, hash)) = source {
                let saved = save::read_editor(&path, index.game.as_deref())?;
                anyhow::ensure!(
                    saved.source_hash == hash,
                    "Snapshot changed. Select it again before refreshing."
                );
                Some(data.for_save(&saved, &sdk))
            } else {
                None
            };
            Ok::<_, anyhow::Error>((index, editor))
        });
        cx.spawn(async move |this, cx| {
            let result = loading::present_activity(task, minimum).await;
            let _ = this.update(cx, |this, cx| {
                if this.activity_id != id {
                    return;
                }
                this.operation = None;
                match result {
                    Ok((index, editor))
                        if Arc::ptr_eq(&previous, &this.mod_index)
                            && previous.matches(&this.discovery) =>
                    {
                        this.discovery.mods.clone_from(&index.roots);
                        let count = index.read().catalog.packages.len();
                        this.replace_index(index, cx);
                        if let Some(editor) = editor {
                            this.installed = editor.installed;
                            this.alternatives = editor.alternatives;
                            this.removal_blocks = editor.blocks;
                            this.refresh_dependency_guards();
                            this.load_avatars(cx);
                        }
                        this.status = format!("Mod list refreshed · {count} installed packages");
                        this.error = false;
                        match this.page {
                            Page::Explorer => this.scan_explorer(cx),
                            Page::Rack => this.open_racks(cx),
                            Page::Scenarios => this.load_scenarios(cx),
                            _ => {}
                        }
                    }
                    Ok(_) => this.fail(anyhow::anyhow!(
                        "Mod locations changed. Refresh the mod list again."
                    )),
                    Err(e) => this.fail(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Arc, CatalogIndex, Discovery, Result};
    use std::sync::atomic::Ordering;
    #[test]
    fn refresh_tracks_new_and_removed_default_roots_and_keeps_custom_locations() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("mods");
        let custom = dir.path().join("manual");
        let candidates = std::slice::from_ref(&root);
        let before = CatalogIndex::refreshed_roots(vec![custom.clone()], candidates);
        assert_eq!(before, std::slice::from_ref(&custom));
        std::fs::create_dir(&root)?;
        let after = CatalogIndex::refreshed_roots(before, candidates);
        assert_eq!(after, [custom.clone(), root.clone()]);
        std::fs::remove_dir(&root)?;
        assert_eq!(CatalogIndex::refreshed_roots(after, candidates), [custom]);
        Ok(())
    }
    #[test]
    fn one_scan_per_generation() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().canonicalize()?;
        for i in 0..64 {
            let path = root.join(format!("pack-{i}"));
            std::fs::create_dir(&path)?;
            std::fs::write(
                path.join("manifest.json"),
                serde_json::to_vec(
                    &serde_json::json!({"id":format!("example.{i}"),"kind":["content"],"content":["scenarios"],"version":"1.0.0"}),
                )?,
            )?;
        }
        let mut d = Discovery {
            mods: vec![root.clone(), root.clone()],
            ..Default::default()
        };
        let old = CatalogIndex::new(&d);
        let start = std::time::Instant::now();
        std::thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| {
                    for _ in 0..20 {
                        assert_eq!(old.read().catalog.packages.len(), 64);
                    }
                });
            }
        });
        let elapsed = start.elapsed();
        assert_eq!(old.scans.load(Ordering::Relaxed), 1);
        let start = std::time::Instant::now();
        for _ in 0..60 {
            std::hint::black_box(old.read());
        }
        eprintln!(
            "64 packages, 60 concurrent requests, one initialization {elapsed:?}, 60 warm accesses {:?}",
            start.elapsed()
        );
        let file = root.join("pack-1/manifest.json");
        std::fs::write(&file, b"invalid")?;
        assert_eq!(old.read().catalog.packages.len(), 64);
        let fresh = CatalogIndex::new(&d);
        assert_eq!(fresh.read().catalog.packages.len(), 63);
        assert_eq!(fresh.scans.load(Ordering::Relaxed), 1);
        assert!(!Arc::ptr_eq(&old, &fresh));
        d.mods.clear();
        assert!(!fresh.matches(&d));
        Ok(())
    }
}
