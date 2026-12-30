//! Deliberately narrow GLB 2 reader for Uptime's baked, indexed hardware meshes.
//! Only inline PNG textures and a single transform-free mesh are accepted.
use super::{Marker, Mesh, Part, Vertex};
use crate::save::bounded_read;
use anyhow::{Context, Result, bail, ensure};
use glam::Vec3;
use image::{ImageFormat, ImageReader, RgbaImage};
use serde_json::Value;
use std::{collections::HashMap, path::Path, sync::Arc};

fn index(v: &Value) -> Result<usize> {
    Ok(usize::try_from(v.as_u64().context("Missing GLB index")?)?)
}
fn offset(v: &Value) -> Result<usize> {
    if v.is_null() { Ok(0) } else { index(v) }
}
fn word(bytes: &[u8], start: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(
        bytes
            .get(start..start + 4)
            .context("Short GLB")?
            .try_into()?,
    ) as usize)
}
struct Document<'a> {
    root: Value,
    bin: &'a [u8],
    textures: HashMap<usize, Arc<RgbaImage>>,
    pixels: u64,
}
impl<'a> Document<'a> {
    fn parse(data: &'a [u8]) -> Result<Self> {
        ensure!(
            data.starts_with(b"glTF")
                && word(data, 4)? == 2
                && word(data, 8)? == data.len()
                && word(data, 16)? == 0x4e4f534a,
            "Expected GLB 2.0"
        );
        let n = word(data, 12)?;
        ensure!(
            n <= 4 * 1024 * 1024
                && n + 28 <= data.len()
                && word(data, n + 24)? == 0x004e4942
                && word(data, n + 20)? == data.len() - n - 28,
            "Invalid GLB chunks"
        );
        let root: Value = serde_json::from_slice(&data[20..20 + n])?;
        ensure!(
            root["buffers"].as_array().is_some_and(|v| v.len() == 1)
                && root["buffers"][0]["uri"].is_null(),
            "External buffers unavailable"
        );
        ensure!(
            root["meshes"].as_array().is_some_and(|v| v.len() == 1)
                && root["nodes"].as_array().is_some_and(|v| v.len() == 1)
                && root["nodes"][0]["mesh"] == 0
                && ["matrix", "translation", "rotation", "scale", "skin"]
                    .iter()
                    .all(|k| root["nodes"][0][*k].is_null()),
            "Preview requires a baked hardware mesh"
        );
        Ok(Self {
            root,
            bin: &data[n + 28..],
            textures: HashMap::new(),
            pixels: 0,
        })
    }
    fn view(&self, i: usize) -> Result<&'a [u8]> {
        let view = &self.root["bufferViews"][i];
        ensure!(view["buffer"] == 0, "Invalid buffer");
        let start = offset(&view["byteOffset"])?;
        let end = start
            .checked_add(index(&view["byteLength"])?)
            .context("Invalid buffer length")?;
        self.bin.get(start..end).context("Out-of-range buffer")
    }
    fn rows(
        &self,
        a: &Value,
        size: usize,
        limit: usize,
    ) -> Result<impl Iterator<Item = &'a [u8]> + use<'a>> {
        let i = index(&a["bufferView"])?;
        let stride = offset(&self.root["bufferViews"][i]["byteStride"])?;
        let stride = if stride == 0 { size } else { stride };
        let count = index(&a["count"])?;
        ensure!(
            (size..=252).contains(&stride) && (1..=limit).contains(&count) && a["sparse"].is_null(),
            "Unsupported accessor"
        );
        let data = self
            .view(i)?
            .get(offset(&a["byteOffset"])?..)
            .context("Invalid offset")?;
        ensure!(
            data.len() >= (count - 1) * stride + size,
            "Truncated accessor"
        );
        Ok(data.chunks(stride).take(count))
    }
    fn floats<const N: usize>(&self, i: &Value, limit: usize) -> Result<Vec<[f32; N]>> {
        let a = &self.root["accessors"][index(i)?];
        ensure!(
            a["componentType"] == 5126 && a["type"] == format!("VEC{N}"),
            "Expected float vertex data"
        );
        self.rows(a, 4 * N, limit)?
            .map(|row| {
                let v: [f32; N] = std::array::from_fn(|k| {
                    f32::from_le_bytes(row[k * 4..k * 4 + 4].try_into().unwrap())
                });
                ensure!(
                    v.iter().all(|x| x.is_finite() && x.abs() < 1e6),
                    "Invalid vertex"
                );
                Ok(v)
            })
            .collect()
    }
    fn texture(&mut self, texture: &Value) -> Result<Arc<RgbaImage>> {
        let id = index(&self.root["textures"][index(&texture["index"])?]["source"])?;
        if let Some(t) = self.textures.get(&id) {
            return Ok(t.clone());
        }
        let image = &self.root["images"][id];
        ensure!(
            image["mimeType"] == "image/png" && image["uri"].is_null(),
            "Only embedded PNG textures are supported"
        );
        let data = self.view(index(&image["bufferView"])?)?;
        let (w, h) = ImageReader::with_format(std::io::Cursor::new(data), ImageFormat::Png)
            .into_dimensions()?;
        ensure!(
            w > 0 && h > 0 && w <= 8192 && h <= 8192,
            "Texture size unsupported"
        );
        self.pixels += u64::from(w) * u64::from(h);
        ensure!(self.pixels <= 24 * 1024 * 1024, "Texture budget exceeded");
        let t = Arc::new(image::load_from_memory_with_format(data, ImageFormat::Png)?.into_rgba8());
        self.textures.insert(id, t.clone());
        Ok(t)
    }
    fn colors(&self, attr: &Value, n: usize) -> Result<Vec<[f32; 3]>> {
        if attr.is_null() {
            return Ok(vec![[1.; 3]; n]);
        }
        let a = &self.root["accessors"][index(attr)?];
        let width = match a["type"].as_str() {
            Some("VEC3") => 3,
            Some("VEC4") => 4,
            _ => bail!("Expected RGB or RGBA vertex colours"),
        };
        let size = match index(&a["componentType"])? {
            5121 if a["normalized"] == true => 1,
            5123 if a["normalized"] == true => 2,
            5126 => 4,
            _ => bail!("Invalid GLB vertex colour encoding"),
        };
        ensure!(index(&a["count"])? == n, "Mismatched vertex colour count");
        self.rows(a, width * size, n)?
            .map(|row| {
                let rgb: [f32; 3] = std::array::from_fn(|i| match size {
                    1 => row[i] as f32 / 255.,
                    2 => {
                        u16::from_le_bytes(row[2 * i..2 * i + 2].try_into().unwrap()) as f32
                            / 65535.
                    }
                    _ => f32::from_le_bytes(row[4 * i..4 * i + 4].try_into().unwrap()),
                });
                ensure!(
                    rgb.iter().all(|v| (0.0..=1.0).contains(v)),
                    "Invalid linear vertex colour"
                );
                Ok(rgb)
            })
            .collect()
    }
    fn mesh(mut self) -> Result<Mesh> {
        let mut mesh = Mesh {
            parts: vec![],
            scene: Default::default(),
            markers: vec![],
        };
        let mut vertices = 1_500_000;
        let mut indices = 2_400_000;
        let primitives = self.root["meshes"][0]["primitives"]
            .as_array()
            .context("No primitives")?;
        ensure!(
            (1..=256).contains(&primitives.len()),
            "Unsupported part count"
        );
        for p in primitives.clone() {
            ensure!(p.get("mode").is_none_or(|v| v == 4), "Expected triangles");
            let attrs = &p["attributes"];
            let positions = self.floats::<3>(&attrs["POSITION"], vertices)?;
            let n = positions.len();
            let normals = attrs
                .get("NORMAL")
                .map(|value| self.floats::<3>(value, n))
                .transpose()?;
            let m = if p["material"].is_null() {
                &Value::Null
            } else {
                &self.root["materials"][index(&p["material"])?]
            };
            let pbr = &m["pbrMetallicRoughness"];
            let color = std::array::from_fn(|k| {
                pbr["baseColorFactor"][k]
                    .as_f64()
                    .unwrap_or(1.)
                    .clamp(0., 1.) as f32
            });
            let colors = self.colors(&attrs["COLOR_0"], n)?;
            let material = [
                pbr["metallicFactor"].as_f64().unwrap_or(1.).clamp(0., 1.) as f32,
                pbr["roughnessFactor"]
                    .as_f64()
                    .unwrap_or(1.)
                    .clamp(0.08, 1.) as f32,
            ];
            let tex = pbr["baseColorTexture"].clone();
            let (uv, texture) = if tex.is_null() {
                (vec![[0.; 2]; n], None)
            } else {
                let key = format!("TEXCOORD_{}", offset(&tex["texCoord"])?);
                (self.floats::<2>(&attrs[key], n)?, Some(self.texture(&tex)?))
            };
            ensure!(
                normals.as_ref().is_none_or(|values| values.len() == n) && uv.len() == n,
                "Mismatched vertex data"
            );
            let a = &self.root["accessors"]
                [index(&p["indices"]).context("Missing or invalid triangle indices")?];
            ensure!(a["type"] == "SCALAR", "Expected scalar indices");
            let size = match index(&a["componentType"])? {
                5121 => 1,
                5123 => 2,
                5125 => 4,
                _ => bail!("Invalid indices"),
            };
            let mut ids = Vec::new();
            for row in self.rows(a, size, indices)? {
                let mut b = [0; 4];
                b[..size].copy_from_slice(&row[..size]);
                let id = u32::from_le_bytes(b) as usize;
                ensure!(id < n, "Index outside mesh");
                ids.push(id);
            }
            ensure!(ids.len().is_multiple_of(3), "Invalid triangles");
            indices -= ids.len();
            let points = if let Some(normals) = normals {
                positions
                    .into_iter()
                    .zip(normals)
                    .zip(uv)
                    .zip(colors)
                    .map(|(((p, n), uv), tint)| Vertex { p, n, uv, tint })
                    .collect::<Vec<_>>()
            } else {
                // A shared corner can belong to faces with different normals.
                ensure!(ids.len() <= vertices, "Preview vertex budget exceeded");
                let points = flat_vertices(&positions, &uv, &colors, &ids);
                ids = (0..points.len()).collect();
                points
            };
            if points.is_empty() {
                continue;
            }
            vertices -= points.len();
            mesh.parts.push(Part {
                slots: vec![0],
                vertices: points,
                ids,
                color,
                material,
                texture,
            });
        }
        ensure!(!mesh.parts.is_empty(), "No drawable GLB triangles");
        Ok(mesh)
    }
}

fn flat_vertices(
    positions: &[[f32; 3]],
    uv: &[[f32; 2]],
    colors: &[[f32; 3]],
    ids: &[usize],
) -> Vec<Vertex> {
    let mut vertices = Vec::with_capacity(ids.len());
    for face in ids.chunks_exact(3) {
        let [a, b, c] = [face[0], face[1], face[2]].map(|i| Vec3::from_array(positions[i]));
        let Some(normal) = (b - a).cross(c - a).try_normalize() else {
            continue;
        };
        for &i in face {
            vertices.push(Vertex {
                p: positions[i],
                n: normal.to_array(),
                uv: uv[i],
                tint: colors[i],
            });
        }
    }
    vertices
}

pub(super) fn load(path: &Path) -> Result<Mesh> {
    let bytes = bounded_read(path, 48 * 1024 * 1024)?;
    let mut mesh = Document::parse(&bytes)?.mesh()?;
    if let Some(stem) = path
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.rsplit_once('_'))
        .map(|p| p.0)
        && let Ok(raw) = bounded_read(
            &path.with_file_name(format!("{stem}.pips.json")),
            512 * 1024,
        )
        && let Ok(json) = serde_json::from_slice::<Value>(&raw)
        && let Some(pips) = json["pips"].as_array()
    {
        mesh.markers = pips
            .iter()
            .take(256)
            .filter_map(|m| {
                let a = &m["xform"];
                let p = [
                    a[9].as_f64()? as f32,
                    a[10].as_f64()? as f32,
                    a[11].as_f64()? as f32,
                ];
                p.iter().all(|v| v.is_finite()).then_some(Marker {
                    p,
                    power: matches!(m["kind"].as_str(), Some("psu" | "power")),
                    psu: m["kind"] == "psu",
                })
            })
            .collect()
    }
    Ok(mesh)
}

#[test]
fn normalized_colors_use_rgb_not_alpha_and_respect_stride() {
    let mut doc = Document {
        root: serde_json::json!({"bufferViews":[{"buffer":0,"byteLength":8,"byteStride":4}],
          "accessors":[{"bufferView":0,"type":"VEC3","componentType":5121,"normalized":true,"count":2}]}),
        bin: &[255, 0, 0, 0, 0, 255, 0, 255],
        textures: Default::default(),
        pixels: 0,
    };
    assert_eq!(
        doc.colors(&0.into(), 2).unwrap(),
        [[1., 0., 0.], [0., 1., 0.]]
    );
    doc.root["accessors"][0]["normalized"] = false.into();
    assert!(doc.colors(&0.into(), 2).is_err());
    assert_eq!(doc.colors(&Value::Null, 1).unwrap(), [[1.; 3]]);
}

#[test]
fn rejects_truncated_and_overflowing_chunks() {
    assert!(Document::parse(b"glTF").is_err());
    let mut raw = *b"glTF\x02\0\0\0\x14\0\0\0\xff\xff\xff\xffJSON";
    assert!(Document::parse(&raw).is_err());
    raw[12..16].fill(0);
    assert!(Document::parse(&raw).is_err());
}

#[test]
fn missing_normals_keep_hard_edges_and_vertex_attributes() {
    let positions = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    let uv = [[0., 0.], [1., 0.], [0., 1.], [1., 1.]];
    let points = flat_vertices(&positions, &uv, &positions, &[0, 1, 2, 0, 3, 1, 0, 0, 0]);
    assert_eq!(points.len(), 6);
    assert!(points[..3].iter().all(|v| v.n == [0., 0., 1.]));
    assert!(points[3..].iter().all(|v| v.n == [0., 1., 0.]));
    assert_eq!(points[4].uv, uv[3]);
    assert_eq!(points[4].tint, positions[3]);
}

#[test]
fn document_allows_absent_but_rejects_broken_normals() {
    let mut data = Vec::new();
    for x in [0_f32, 0., 0., 1., 0., 0., 0., 1., 0.] {
        data.extend(x.to_le_bytes());
    }
    data.extend([0, 1, 2]);
    let root = serde_json::json!({
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],
        "accessors":[{"bufferView":0,"type":"VEC3","count":3,"componentType":5126},
        {"bufferView":1,"type":"SCALAR","count":3,"componentType":5121}],
        "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":3}]
    });
    let make = |root| Document {
        root,
        bin: &data,
        textures: Default::default(),
        pixels: 0,
    };
    let m = make(root.clone()).mesh().unwrap();
    assert_eq!(m.parts[0].ids, [0, 1, 2]);
    assert_eq!(m.parts[0].vertices[0].n, [0., 0., 1.]);
    let mut broken = root.clone();
    broken["meshes"][0]["primitives"][0]["attributes"]["NORMAL"] = 8.into();
    assert!(make(broken).mesh().is_err());
    let mut normal = root;
    normal["meshes"][0]["primitives"][0]["attributes"]["NORMAL"] = 0.into();
    assert_eq!(
        make(normal).mesh().unwrap().parts[0].vertices[1].n,
        [1., 0., 0.]
    );
}
