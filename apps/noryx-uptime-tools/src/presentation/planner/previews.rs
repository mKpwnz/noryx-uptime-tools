//! Derived hardware images. A miss or damaged file always falls back to rendering.
use super::{Item, Mesh, Model};
use crate::save::{bounded_read, regular_path};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};

fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
use image::RgbaImage;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const MAX_BYTES: usize = 32 * 1024 * 1024;
type Pair = (RgbaImage, RgbaImage);

struct Entry {
    path: PathBuf,
    fingerprint: String,
}

impl Entry {
    fn new(
        root: &Path,
        model: &Model,
        game: Option<&Path>,
        item: &Item,
        width: u32,
    ) -> Result<Self> {
        let slot = hash(&serde_json::to_vec(&(
            &item.source,
            item.workshop,
            &item.kind,
            &item.id,
            item.cassettes,
        ))?);
        let source = if let Some(path) = &model.path {
            let glb = hash(&bounded_read(path, 48 * 1024 * 1024)?);
            let mut pips = String::new();
            if let Some((stem, _)) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.rsplit_once('_'))
            {
                let markers = path.with_file_name(format!("{stem}.pips.json"));
                if markers.try_exists()? {
                    pips = hash(&bounded_read(&markers, 512 * 1024)?);
                }
            }
            format!("{glb}:{pips}")
        } else {
            let path = game.context("Missing game")?.join("Uptime.pck");
            regular_path(&path)?;
            let info = path.metadata()?;
            format!(
                "{:?}:{:?}:{}:{:?}",
                path,
                model.preview(),
                info.len(),
                info.modified()?
            )
        };
        // Bump when side projection, materials or crop changes.
        let fingerprint = hash(&serde_json::to_vec(&(
            "sides-v1",
            &slot,
            source,
            &model.name,
            item.height,
            width,
        ))?);
        Ok(Self {
            path: root.join(format!("{slot}.nxpreview")),
            fingerprint,
        })
    }

    fn read(&self) -> Result<Pair> {
        let bytes = bounded_read(&self.path, MAX_BYTES as u64)?;
        ensure!(
            bytes.len() > 136 && bytes.starts_with(self.fingerprint.as_bytes()),
            "Stale image"
        );
        ensure!(
            hash(&bytes[128..]).as_bytes() == &bytes[64..128],
            "Invalid preview"
        );
        let w = u32::from_le_bytes(bytes[128..132].try_into()?);
        let h = u32::from_le_bytes(bytes[132..136].try_into()?);
        ensure!(
            (1..=896).contains(&w) && (1..=4800).contains(&h),
            "Invalid preview size"
        );
        let size = (w * h * 4) as usize;
        let mut data = zstd::bulk::decompress(&bytes[136..], size * 2)?;
        ensure!(data.len() == size * 2, "Incomplete image");
        let back = data.split_off(size);
        Ok((
            RgbaImage::from_raw(w, h, data).context("Front")?,
            RgbaImage::from_raw(w, h, back).context("Back")?,
        ))
    }

    fn write(&self, images: &Pair) -> Result<()> {
        let (front, back) = images;
        ensure!(
            front.dimensions() == back.dimensions(),
            "Inconsistent sides"
        );
        let mut bytes = front.width().to_le_bytes().to_vec();
        bytes.extend(front.height().to_le_bytes());
        let mut raw = front.as_raw().clone();
        raw.extend_from_slice(back.as_raw());
        bytes.extend(zstd::bulk::compress(&raw, 1)?);
        ensure!(bytes.len() + 128 <= MAX_BYTES, "Preview too large");
        let parent = self.path.parent().context("Missing folder")?;
        if !parent.try_exists()? {
            regular_path(parent.parent().context("Missing root")?)?;
            fs::create_dir_all(parent)?;
        }
        regular_path(parent)?;
        if self.path.try_exists()? {
            regular_path(&self.path)?;
        }
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        temp.write_all(self.fingerprint.as_bytes())?;
        temp.write_all(hash(&bytes).as_bytes())?;
        temp.write_all(&bytes)?;
        temp.persist(&self.path)?;
        Ok(())
    }
}

pub(super) fn sides(
    root: Option<&Path>,
    model: &Model,
    game: Option<&Path>,
    item: &Item,
    width: u32,
) -> Result<Pair> {
    let entry = root.and_then(|dir| Entry::new(dir, model, game, item, width).ok());
    if let Some(pair) = entry.as_ref().and_then(|e| e.read().ok()) {
        return Ok(pair);
    }
    let mesh = Mesh::hardware(model, game, true, item.cassettes)?;
    let pair = (
        mesh.side_at(item.height, width, false)?,
        mesh.side_at(item.height, width, true)?,
    );
    if let Some(entry) = entry {
        let _ = entry.write(&pair);
    }
    Ok(pair)
}

#[test]
fn preview_pair_checks_key_and_corruption() -> Result<()> {
    let dir = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
    let entry = Entry {
        path: dir.path().join("test.nxpreview"),
        fingerprint: hash(b"version1"),
    };
    let pair = (
        RgbaImage::new(8, 4),
        RgbaImage::from_pixel(8, 4, image::Rgba([1, 2, 3, 4])),
    );
    entry.write(&pair)?;
    assert_eq!(entry.read()?, pair);
    let next = Entry {
        path: entry.path.clone(),
        fingerprint: hash(b"version2"),
    };
    assert!(next.read().is_err());
    next.write(&pair)?;
    assert!(entry.read().is_err());
    let mut bytes = fs::read(&next.path)?;
    bytes[140] ^= 1;
    fs::write(&next.path, bytes)?;
    assert!(next.read().is_err());
    Ok(())
}
