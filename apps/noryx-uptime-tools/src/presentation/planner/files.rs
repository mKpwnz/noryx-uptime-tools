//! Portable metadata only. Library.nxi is the commit point for all windows.
//! A pending transaction can restore a torn set of exports on next open.
use super::data::{Book, Design, LIMIT, Project};
use crate::save::{bounded_read, regular_path};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};

mod binary;
pub(super) const INDEX: &str = "Library.nxi";
const PENDING: &str = "Library.pending";
pub(super) const FOLDER: &str = "NORYX Rack Studio";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Document {
    version: u8,
    content: Content,
}
#[derive(Serialize, Deserialize)]
enum Content {
    Project {
        project: Project,
        racks: Vec<Design>,
    },
    Rack(Design),
    Template(Design),
}

impl Document {
    pub(super) fn project(book: &Book, i: usize) -> Self {
        let racks = book
            .plans
            .iter()
            .filter(|d| d.project == i)
            .cloned()
            .map(|mut d| {
                d.project = 0;
                d
            })
            .collect();
        Self {
            version: 1,
            content: Content::Project {
                project: book.projects[i].clone(),
                racks,
            },
        }
    }
    pub(super) fn device(d: &Design, template: bool) -> Self {
        let mut d = d.clone();
        d.project = 0;
        d.group = None;
        Self {
            version: 1,
            content: if template {
                Content::Template(d)
            } else {
                Content::Rack(d)
            },
        }
    }
    pub(super) fn prepare_share(&mut self, sources: &super::sharing::Sources) {
        let designs = match &mut self.content {
            Content::Project { project, racks } => {
                if project.uptime.is_empty() {
                    project.uptime = sources.uptime.clone();
                }
                racks.as_mut_slice()
            }
            Content::Rack(d) | Content::Template(d) => std::slice::from_mut(d),
        };
        for d in designs {
            if d.requirements.is_none() {
                sources.stamp(d);
            }
        }
    }
    pub(super) fn requirements(&self) -> (BTreeSet<String>, BTreeSet<super::sharing::Requirement>) {
        let designs = match &self.content {
            Content::Project { racks, .. } => racks.as_slice(),
            Content::Rack(d) | Content::Template(d) => std::slice::from_ref(d),
        };
        let mut versions = BTreeSet::new();
        let mut mods = BTreeSet::new();
        for d in designs {
            if let Some(req) = &d.requirements {
                versions.insert(req.uptime.clone());
                mods.extend(req.mods.iter().cloned());
            }
            // Also derive direct requirements from the actual devices for
            // older documents and files with incomplete metadata.
            mods.extend(super::sharing::Sources::default().collect(d).mods);
        }
        if versions.is_empty()
            && let Content::Project { project, .. } = &self.content
            && !project.uptime.is_empty()
        {
            versions.insert(project.uptime.clone());
        }
        (versions, mods)
    }
    pub(super) fn identity(&self) -> (&str, &'static str) {
        match &self.content {
            Content::Project { project, .. } => (&project.name, "nxp"),
            Content::Rack(d) => (&d.name, "nxr"),
            Content::Template(d) => (&d.name, "nxt"),
        }
    }
    pub(super) fn export(&self, dir: &Path) -> Result<PathBuf> {
        regular_path(dir)?;
        let (name, ext) = self.identity();
        let path = dir.join(format!("{}.{ext}", safe(name)));
        write(&path, &binary::pack(&binary::encode(self)?)?, false)?;
        Ok(path)
    }
    pub(super) fn read(path: &Path) -> Result<Self> {
        ensure!(
            path.extension().is_some_and(|ext| ["nxp", "nxr", "nxt"]
                .iter()
                .any(|allowed| ext.eq_ignore_ascii_case(allowed))),
            "Choose a NORYX project (.nxp), rack (.nxr) or template (.nxt)."
        );
        let doc: Self = binary::decode(&bounded_read(path, LIMIT)?)?;
        ensure!(
            doc.version == 1
                && path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case(doc.identity().1)),
            "Choose a supported .nxp, .nxr or .nxt file matching its content."
        );
        Ok(doc)
    }
    pub(super) fn import(
        self,
        book: &mut Book,
        project: Option<usize>,
        folder: Option<usize>,
    ) -> Result<()> {
        let name = self.identity().0;
        ensure!(super::data::valid_name(name), "Invalid document name");
        let taken = |name: &str| match self.content {
            Content::Project { .. } => book
                .projects
                .iter()
                .any(|p| p.name.eq_ignore_ascii_case(name)),
            Content::Template(_) => book
                .templates
                .iter()
                .any(|d| d.name.eq_ignore_ascii_case(name)),
            Content::Rack(_) => book.plans.iter().any(|d| {
                d.name.eq_ignore_ascii_case(name)
                    && d.project == project.unwrap_or(0)
                    && d.group == folder
            }),
        };
        let mut next = name.to_string();
        let mut n = 1;
        while taken(&next) {
            n += 1;
            next = format!("{} ({n})", name.chars().take(50).collect::<String>());
        }
        match self.content {
            Content::Project { mut project, racks } => {
                let i = book.projects.len();
                project.name = next;
                book.projects.push(project);
                for mut d in racks {
                    ensure!(d.project == 0, "Invalid project reference");
                    d.project = i;
                    book.plans.push(d);
                }
            }
            Content::Template(mut d) => {
                ensure!(
                    d.project == 0 && d.group.is_none(),
                    "Invalid template reference"
                );
                d.name = next;
                book.templates.push(d);
            }
            Content::Rack(mut d) => {
                ensure!(
                    d.project == 0 && d.group.is_none(),
                    "Invalid rack reference"
                );
                d.project =
                    project.context("Open the destination project before importing a rack.")?;
                d.group = folder;
                d.name = next;
                book.plans.push(d);
            }
        }
        book.validate()
    }
}

fn safe(name: &str) -> String {
    let name = name.replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], "_");
    let name = name.trim_matches([' ', '.']);
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "" | "CON" | "PRN" | "AUX" | "NUL" | "CLOCK$" | "CONIN$" | "CONOUT$"
    ) || stem.starts_with("COM")
        || stem.starts_with("LPT")
    {
        format!("_{name}")
    } else {
        name.to_owned()
    }
}

#[derive(Default)]
struct Tree {
    legacy: bool,
    dirs: BTreeSet<PathBuf>,
    files: BTreeMap<PathBuf, Vec<u8>>,
    names: BTreeSet<String>,
}
impl Tree {
    fn reserve(&mut self, parent: &Path, name: &str, suffix: &str) -> PathBuf {
        let base = safe(name);
        let mut path = parent.join(format!("{base}{suffix}"));
        let mut n = 1;
        while !self.names.insert(path.to_string_lossy().to_lowercase()) {
            n += 1;
            path = parent.join(format!("{base} ({n}){suffix}"));
        }
        path
    }
    fn add(&mut self, parent: &Path, doc: Document) -> Result<()> {
        let (name, ext) = doc.identity();
        let path = self.reserve(parent, name, &format!(".{ext}"));
        let bytes = if self.legacy {
            serde_json::to_vec(&doc)?
        } else {
            binary::encode(&doc)?
        };
        ensure!(bytes.len() <= LIMIT as usize, "Portable document too large");
        self.files.insert(path, bytes);
        Ok(())
    }
    fn new(book: &Book, legacy: bool) -> Result<Self> {
        book.validate()?;
        ensure!(!book.projects.is_empty(), "No project in this library");
        let mut tree = Self {
            legacy,
            ..Self::default()
        };
        tree.dirs
            .extend([PathBuf::from("Projects"), PathBuf::from("Templates")]);
        let mut roots = vec![];
        for (i, p) in book.projects.iter().enumerate() {
            let root = tree.reserve(Path::new("Projects"), &p.name, "");
            tree.dirs.insert(root.clone());
            tree.add(&root, Document::project(book, i))?;
            let mut folders = Vec::new();
            for (j, f) in p.folders.iter().enumerate() {
                let parent = p
                    .parents
                    .get(j)
                    .copied()
                    .flatten()
                    .map_or(&root, |a| &folders[a]);
                let path = tree.reserve(parent, f, "");
                ensure!(
                    path.components().count() < 100,
                    "Project folders are nested too deeply."
                );
                tree.dirs.insert(path.clone());
                folders.push(path);
            }
            roots.push((root, folders));
        }
        for d in &book.plans {
            let (root, folders) = &roots[d.project];
            tree.add(
                d.group.map_or(root, |i| &folders[i]),
                Document::device(d, false),
            )?;
        }
        for t in &book.templates {
            tree.add(Path::new("Templates"), Document::device(t, true))?;
        }
        Ok(tree)
    }
    fn check(&self, root: &Path) -> Result<()> {
        for (file, bytes) in &self.files {
            let path = root.join(file);
            ensure!(
                binary::unpack(bounded_read(&path, LIMIT)?).with_context(|| format!(
                    "Cannot read {}. Restore this file before saving.",
                    file.display()
                ))? == *bytes,
                "{} changed externally. Save the modified file separately before restoring it.",
                file.display()
            );
        }
        Ok(())
    }
    fn apply(&self, root: &Path, old: &Self) -> Result<()> {
        for d in &self.dirs {
            let path = root.join(d);
            if !path.try_exists()? {
                fs::create_dir(&path)?;
            }
            regular_path(&path)?;
        }
        for (file, bytes) in &self.files {
            let path = root.join(file);
            let exists = path.try_exists()?;
            if exists {
                let current = binary::unpack(bounded_read(&path, LIMIT)?)?;
                if &current == bytes {
                    continue;
                }
                ensure!(
                    old.files.get(file) == Some(&current),
                    "Conflicting file {}",
                    file.display()
                );
            }
            if self.legacy {
                write(&path, bytes, exists)?;
            } else {
                write(&path, &binary::pack(bytes)?, exists)?;
            }
        }
        for (file, bytes) in &old.files {
            if self.files.contains_key(file) {
                continue;
            }
            let path = root.join(file);
            if path.try_exists()? {
                ensure!(
                    binary::unpack(bounded_read(&path, LIMIT)?)? == *bytes,
                    "Modified file {}",
                    file.display()
                );
                fs::remove_file(path)?;
            }
        }
        for dir in old.dirs.iter().rev().filter(|d| !self.dirs.contains(*d)) {
            let path = root.join(dir);
            if path.try_exists()? {
                regular_path(&path)?;
                let _ = fs::remove_dir(path);
            }
        }
        self.check(root)
    }
}

fn write(path: &Path, bytes: &[u8], replace: bool) -> Result<()> {
    let dir = path.parent().context("Missing parent")?;
    regular_path(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    if replace {
        regular_path(path)?;
        tmp.persist(path)?;
    } else {
        tmp.persist_noclobber(path)
            .context("Choose an empty destination. Existing files are protected.")?;
    }
    Ok(())
}

fn lock(root: &Path) -> Result<fs::File> {
    regular_path(root)?;
    let path = root.join(".studio.lock");
    if path.try_exists()? {
        regular_path(&path)?;
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .truncate(false)
        .create(true)
        .open(&path)?;
    file.try_lock()
        .context("The library is busy in another window. Try again.")?;
    Ok(file)
}

fn read_index(path: &Path) -> Result<(Book, Tree)> {
    let bytes = bounded_read(path, LIMIT)?;
    let legacy = binary::legacy(&bytes);
    let book: Book = binary::decode(&bytes)?;
    let tree = Tree::new(&book, legacy)?;
    Ok((book, tree))
}

fn current(root: &Path) -> Result<(Option<Book>, Tree)> {
    let path = root.join(INDEX);
    let pending = root.join(PENDING);
    let (book, tree) = if path.try_exists()? {
        let (book, tree) = read_index(&path)?;
        (Some(book), tree)
    } else {
        (None, Tree::default())
    };
    if pending.try_exists()? {
        let (_, next) = read_index(&pending)?;
        tree.apply(root, &next)
            .context("Interrupted library save. Check the library files before retrying.")?;
        fs::remove_file(pending)?;
    }
    tree.check(root)?;
    Ok((book, tree))
}

pub(super) fn load(path: &Path) -> Result<Book> {
    let root = path.parent().context("No library folder")?;
    ensure!(
        path.try_exists()?,
        "Library index missing. Choose the original library folder."
    );
    let _guard = lock(root)?;
    current(root)?
        .0
        .context("Library index missing. Choose the original library folder.")
}

pub(super) fn store(book: &Book, path: &Path, previous: Option<&Book>) -> Result<()> {
    let root = path.parent().context("Missing library folder")?;
    let _guard = lock(root)?;
    let (active, old) = current(root)?;
    ensure!(
        active.as_ref() == previous,
        "Another window changed the designs. Reopen Projects."
    );
    let bytes = binary::pack(&binary::encode(book)?)?;
    ensure!(bytes.len() <= LIMIT as usize, "Library too large");
    let next = Tree::new(book, false)?;
    let pending = root.join(PENDING);
    for file in next.files.keys().filter(|p| !old.files.contains_key(*p)) {
        ensure!(
            !root.join(file).try_exists()?,
            "File already exists at {}. Choose a different name.",
            file.display()
        );
    }
    write(&pending, &bytes, false)?;
    if let Err(error) = next
        .apply(root, &old)
        .and_then(|()| write(path, &bytes, previous.is_some()))
    {
        old.apply(root, &next).context(
            "Save interrupted. Keep Library.pending and retry after checking the folder.",
        )?;
        fs::remove_file(pending)?;
        return Err(error);
    }
    // A surviving journal now describes the committed version and is safe to replay.
    let _ = fs::remove_file(pending);
    Ok(())
}

// Stage only files owned by Tools. The pointer is committed last. Never
// delete a source file that changed after verification or follow links.
pub(super) fn relocate(
    index: &Path,
    old_data: &Path,
    dir: &Path,
    config: &Path,
    expected: &Book,
) -> Result<(PathBuf, Book, bool)> {
    let source = index.parent().context("Missing library")?;
    regular_path(dir)?;
    regular_path(source)?;
    let target = dir.join(FOLDER);
    let next_index = target.join(INDEX);
    ensure!(
        !dir.starts_with(source)
            && !target.starts_with(source)
            && !source.starts_with(dir)
            && !dir.starts_with(old_data),
        "Choose a separate folder outside the current application and library."
    );
    ensure!(
        fs::read_dir(dir)?.next().is_none(),
        "Choose an empty application folder."
    );
    let _guard = lock(source)?;
    let (active, tree) = current(source)?;
    ensure!(
        active.as_ref() == Some(expected),
        "Library changed. Reopen Projects before moving."
    );
    let cfg = config.parent().context("No configuration folder")?;
    fs::create_dir_all(cfg)?;
    let _config_lock = lock(cfg)?;
    if config.try_exists()? {
        let known: PathBuf = serde_json::from_slice(&bounded_read(config, 32768)?)?;
        ensure!(
            known == source,
            "The application folder changed in another instance."
        );
    }
    let staging = tempfile::Builder::new()
        .prefix(".moving-")
        .tempdir_in(dir)?;
    let stage = staging.path();
    let racks = stage.join(FOLDER);
    fs::create_dir(&racks)?;
    let mut copies = Vec::new();
    let mut transfer = |from: PathBuf, relative: PathBuf, limit: u64| -> Result<()> {
        let data = bounded_read(&from, limit)?;
        let mut bytes = data.clone();
        if relative == Path::new("home-v1.json") {
            bytes = crate::presentation::home::relocated_history(&data, index, &next_index)?;
        }
        let to = stage.join(&relative);
        write(&to, &bytes, false)?;
        ensure!(
            bounded_read(&to, limit)? == bytes,
            "Copy verification failed"
        );
        copies.push((
            from,
            relative,
            crate::save::hash(&data),
            crate::save::hash(&bytes),
            limit,
        ));
        Ok(())
    };
    for d in &tree.dirs {
        fs::create_dir(racks.join(d))?;
    }
    for file in tree
        .files
        .keys()
        .chain(std::iter::once(&PathBuf::from(INDEX)))
    {
        transfer(source.join(file), Path::new(FOLDER).join(file), LIMIT)?;
    }
    for (name, limit) in [("settings.json", 65536), ("home-v1.json", 512 * 1024)] {
        let file = old_data.join(name);
        if file.try_exists()? {
            transfer(file, name.into(), limit)?;
        }
    }
    let previews = old_data.join("Hardware previews");
    if previews.try_exists()? {
        regular_path(&previews)?;
        fs::create_dir(stage.join("Hardware previews"))?;
        for entry in fs::read_dir(&previews)? {
            let from = entry?.path();
            if from.extension().is_some_and(|s| s == "nxpreview")
                && from
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                transfer(
                    from.clone(),
                    Path::new("Hardware previews").join(from.file_name().unwrap()),
                    32 * 1024 * 1024,
                )?;
            }
        }
    }
    ensure!(
        &load(&racks.join(INDEX))? == expected,
        "Library verification failed"
    );
    for name in [FOLDER, "settings.json", "home-v1.json", "Hardware previews"] {
        let from = stage.join(name);
        if from.try_exists()? {
            ensure!(
                !dir.join(name).try_exists()?,
                "Destination changed during the move"
            );
            fs::rename(from, dir.join(name))?;
        }
    }
    for (from, relative, old, new, limit) in &copies {
        ensure!(
            crate::save::hash(&bounded_read(from, *limit)?) == *old
                && crate::save::hash(&bounded_read(&dir.join(relative), *limit)?) == *new,
            "Files changed during transfer. Original kept."
        );
    }
    let book = load(&next_index)?;
    ensure!(&book == expected, "Library changed during transfer");
    write(config, &serde_json::to_vec(&target)?, config.try_exists()?)?;
    let mut leftovers = false;
    for (from, relative, old, new, limit) in copies {
        if bounded_read(&from, limit).is_ok_and(|b| crate::save::hash(&b) == old)
            && bounded_read(&dir.join(relative), limit).is_ok_and(|b| crate::save::hash(&b) == new)
            && fs::remove_file(from).is_ok()
        {
            continue;
        }
        leftovers = true;
    }
    for sub in tree.dirs.iter().rev() {
        let path = source.join(sub);
        if regular_path(&path).is_ok() {
            let _ = fs::remove_dir(path);
        }
    }
    let _ = fs::remove_dir(previews);
    Ok((next_index, book, leftovers))
}

pub(super) fn connect(
    dir: &Path,
    legacy: Option<&Path>,
    location: &Path,
) -> Result<(PathBuf, Book)> {
    regular_path(dir)?;
    let root = if dir.join(INDEX).try_exists()? {
        dir.to_owned()
    } else {
        dir.join(FOLDER)
    };
    let path = root.join(INDEX);
    let book = if path.try_exists()? {
        load(&path)?
    } else {
        if let Some(source) = legacy {
            ensure!(
                source.try_exists()?,
                "The old library is no longer available. Restore it or turn off copying to start a new library."
            );
        }
        let book = legacy.map(Book::load).transpose()?.unwrap_or_default();
        if !root.try_exists()? {
            fs::create_dir(&root)?;
        }
        regular_path(&root)?;
        ensure!(
            fs::read_dir(&root)?.next().is_none(),
            "Choose an empty library folder or one containing Library.nxi."
        );
        store(&book, &path, None)?;
        load(&path)?
    };
    let parent = location.parent().context("Missing configuration path")?;
    fs::create_dir_all(parent)?;
    write(
        location,
        &serde_json::to_vec(&root)?,
        location.try_exists()?,
    )?;
    Ok((path, book))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Result<Book> {
        let mut book = Book::default();
        book.new_group(0, None, "North".into())?;
        book.new_group(0, Some(0), "Core".into())?;
        book.new_group(0, None, "Empty".into())?;
        let d = book.edit();
        d.group = Some(1);
        d.name = "Edge".into();
        d.place(
            1,
            super::super::Item {
                source: "Vanilla".into(),
                workshop: None,
                version: String::new(),
                id: "example".into(),
                name: "Unit".into(),
                kind: "Server".into(),
                height: 2,
                cassettes: 0,
            },
            None,
        )?;
        let mut t = d.clone();
        t.group = None;
        book.templates.push(t);
        Ok(book)
    }
    #[test]
    fn legacy_exports_open_and_empty_project_carries_target() -> Result<()> {
        let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let mut book = Book::default();
        let old = Document::device(&book.plans[0], false);
        let mut bytes = binary::pack(&binary::encode(&old)?)?;
        bytes[4] = 2;
        // The v2 checksum covered the compressed payload only.
        use sha2::Digest;
        let checksum = sha2::Sha256::digest(&bytes[41..]);
        bytes[9..41].copy_from_slice(&checksum);
        let old_path = tmp.path().join("old.nxr");
        fs::write(&old_path, bytes)?;
        assert!(Document::read(&old_path)?.requirements().0.is_empty());
        book.plans.clear();
        let mut doc = Document::project(&book, 0);
        doc.prepare_share(&super::super::sharing::Sources {
            uptime: "0.3.4".into(),
            ..Default::default()
        });
        let read = Document::read(&doc.export(tmp.path())?)?;
        assert!(read.requirements().0.contains("0.3.4"));
        Ok(())
    }
    #[test]
    fn share_manifest_survives_import_and_roundtrip() -> Result<()> {
        use super::super::sharing::{Requirement, Sources};
        let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let mut book = sample()?;
        let mut sources = Sources {
            uptime: "0.3.4".into(),
            ..Default::default()
        };
        let direct = Requirement {
            id: "com.example.hardware".into(),
            version: "1.2.3".into(),
            workshop: Some(123),
        };
        sources.packages.insert(
            direct.id.clone(),
            (
                direct.clone(),
                BTreeMap::from([("com.example.base".into(), "1.0".into())]),
            ),
        );
        for d in book.plans.iter_mut().chain(&mut book.templates) {
            let item = &mut d.devices[0].item;
            item.source = direct.id.clone();
            item.workshop = direct.workshop;
            item.version = direct.version.clone();
            sources.stamp(d);
        }
        let root = tmp.path().join("library");
        fs::create_dir(&root)?;
        store(&book, &root.join(INDEX), None)?;
        assert!(load(&root.join(INDEX))? == book);
        for mut d in [
            Document::project(&book, 0),
            Document::device(&book.plans[0], false),
            Document::device(&book.templates[0], true),
        ] {
            d.prepare_share(&sources);
            let restored = Document::read(&d.export(tmp.path())?)?;
            let (versions, mods) = restored.requirements();
            assert!(versions.contains("0.3.4") && mods.contains(&direct) && mods.len() == 2);
            restored.import(&mut Book::default(), Some(0), None)?;
        }
        Ok(())
    }
    #[test]
    fn move_verifies_data_and_leaves_unmanaged_files() -> Result<()> {
        let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let root = tmp.path();
        let pointer = root.join("config/location.json");
        let src = root.join("old");
        let dst = root.join("new");
        fs::create_dir(&src)?;
        fs::create_dir(&dst)?;
        let (index, initial) = connect(&src, None, &pointer)?;
        let book = sample()?;
        store(&book, &index, Some(&initial))?;
        let unknown = src.join(FOLDER).join("user.txt");
        fs::write(&unknown, "keep")?;
        fs::write(src.join("settings.json"), "{}")?;
        let image =
            PathBuf::from("Hardware previews").join(format!("{}.nxpreview", "b".repeat(64)));
        fs::create_dir(src.join("Hardware previews"))?;
        fs::write(src.join(&image), b"test preview")?;
        let history = serde_json::json!({"filter":"racks","recent":[{"name":"Rack","pinned":true,"opened":1,"context":"Test","target":{"Rack":{"library":index,"index":0,"project":0,"epoch":0,"name":"Rack","project_name":"Test"}}}]});
        fs::write(src.join("home-v1.json"), serde_json::to_vec(&history)?)?;
        fs::write(dst.join("conflict"), "unchanged")?;
        assert!(relocate(&index, &src, &dst, &pointer, &book).is_err());
        assert!(load(&index)? == book);
        fs::remove_file(dst.join("conflict"))?;
        let (next, copy, leftovers) = relocate(&index, &src, &dst, &pointer, &book)?;
        assert!(!leftovers && copy == book && !index.exists() && next.exists());
        assert!(load(&next)? == book);
        assert_eq!(fs::read(dst.join(&image))?, b"test preview");
        assert!(!src.join(&image).exists());
        assert!(unknown.exists() && !src.join("settings.json").exists());
        assert_eq!(fs::read(dst.join("settings.json"))?, b"{}");
        let moved: serde_json::Value =
            serde_json::from_slice(&fs::read(dst.join("home-v1.json"))?)?;
        assert_eq!(
            moved["recent"][0]["target"]["Rack"]["library"],
            serde_json::json!(next)
        );
        Ok(())
    }
    #[test]
    fn library_copies_legacy_once_and_roundtrips_all_portable_types() -> Result<()> {
        let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let parent = tmp.path();
        let pointer = parent.join("location.json");
        let legacy = parent.join("legacy.json");
        let book = sample()?;
        let original = serde_json::to_vec(&book)?;
        fs::write(&legacy, &original)?;
        let (index, loaded) = connect(parent, Some(&legacy), &pointer)?;
        assert!(loaded == book);
        let root = index.parent().unwrap();
        assert_eq!(
            serde_json::from_slice::<PathBuf>(&fs::read(&pointer)?)?,
            root
        );
        assert!(root.join("Projects/My designs/Empty").is_dir());
        let mut target = Book::default();
        for path in [
            "Projects/My designs/My designs.nxp",
            "Projects/My designs/North/Core/Edge.nxr",
            "Templates/Edge.nxt",
        ] {
            let doc = Document::read(&root.join(path))?;
            let copy = doc.export(parent)?;
            assert!(doc.export(parent).is_err());
            Document::read(&copy)?.import(&mut target, Some(0), None)?;
        }
        assert_eq!(target.projects[1].parents, book.projects[0].parents);
        assert_eq!(target.plans[1].project, 1);
        assert_eq!(target.plans[1].group, Some(1));
        assert_eq!(target.plans[2].devices.len(), 1);
        assert_eq!(target.templates.len(), 1);
        let mut next = book.clone();
        next.projects[0].name = "New".into();
        next.store(&index, &book)?;
        assert!(!root.join("Projects/My designs").exists());
        assert!(connect(root, Some(&legacy), &pointer)?.1 == next);
        assert_eq!(fs::read(&legacy)?, original);
        Ok(())
    }
    #[test]
    fn journal_rolls_back_partial_export_and_guards_external_changes() -> Result<()> {
        let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let root = tmp.path();
        let path = root.join(INDEX);
        let book = sample()?;
        store(&book, &path, None)?;
        let rack = root.join("Projects/My designs/North/Core/Edge.nxr");
        let original = fs::read(&rack)?;
        let mut next = book.clone();
        next.edit().name = "New name".into();
        fs::write(root.join(PENDING), serde_json::to_vec(&next)?)?;
        fs::remove_file(&rack)?;
        assert!(load(&path)? == book);
        assert_eq!(fs::read(&rack)?, original);
        fs::write(&rack, "external edit")?;
        assert!(next.store(&path, &book).is_err());
        assert_eq!(fs::read(&rack)?, b"external edit");
        Ok(())
    }
    #[test]
    fn json_library_upgrades_only_on_save_and_recovers_interrupted_upgrade() -> Result<()> {
        let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let root = tmp.path();
        let path = root.join(INDEX);
        let book = sample()?;
        let old = Tree::new(&book, true)?;
        old.apply(root, &Tree::default())?;
        let json = serde_json::to_vec(&book)?;
        fs::write(&path, &json)?;
        assert!(load(&path)? == book);
        assert_eq!(fs::read(&path)?, json);
        let rack = root.join("Projects/My designs/North/Core/Edge.nxr");
        Document::read(&rack)?;
        let legacy_rack = fs::read(&rack)?;
        let mut next = book.clone();
        next.edit().devices[0].local_name = "Üplink 東京".into();
        let encoded = binary::pack(&binary::encode(&next)?)?;
        fs::write(root.join(PENDING), encoded)?;
        Tree::new(&next, false)?.apply(root, &old)?;
        assert!(load(&path)? == book);
        assert_eq!(fs::read(&rack)?, legacy_rack);
        store(&next, &path, Some(&book))?;
        assert!(load(&path)? == next);
        for f in [
            path,
            rack,
            root.join("Projects/My designs/My designs.nxp"),
            root.join("Templates/Edge.nxt"),
        ] {
            let bytes = fs::read(f)?;
            assert!(bytes.starts_with(b"NXRS"));
            assert!(!binary::legacy(&bytes));
        }
        Ok(())
    }
    #[test]
    fn binary_rejects_bad_version_truncation_corruption_and_wrong_type() -> Result<()> {
        let rejected = Document::read(std::path::Path::new("unsupported.import"))
            .err()
            .expect("Unsupported extension");
        assert!(rejected.to_string().contains(".nxp"));
        let book = sample()?;
        let bytes = binary::pack(&binary::encode(&book)?)?;
        assert!(binary::decode::<Document>(&bytes).is_err());
        for i in [0, 4, 8, 16, bytes.len() - 1] {
            let mut corrupt = bytes.clone();
            corrupt[i] ^= 1;
            assert!(binary::decode::<Book>(&corrupt).is_err());
        }
        for i in [0, 5, 36, bytes.len() - 1] {
            assert!(binary::decode::<Book>(&bytes[..i]).is_err());
        }
        let mut trailing = binary::encode(&book)?;
        trailing.push(1);
        assert!(binary::decode::<Book>(&binary::pack(&trailing)?).is_err());
        Ok(())
    }
    #[test]
    fn measure_studio_decode_on_synthetic_racks() -> Result<()> {
        let mut book = sample()?;
        let mut design = book.edit().clone();
        let unit = design.devices[0].clone();
        design.devices = (0..21)
            .map(|i| super::super::data::Placement {
                start: 1 + i * 2,
                local_name: format!("Server {i}"),
                ..unit.clone()
            })
            .collect();
        book.plans = (0..200)
            .map(|i| {
                let mut plan = Design {
                    name: format!("Rack {i}"),
                    ..design.clone()
                };
                for (j, mount) in plan.devices.iter_mut().enumerate() {
                    let sku = (j * 31 + i * 17) % 47;
                    mount.local_name = format!("AZ{}-r{i}-node{j}", i % 3);
                    mount.item.name = format!("Compute server {sku}");
                    mount.item.id = format!("unit_{sku}");
                }
                plan
            })
            .collect();
        book.validate()?;
        let old = serde_json::to_vec(&book)?;
        let new = binary::pack(&binary::encode(&book)?)?;
        assert!(binary::decode::<Book>(&new)? == book);
        let measure = |bytes: &[u8]| -> Result<u128> {
            let mut samples = vec![];
            for _ in 0..11 {
                let time = std::time::Instant::now();
                let result = binary::decode::<Book>(std::hint::black_box(bytes))?;
                samples.push(time.elapsed().as_micros());
                assert!(result == book);
            }
            samples.sort_unstable();
            Ok(samples[5])
        };
        println!(
            "Studio 200 racks / 4200 devices. Median of 11 reads. JSON {} bytes {} us. NXRS {} bytes {} us.",
            old.len(),
            measure(&old)?,
            new.len(),
            measure(&new)?
        );
        Ok(())
    }
    #[test]
    fn safe_names_and_two_window_merge() -> Result<()> {
        let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let path = tmp.path().join(INDEX);
        let mut book = sample()?;
        book.new_group(0, None, "../../escape".into())?;
        book.new_group(0, None, "CON".into())?;
        book.add_design(0, None);
        store(&book, &path, None)?;
        let mut first = book.clone();
        first.active = 0;
        first.edit().name = "A".into();
        let mut second = book.clone();
        second.active = 1;
        second.edit().name = "B".into();
        let mut stale = first.clone();
        first.commit_edit(&path, &book)?;
        second.commit_edit(&path, &book)?;
        stale.edit().name = "C".into();
        assert!(stale.commit_edit(&path, &book).is_err());
        let merged = load(&path)?;
        assert_eq!(merged.plans[0].name, "A");
        assert_eq!(merged.plans[1].name, "B");
        assert!(!tmp.path().join("escape").exists());
        Ok(())
    }
}
