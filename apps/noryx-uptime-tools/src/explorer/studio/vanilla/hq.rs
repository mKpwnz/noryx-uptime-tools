//! Read only static device materials and base-color maps inside the same PCK.
//! Names are lookup keys, never filesystem paths. No Godot loader or scripts.
use super::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Materials {
    entries: BTreeMap<String, Option<Import>>,
    maps: BTreeMap<String, Arc<RgbaImage>>,
    budget: usize,
}

fn safe(name: &str) -> bool {
    name.len() <= 96
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}

impl Materials {
    pub(super) fn record(&mut self, path: &str, at: u64, size: u64, end: u64, flags: u32) {
        let Some((_, name)) = path.rsplit_once('/') else {
            return;
        };
        let key = if path.starts_with(".godot/exported/") && name.starts_with("export-") {
            let Some((_, key)) = name.split_once("-M_Dev_") else {
                return;
            };
            if !key.ends_with(".res") {
                return;
            }
            format!("M_Dev_{key}")
        } else if path.starts_with(".godot/imported/T_Dev_") && name.ends_with(".bptc.ctex") {
            let Some((key, _)) = name.split_once(".png-") else {
                return;
            };
            format!("{key}.png")
        } else {
            return;
        };
        if !safe(&key) || self.entries.len() >= 512 {
            return;
        }
        let entry =
            (flags == 0 && size <= 8 << 20 && at.checked_add(size).is_some_and(|v| v <= end))
                .then_some(Import {
                    offset: at,
                    length: size as usize,
                });
        self.entries
            .entry(key)
            .and_modify(|v| *v = None)
            .or_insert(entry);
    }

    fn bytes(&mut self, f: &mut (impl Read + Seek), key: &str, limit: usize) -> Result<Vec<u8>> {
        let e = self
            .entries
            .get(key)
            .and_then(Option::as_ref)
            .context("No unique material")?;
        self.budget += e.length;
        ensure!(
            self.budget <= 32 << 20 && e.length <= limit,
            "Material budget"
        );
        f.seek(SeekFrom::Start(e.offset))?;
        let mut bytes = vec![0; e.length];
        f.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    pub(super) fn resolve(&mut self, f: &mut (impl Read + Seek), path: &str) -> Result<Finish> {
        let name = path
            .strip_prefix("res://models/kit/materials/")
            .and_then(|v| v.strip_suffix(".tres"))
            .context("Not a device material")?;
        ensure!(
            safe(name) && name.starts_with("M_Dev_"),
            "Invalid material name"
        );
        let bytes = self.bytes(f, &format!("{name}.res"), 65536)?;
        ensure!(bytes.starts_with(b"RSRC"), "Unexpected material");
        let table = resources(&bytes[4..], "StandardMaterial3D")?;
        ensure!(table.offsets.len() == 1, "Ambiguous material");
        let mut r = Reader(bytes.get(table.offsets[0]..).context("Invalid offset")?);
        ensure!(r.text()? == "StandardMaterial3D", "Unknown material");
        let mut finish = Finish::read(&mut r, &table.names)?;
        if let Some(id) = finish.albedo {
            let key = table
                .external
                .get(id)
                .and_then(|s| s.strip_prefix("res://models/kit/textures/"))
                .context("Unknown texture")?;
            ensure!(safe(key) && key.starts_with("T_Dev_"), "Unexpected texture");
            if key != "T_Dev_Palette.png" {
                if !self.maps.contains_key(key) {
                    let bytes = self.bytes(f, key, 8 << 20)?;
                    self.maps.insert(key.to_owned(), Arc::new(decode(&bytes)?));
                }
                finish.image = self.maps.get(key).cloned();
            }
        }
        Ok(finish)
    }
}

fn decode(data: &[u8]) -> Result<RgbaImage> {
    let mut r = Reader(data);
    ensure!(r.take(4)? == b"GST2" && r.u()? == 1, "Unknown image");
    let (w, h) = (r.u()?, r.u()?);
    ensure!(
        (4..=2048).contains(&w)
            && (4..=2048).contains(&h)
            && w.is_multiple_of(4)
            && h.is_multiple_of(4),
        "Invalid size"
    );
    r.take(20)?;
    ensure!(
        r.u()? == 0 && r.u()? == (w | (h << 16)) && r.u()? <= 12 && r.u()? == 22,
        "Expected BC7"
    );
    let blocks = r.take((w * h) as usize)?;
    let mut pixels = RgbaImage::new(w, h);
    for (i, b) in blocks.chunks_exact(16).enumerate() {
        let x = (i as u32 % (w / 4)) * 4;
        let y = (i as u32 / (w / 4)) * 4;
        let mut tile = [0u8; 64];
        bcdec_rs::bc7(b, &mut tile, 16);
        for j in 0..4 {
            let start = ((y + j) * w + x) as usize * 4;
            pixels.as_flat_samples_mut().samples[start..start + 16]
                .copy_from_slice(&tile[j as usize * 16..j as usize * 16 + 16]);
        }
    }
    Ok(pixels)
}
#[test]
fn rejects_short_or_oversized_maps() {
    assert!(decode(b"GST2").is_err());
    let mut header = Vec::from(*b"GST2");
    for n in [1u32, 4096, 4096] {
        header.extend(n.to_le_bytes());
    }
    assert!(decode(&header).is_err());
}
