//! Read one catalogue-matched static product. No resource loader, paths from
//! the pack, scripts, external dependencies or persistent outputs.
mod hq;
mod nodes;
use super::*;
use crate::explorer::references::Preview;
use anyhow::{Context, bail};
use std::io::{BufReader, Read, Seek, SeekFrom};

fn number(r: &mut impl Read) -> Result<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}
fn wide(r: &mut impl Read) -> Result<u64> {
    let mut b = [0; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}
struct Import {
    offset: u64,
    length: usize,
}
fn index(
    r: &mut (impl Read + Seek),
    preview: Preview<'_>,
    mut hq: Option<&mut hq::Materials>,
) -> Result<(Import, Option<Import>)> {
    let (key, suffix) = match preview {
        Preview::Render(key)
            if [
                "host_",
                "switch_",
                "appliance_",
                "gateway_",
                "edd_",
                "pp_",
                "mpo_tray_",
                "mpo_slot_blank",
                "mpo_cassette_16f",
                "mpo_adapter_plate",
                "mpo_plate_tray_",
                "bp_",
                "hcm_",
                "hbb_",
                "rack_",
            ]
            .iter()
            .any(|prefix| key.starts_with(prefix)) =>
        {
            (key, "_render")
        }
        Preview::Component(
            key @ ("crash-cart" | "jhook_50mm" | "nic_module_2xSFP" | "lc_fiber_dual" | "rj45_jack"
            | "sfp_dac_module" | "sfp_aoc_module" | "qsfp_aoc_module" | "qsfp_dd_aoc_module"
            | "qsfp_module" | "qsfp_dd_module" | "power_plug_c13"),
        ) => (key, ""),
        Preview::Kit("Kit_UPSBridge" | "Kit_FieldDiag") => ("crash-cart", ""),
        _ => bail!("Unknown preview"),
    };
    ensure!(
        !key.is_empty()
            && key.len() <= 128
            && key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')),
        "Invalid SDK key"
    );
    let prefix = format!(".godot/imported/{key}{suffix}.glb-");
    ensure!(
        number(r)? == u32::from_le_bytes(*b"GDPC") && number(r)? == 4 && number(r)? == 4,
        "Unsupported package"
    );
    r.seek(SeekFrom::Start(20))?;
    ensure!(number(r)? == 2, "Unsupported or protected directory");
    let base = wide(r)?;
    let dir = wide(r)?;
    ensure!(
        dir > base
            && r.seek(SeekFrom::End(0))?
                .checked_sub(dir)
                .is_some_and(|len| len <= 32 << 20),
        "Invalid directory"
    );
    r.seek(SeekFrom::Start(dir))?;
    let count = number(r)?;
    ensure!(count <= 65536, "Large index");
    let mut result = None;
    let mut palette = None;
    let mut name = [0; 4096];
    for _ in 0..count {
        let n = number(r)? as usize;
        let name = name.get_mut(..n).context("Long path")?;
        r.read_exact(name)?;
        let off = wide(r)?;
        let len = wide(r)?;
        let mut digest = [0; 16];
        r.read_exact(&mut digest)?;
        let flags = number(r)?;
        let path = std::str::from_utf8(name)?.trim_end_matches('\0');
        if let Some(hq) = hq.as_mut()
            && let Some(at) = base.checked_add(off)
        {
            hq.record(path, at, len, dir, flags);
        }
        let matches = |start: &str, end: &str| {
            path.strip_prefix(start)
                .and_then(|v| v.strip_suffix(end))
                .is_some_and(|s| s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        };
        let target = if matches(&prefix, ".scn") {
            &mut result
        } else if matches(".godot/imported/T_Dev_Palette.png-", ".ctex") {
            &mut palette
        } else {
            continue;
        };
        let at = base.checked_add(off).context("Invalid offset")?;
        ensure!(
            flags == 0
                && target.is_none()
                && (16..=32 << 20).contains(&len)
                && at.checked_add(len).is_some_and(|end| end <= dir),
            "Unsupported or ambiguous resource"
        );
        *target = Some(Import {
            offset: at,
            length: len as usize,
        });
    }
    Ok((result.context("No matching import")?, palette))
}
fn palette(f: &mut (impl Read + Seek), entry: Import) -> Result<RgbaImage> {
    ensure!(entry.length <= 65536, "Palette too large");
    f.seek(SeekFrom::Start(entry.offset))?;
    let mut r = f.take(entry.length as u64);
    ensure!(
        number(&mut r)? == u32::from_le_bytes(*b"GST2") && number(&mut r)? == 1,
        "Unknown texture"
    );
    ensure!(
        number(&mut r)? == 128 && number(&mut r)? == 128,
        "Unknown dimensions"
    );
    for _ in 0..5 {
        number(&mut r)?;
    }
    ensure!(
        number(&mut r)? == 2 && number(&mut r)? == 0x00800080 && number(&mut r)? == 0,
        "Unknown texture layout"
    );
    number(&mut r)?;
    let len = number(&mut r)? as usize;
    ensure!(len <= 65536, "Unexpected image size");
    let mut data = vec![0; len];
    r.read_exact(&mut data)?;
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(data), image::ImageFormat::WebP);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(128);
    limits.max_image_height = Some(128);
    limits.max_alloc = Some(1 << 20);
    reader.limits(limits);
    Ok(reader.decode()?.into_rgba8())
}
fn scene(
    f: &mut (impl Read + Seek),
    preview: Preview<'_>,
    hq: Option<&mut hq::Materials>,
) -> Result<(Vec<u8>, Option<Arc<RgbaImage>>)> {
    let (
        Import {
            offset: at,
            length: len,
        },
        colors,
    ) = index(f, preview, hq)?;
    let colors = colors
        .and_then(|entry| palette(f, entry).ok())
        .map(Arc::new);
    f.seek(SeekFrom::Start(at))?;
    let mut stream = f.take(len as u64);
    ensure!(
        number(&mut stream)? == u32::from_le_bytes(*b"RSCC") && number(&mut stream)? == 2,
        "Unsupported compression"
    );
    let block = number(&mut stream)? as usize;
    let size = number(&mut stream)? as usize;
    ensure!(
        block == 4096 && (96..=64 << 20).contains(&size),
        "Unexpected resource size"
    );
    let sizes = (0..=size / block)
        .map(|_| number(&mut stream))
        .collect::<Result<Vec<_>>>()?;
    let mut data = vec![0; size];
    let mut decoder = zstd::bulk::Decompressor::new()?;
    let mut input = [0; 8192];
    for (out, n) in data.chunks_mut(block).zip(sizes) {
        let buf = input.get_mut(..n as usize).context("Invalid block")?;
        stream.read_exact(buf)?;
        ensure!(
            decoder.decompress_to_buffer(buf, out)? == out.len(),
            "Incomplete block"
        );
    }
    Ok((data, colors))
}
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let (data, tail) = self.0.split_at_checked(len).context("Short resource")?;
        self.0 = tail;
        Ok(data)
    }
    fn u(&mut self) -> Result<u32> {
        number(&mut self.0)
    }
    fn count(&mut self, limit: u32) -> Result<usize> {
        let n = self.u()?;
        ensure!(n <= limit, "Excess count {n}");
        Ok(n as usize)
    }
    fn text(&mut self) -> Result<&'a str> {
        let n = self.count(4096)?;
        Ok(std::str::from_utf8(self.take(n)?)?.trim_end_matches('\0'))
    }
}
struct Table<'a> {
    names: Vec<&'a str>,
    offsets: Vec<usize>,
    external: Vec<&'a str>,
}
fn resources<'a>(data: &'a [u8], kind: &str) -> Result<Table<'a>> {
    let mut r = Reader(data);
    ensure!(
        r.u()? == 0 && r.u()? == 0 && r.u()? == 4,
        "Unsupported Godot header"
    );
    r.u()?;
    let ver = r.u()?;
    ensure!(
        (5..=6).contains(&ver) && r.text()? == kind,
        "Unexpected format {ver}"
    );
    r.take(8)?;
    let flags = r.u()?;
    ensure!(flags & !3 == 0, "Unsupported flags {flags}");
    r.take(8 + 44)?;
    let names = (0..r.count(16384)?)
        .map(|_| r.text())
        .collect::<Result<Vec<_>>>()?;
    let mut external = Vec::new();
    for _ in 0..r.count(4096)? {
        r.text()?;
        external.push(r.text()?);
        if flags & 2 != 0 {
            r.take(8)?;
        }
    }
    let mut offsets = vec![];
    for _ in 0..r.count(4096)? {
        r.text()?;
        let pos = usize::try_from(wide(&mut r.0)?)?;
        ensure!(
            pos < data.len() && offsets.last().is_none_or(|&prev| prev < pos),
            "Invalid resource offset"
        );
        offsets.push(pos);
    }
    Ok(Table {
        names,
        offsets,
        external,
    })
}
#[derive(Default)]
struct Surface<'a> {
    name: &'a str,
    material: Option<usize>,
    external: Option<usize>,
    format: u64,
    count: usize,
    primitive: u64,
    vertex: &'a [u8],
    attr: &'a [u8],
    indices: &'a [u8],
    index_count: usize,
    bounds: [f32; 6],
    uv_scale: [f32; 4],
}
impl<'a> Reader<'a> {
    fn array(&mut self, limit: u32) -> Result<usize> {
        ensure!(self.u()? == 30, "Expected array");
        self.count(limit)
    }
    fn int(&mut self) -> Result<u64> {
        match self.u()? {
            3 => Ok(self.u()?.into()),
            40 => wide(&mut self.0),
            t => bail!("Expected integer, got {t}"),
        }
    }
    fn bytes(&mut self) -> Result<&'a [u8]> {
        ensure!(self.u()? == 31, "Expected bytes");
        let n = self.count(32 << 20)?;
        let b = self.take(n)?;
        self.take((4 - n % 4) % 4)?;
        Ok(b)
    }
    // Skip only inert Variant payloads. Object references are never followed.
    fn skip(&mut self, depth: u8) -> Result<()> {
        ensure!(depth < 6, "Nested array");
        match self.u()? {
            1 => {}
            2..=4 => {
                self.take(4)?;
            }
            5 | 44 => {
                self.text()?;
            }
            10 | 40 | 41 => {
                self.take(8)?;
            }
            11 | 20 | 50 => {
                self.take(16)?;
            }
            12 => {
                self.take(12)?;
            }
            15 => {
                self.take(24)?;
            }
            22 => {
                let lens = self.u()?;
                let count = (lens & 0xffff) + ((lens >> 16) & 0x7fff);
                ensure!(count <= 4096, "Long NodePath");
                for _ in 0..count {
                    let word = self.u()?;
                    if word >> 31 != 0 {
                        self.take((word & 0x7fffffff) as usize)?;
                    }
                }
            }
            26 => {
                for _ in 0..self.count(4096)? {
                    self.skip(depth + 1)?;
                    self.skip(depth + 1)?;
                }
            }
            34 => {
                for _ in 0..self.count(4096)? {
                    self.text()?;
                }
            }
            24 => match self.u()? {
                0 => {}
                2 | 3 => {
                    self.take(4)?;
                }
                _ => bail!("Unsupported reference"),
            },
            30 => {
                for _ in 0..self.count(4096)? {
                    self.skip(depth + 1)?;
                }
            }
            31 => {
                let n = self.count(32 << 20)?;
                self.take(n.next_multiple_of(4))?;
            }
            32 | 33 => {
                let n = self.count(1 << 20)?;
                self.take(n * 4)?;
            }
            t => bail!("Unsupported metadata type {t}"),
        }
        Ok(())
    }
    fn surface(&mut self) -> Result<Surface<'a>> {
        let mut s = Surface::default();
        ensure!(self.u()? == 26, "Expected dictionary");
        for _ in 0..self.count(64)? {
            ensure!(matches!(self.u()?, 5 | 44), "Invalid key");
            match self.text()? {
                "name" => {
                    ensure!(matches!(self.u()?, 5 | 44), "Invalid name");
                    s.name = self.text()?;
                }
                "material" => {
                    ensure!(self.u()? == 24, "Invalid material reference");
                    match self.u()? {
                        2 => s.material = Some(self.u()? as usize),
                        3 => s.external = Some(self.u()? as usize),
                        0 => {}
                        _ => bail!("Unsupported material"),
                    }
                }
                "format" => s.format = self.int()?,
                "primitive" => s.primitive = self.int()?,
                "vertex_count" => s.count = usize::try_from(self.int()?)?,
                "index_count" => s.index_count = usize::try_from(self.int()?)?,
                "vertex_data" => s.vertex = self.bytes()?,
                "attribute_data" => s.attr = self.bytes()?,
                "index_data" => s.indices = self.bytes()?,
                "uv_scale" => {
                    ensure!(self.u()? == 50, "Invalid UV transform");
                    for v in &mut s.uv_scale {
                        *v = f32::from_bits(self.u()?);
                    }
                }
                "aabb" => {
                    ensure!(self.u()? == 15, "Invalid bounds");
                    for f in &mut s.bounds {
                        *f = f32::from_bits(self.u()?);
                    }
                }
                _ => self.skip(0)?,
            }
        }
        Ok(s)
    }
}
struct Finish {
    color: [f32; 3],
    pbr: [f32; 2],
    albedo: Option<usize>,
    image: Option<Arc<RgbaImage>>,
    scale: [f32; 2],
}

impl Finish {
    fn read(r: &mut Reader<'_>, names: &[&str]) -> Result<Self> {
        let mut color = [1.; 3];
        let mut pbr = [0., 1.];
        let mut albedo = None;
        let mut scale = [1.; 2];
        let unit = |r: &mut Reader<'_>| -> Result<f32> {
            let v = f32::from_bits(r.u()?);
            ensure!((0.0..=1.0).contains(&v), "Invalid material");
            Ok(v)
        };
        for _ in 0..r.count(256)? {
            match *names
                .get(r.u()? as usize)
                .context("Unknown material property")?
            {
                "albedo_texture" => {
                    ensure!(r.u()? == 24, "Invalid texture");
                    match r.u()? {
                        3 => albedo = Some(r.u()? as usize),
                        2 => {
                            r.u()?;
                        }
                        0 => {}
                        _ => bail!("Unsupported image reference"),
                    }
                }
                "uv1_scale" => {
                    ensure!(r.u()? == 12, "Invalid UV scale");
                    for x in &mut scale {
                        *x = f32::from_bits(r.u()?);
                        ensure!(x.abs() <= 4096., "Invalid UV scale");
                    }
                    r.u()?;
                }
                "albedo_color" => {
                    ensure!(r.u()? == 20, "Invalid albedo");
                    for c in &mut color {
                        let v = unit(r)?;
                        *c = if v <= 0.04045 {
                            v / 12.92
                        } else {
                            ((v + 0.055) / 1.055).powf(2.4)
                        };
                    }
                    unit(r)?;
                }
                field @ ("metallic" | "roughness") => {
                    ensure!(r.u()? == 4, "Invalid material type");
                    pbr[usize::from(field == "roughness")] = unit(r)?;
                }
                _ => r.skip(0)?,
            }
        }
        Ok(Self {
            color,
            pbr,
            albedo,
            scale,
            image: None,
        })
    }
}

// Decode only static surfaces, embedded material values and placement data.
// No script, animation, external resource or engine node is instantiated.
fn parts(
    data: &[u8],
    texture: &Option<Arc<RgbaImage>>,
    preview: Preview<'_>,
    finishes_ext: &std::collections::BTreeMap<usize, Finish>,
) -> Result<Vec<Part>> {
    let Table { names, offsets, .. } = resources(data, "PackedScene")?;
    let mut meshes = std::collections::BTreeMap::new();
    let mut finishes = std::collections::BTreeMap::new();
    let mut layout = None;
    let mut total = 0usize;
    for (id, pos) in offsets.into_iter().enumerate() {
        let mut r = Reader(&data[pos..]);
        let kind = r.text()?;
        match kind {
            "StandardMaterial3D" => {
                finishes.insert(id, Finish::read(&mut r, &names)?);
                continue;
            }
            "PackedScene" | "ArrayMesh" => {}
            _ => continue,
        }
        for _ in 0..r.count(128)? {
            let key = *names.get(r.u()? as usize).context("Invalid property")?;
            match (kind, key) {
                ("ArrayMesh", "_surfaces") => {
                    let n = r.array(256)?;
                    total += n;
                    ensure!(total <= 4096, "Too many surfaces");
                    let array = (0..n).map(|_| r.surface()).collect::<Result<Vec<_>>>()?;
                    if array.iter().any(|s| s.format & 2 != 0) {
                        ensure!(meshes.insert(id, array).is_none(), "Duplicate mesh");
                    }
                }
                ("PackedScene", "_bundled") => {
                    ensure!(layout.is_none(), "Conflicting layouts");
                    layout = Some(nodes::Nodes::read(&mut r)?);
                }
                _ => r.skip(0)?,
            }
        }
    }
    let placements = layout.context("Missing layout")?.placements(preview)?;
    let mut result = Vec::new();
    let mut budget = 8_000_000usize;
    for (id, t) in placements {
        for surface in meshes.get(&id).context("Missing static mesh")? {
            budget = budget
                .checked_sub(surface.count)
                .and_then(|b| b.checked_sub(surface.index_count))
                .context("Large model")?;
            ensure!(result.len() < 2048, "Too many parts");
            let mut part = surface.part(texture)?;
            if let Some(material) = surface
                .material
                .and_then(|id| finishes.get(&id))
                .or_else(|| surface.external.and_then(|id| finishes_ext.get(&id)))
            {
                part.color = material.color;
                part.material = material.pbr;
                if let Some(img) = &material.image {
                    part.texture = Some(img.clone());
                }
                if material.scale != [1.; 2] {
                    for v in &mut part.vertices {
                        v.uv[0] *= material.scale[0];
                        v.uv[1] *= material.scale[1];
                    }
                }
            }
            nodes::transform(&mut part, t)?;
            result.push(part);
        }
    }
    Ok(result)
}
fn normal(data: &[u8]) -> [f32; 3] {
    let oct = |a, b| f32::from(u16::from_le_bytes([a, b])) / 32767.5 - 1.;
    let x = oct(data[0], data[1]);
    let y = oct(data[2], data[3]);
    let z = 1. - x.abs() - y.abs();
    let t = (-z).max(0.);
    Vec3::new(x - t.copysign(x), y - t.copysign(y), z)
        .normalize()
        .to_array()
}
impl Surface<'_> {
    fn part(&self, texture: &Option<Arc<RgbaImage>>) -> Result<Part> {
        let n = self.count;
        ensure!(
            self.primitive == 3
                && (3..=1_000_000).contains(&n)
                && (3..=3_000_000).contains(&self.index_count)
                && self.index_count.is_multiple_of(3),
            "Unsupported topology"
        );
        // Godot 4 format v2: positions, octahedral normals/tangents, separate UVs.
        ensure!(
            matches!(
                self.format,
                0x8_0000_1017
                    | 0x8_0000_1013
                    | 0x8_2000_1017
                    | 0x8_2000_1007
                    | 0x8_0000_1037
                    | 0x8_2000_1037
            ),
            "Unsupported vertex layout {:x}",
            self.format
        );
        let packed = self.format & (1 << 29) != 0;
        let pos_size = if packed { 8 } else { 12 };
        let uv_size = (if packed { 4 } else { 8 }) * (self.format & 0x30).count_ones() as usize;
        let stride = if !packed && self.format & 4 != 0 {
            8
        } else {
            4
        };
        let width = if n <= 65536 { 2 } else { 4 };
        ensure!(
            self.vertex.len() == n * (pos_size + stride)
                && self.attr.len() == uv_size * n
                && self.indices.len() == self.index_count * width,
            "Invalid buffer sizes"
        );
        let (positions, normals) = self.vertex.split_at(n * pos_size);
        let mut vertices = Vec::with_capacity(n);
        for (i, (pos, dir)) in positions
            .chunks_exact(pos_size)
            .zip(normals.chunks_exact(stride))
            .enumerate()
        {
            let uv = &self.attr[i * uv_size..];
            let read = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            let axis = Vec3::from_array(normal(dir));
            let (p, uv, normal) = if packed {
                let fraction = |b: &[u8]| f32::from(u16::from_le_bytes([b[0], b[1]])) / 65535.;
                let p = std::array::from_fn(|i| {
                    self.bounds[i] + fraction(&pos[i * 2..]) * self.bounds[3 + i]
                });
                let uv = std::array::from_fn(|i| {
                    if uv_size == 0 {
                        return 0.;
                    }
                    let v = fraction(&uv[i * 2..]);
                    if self.uv_scale == [0.; 4] {
                        v
                    } else {
                        (v - 0.5) * self.uv_scale[i]
                    }
                });
                let angle = (fraction(&pos[6..]) * 2. - 1.).abs() * std::f32::consts::PI;
                (p, uv, Mat3::from_axis_angle(axis, angle) * Vec3::Z)
            } else {
                (
                    [read(pos), read(&pos[4..]), read(&pos[8..])],
                    [read(uv), read(&uv[4..])],
                    axis,
                )
            };
            ensure!(
                p.iter().chain(&uv).all(|v| v.abs() < 10000.),
                "Invalid vertex"
            );
            vertices.push(Vertex {
                p,
                n: normal.to_array(),
                uv,
                tint: [1.; 3],
            });
        }
        let mut ids = Vec::with_capacity(self.index_count);
        for bytes in self.indices.chunks_exact(width) {
            let i = if width == 2 {
                u16::from_le_bytes(bytes.try_into()?) as usize
            } else {
                u32::from_le_bytes(bytes.try_into()?) as usize
            };
            ensure!(i < n, "Invalid mesh index");
            ids.push(i);
        }
        for tri in ids.chunks_exact_mut(3) {
            tri.swap(1, 2);
        }
        let map = if self.name == "M_Dev_Palette" {
            texture.clone()
        } else {
            None
        };
        let color = if map.is_some() {
            [1.; 3]
        } else if self.name.contains("Perf") || self.name.contains("Honey") {
            [0.045, 0.049, 0.055]
        } else if self.name.contains("Lid") {
            [0.22, 0.23, 0.25]
        } else {
            [0.32, 0.34, 0.37]
        };
        Ok(Part {
            slots: vec![0],
            vertices,
            ids,
            color,
            texture: map,
            material: [0.36, 0.52],
        })
    }
}
impl Mesh {
    pub(crate) fn vanilla(game: &Path, preview: Preview<'_>) -> Result<Self> {
        match preview {
            Preview::Render("rack_24u_half") => Self::rack(game, 24, false),
            Preview::Render("rack_42u_full") => Self::rack(game, 42, false),
            Preview::Render("rack_48u_full") => Self::rack(game, 48, false),
            _ => Self::vanilla_quality(game, preview, true),
        }
    }
    pub(crate) fn installed(game: &Path, preview: Preview<'_>) -> bool {
        let path = game.join("Uptime.pck");
        crate::save::regular_path(&path).is_ok()
            && std::fs::File::open(path)
                .is_ok_and(|f| index(&mut BufReader::new(f), preview, None).is_ok())
    }
    pub(crate) fn vanilla_quality(game: &Path, preview: Preview<'_>, hq: bool) -> Result<Self> {
        let mut mesh = Self::vanilla_mesh(game, preview, hq)?;
        mesh.populate_panel(game, preview, hq, 0)?;
        Ok(mesh)
    }
    pub(super) fn vanilla_mesh(game: &Path, preview: Preview<'_>, hq: bool) -> Result<Self> {
        let path = game.join("Uptime.pck");
        crate::save::regular_path(&path)?;
        let mut f = BufReader::new(std::fs::File::open(path)?);
        let mut materials = hq::Materials::default();
        let (data, texture) = scene(&mut f, preview, hq.then_some(&mut materials))?;
        let mut external = std::collections::BTreeMap::new();
        if hq {
            let table = resources(&data, "PackedScene")?;
            for (id, path) in table.external.into_iter().enumerate().take(128) {
                if let Ok(material) = materials.resolve(&mut f, path) {
                    external.insert(id, material);
                }
            }
        }
        let parts = parts(&data, &texture, preview, &external)?;
        let mesh = Self {
            parts,
            markers: vec![],
            scene: OnceLock::new(),
        };
        Bounds::new(&mesh)?;
        Ok(mesh)
    }
}
#[test]
#[ignore = "Read installed Uptime models without creating any files"]
fn gateway_materials_match_rack_quality() -> Result<()> {
    let game = std::env::var("NORYX_TEST_GAME")?;
    let game = Path::new(&game);
    for id in [
        "appliance_2x1g_2x10g",
        "appliance_4x10g",
        "appliance_2x10g_2x25g",
        "appliance_4x100g",
        "appliance_4x400g",
    ] {
        let preview = Preview::Render(id);
        let mesh = Mesh::vanilla(game, preview)?;
        let rack = Mesh::vanilla_quality(game, preview, true)?;
        let maps = mesh.parts.iter().filter(|p| p.texture.is_some()).count();
        eprintln!("{id}: {maps} textured surfaces");
        let render = |mesh: &Mesh| mesh.render(Default::default(), false, (480, 300));
        ensure!(
            render(&mesh)? == render(&rack)?,
            "Gateway materials differ for {id}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "Installed Uptime, synthetic in-memory previews only"]
fn rack_sources() -> Result<()> {
    let game = std::env::var("NORYX_TEST_GAME")?;
    let root = std::env::var("NORYX_TEST_ROOT")?;
    let p = crate::explorer::products::read(Path::new(&game), Path::new(&root))?;
    let mut families = std::collections::BTreeSet::new();
    let mut textured = 0;
    for m in &p.models {
        if m.category != "Rack" && !families.insert(m.category) {
            continue;
        }
        let Some(preview) = m.preview() else { continue };
        let mesh = Mesh::vanilla_quality(Path::new(&game), preview, true)?;
        let bounds = Bounds::new(&mesh)?;
        let maps = mesh
            .parts
            .iter()
            .filter(|v| v.texture.as_ref().is_some_and(|t| t.width() > 128))
            .count();
        eprintln!(
            "{} {} {:?} {:?} center {:?} maps {maps}",
            m.category,
            m.name,
            m.specs
                .iter()
                .filter(|(k, _)| matches!(*k, "Height" | "Capacity" | "Form"))
                .collect::<Vec<_>>(),
            bounds.half * bounds.span * 2.,
            bounds.center
        );
        textured += maps;
    }
    assert!(textured > 0);
    Ok(())
}
#[test]
fn rejects_protected_or_ambiguous_imports() {
    use std::io::Cursor;
    let mut header = Vec::from(*b"GDPC");
    for word in [4u32, 4, 8, 0, 2] {
        header.extend(word.to_le_bytes());
    }
    header.extend(40u64.to_le_bytes());
    header.extend(56u64.to_le_bytes());
    header.extend([0; 16]);
    header.extend(1u32.to_le_bytes());
    let name = b".godot/imported/host_test_render.glb-0123456789abcdef0123456789abcdef.scn";
    let mut entry = Vec::from((name.len() as u32).to_le_bytes());
    entry.extend(name);
    entry.extend(0u64.to_le_bytes());
    entry.extend(16u64.to_le_bytes());
    entry.extend([0; 20]);
    header.extend(&entry);
    let valid =
        |data: &[u8]| index(&mut Cursor::new(data), Preview::Render("host_test"), None).is_ok();
    assert!(valid(&header));
    for invalid in [
        Preview::Render("host_../other"),
        Preview::Component("world"),
        Preview::Kit("Frame"),
    ] {
        assert!(index(&mut Cursor::new(&header), invalid, None).is_err());
    }
    header[20] = 3;
    assert!(!valid(&header));
    header[20] = 2;
    let flags = header.len() - 4;
    header[flags] = 1;
    assert!(!valid(&header));
    header[flags] = 0;
    header[56] = 2;
    header.extend(entry);
    assert!(!valid(&header));
    assert!(
        parts(
            &[0; 100],
            &None,
            Preview::Render("host_test"),
            &Default::default()
        )
        .is_err()
    );
}
#[test]
#[ignore = "Requires installed Uptime and an isolated catalogue directory"]
fn installed_meshes() -> Result<()> {
    let game = std::env::var("NORYX_TEST_GAME")?;
    let root = std::env::var("NORYX_TEST_ROOT")?;
    let package = crate::explorer::products::read(Path::new(&game), Path::new(&root))?;
    let mut coverage = std::collections::BTreeMap::new();
    let mut mapped = 0;
    let mut rendered = 0;
    for model in package.models {
        let counts = coverage.entry(model.category).or_insert((0usize, 0usize));
        counts.1 += 1;
        let Some(preview) = model.preview() else {
            continue;
        };
        mapped += 1;
        let mesh = match Mesh::vanilla(Path::new(&game), preview) {
            Ok(mesh) => mesh,
            Err(e) => {
                eprintln!("{preview:?} {e}");
                continue;
            }
        };
        let has_color = mesh
            .parts
            .iter()
            .any(|p| p.texture.is_some() || p.material != [0.36, 0.52]);
        if !has_color {
            eprintln!("Missing material {preview:?}");
            continue;
        }
        let frame = mesh.render(Default::default(), false, (400, 240))?;
        let visible = frame
            .pixels()
            .filter(|p| p[0].max(p[1]).max(p[2]) > 55)
            .count();
        if visible < 20 {
            eprintln!("Dark or empty {preview:?} {visible}");
            continue;
        }
        counts.0 += 1;
        rendered += 1;
    }
    eprintln!("{coverage:?} {rendered}/{mapped} rendered");
    if package.pack.manifest.version == "0.2.1" {
        ensure!(
            mapped == 93 && coverage["Cable"] == (17, 21) && coverage["Kit"] == (2, 2),
            "Missing expected catalogue matches"
        );
    }
    ensure!(mapped >= 90 && rendered == mapped, "Incomplete coverage");

    Ok(())
}
