//! Decode inert PackedScene placement data only. No nodes are instantiated.
use super::*;
use glam::Affine3A;

#[derive(Default)]
enum Property {
    Transform(Affine3A),
    Mesh(usize),
    Visible(bool),
    #[default]
    Other,
}
impl Reader<'_> {
    fn property(&mut self) -> Result<Property> {
        let mut peek = Reader(self.0);
        match peek.u()? {
            17 => {
                self.u()?;
                let mut values = [0.; 12];
                for v in &mut values {
                    *v = f32::from_bits(self.u()?);
                }
                let basis = Mat3::from_cols_array(values[..9].try_into()?).transpose();
                let t = Affine3A::from_mat3_translation(basis, Vec3::from_slice(&values[9..]));
                ensure!(
                    t.is_finite() && basis.determinant().abs() > 1e-14,
                    "Invalid transform"
                );
                Ok(Property::Transform(t))
            }
            24 if peek.u()? == 2 => {
                self.take(8)?;
                Ok(Property::Mesh(self.u()? as usize))
            }
            2 => {
                self.u()?;
                Ok(Property::Visible(self.u()? != 0))
            }
            _ => {
                self.skip(0)?;
                Ok(Property::Other)
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Nodes<'a> {
    names: Vec<&'a str>,
    values: Vec<Property>,
    count: usize,
    words: &'a [u8],
}
impl<'a> Nodes<'a> {
    pub(super) fn read(r: &mut Reader<'a>) -> Result<Self> {
        let mut result = Self::default();
        ensure!(r.u()? == 26, "Invalid scene metadata");
        for _ in 0..r.count(32)? {
            ensure!(matches!(r.u()?, 5 | 44), "Unknown dictionary key");
            match r.text()? {
                "names" => {
                    ensure!(r.u()? == 34, "Expected names");
                    for _ in 0..r.count(16384)? {
                        result.names.push(r.text()?);
                    }
                }
                "variants" => {
                    for _ in 0..r.array(16384)? {
                        result.values.push(r.property()?);
                    }
                }
                "node_count" => result.count = usize::try_from(r.int()?)?,
                "nodes" => {
                    ensure!(r.u()? == 32, "Expected node list");
                    let n = r.count(262144)?;
                    result.words = r.take(n * 4)?;
                }
                "version" => ensure!(r.int()? == 3, "Unsupported node version"),
                _ => r.skip(0)?,
            }
        }
        Ok(result)
    }
    pub(super) fn placements(&self, preview: Preview<'_>) -> Result<Vec<(usize, Affine3A)>> {
        ensure!((1..=4096).contains(&self.count), "Invalid node count");
        let mut r = Reader(self.words);
        let mut hierarchy: Vec<(Affine3A, bool)> = Vec::new();
        let mut instances = Vec::new();
        for i in 0..self.count {
            let parent = r.u()?;
            let (global, mut visible) = if i == 0 && parent == u32::MAX {
                (Affine3A::IDENTITY, true)
            } else {
                *hierarchy.get(parent as usize).context("Unknown parent")?
            };
            r.u()?;
            let class = self
                .names
                .get(r.u()? as usize)
                .context("Invalid node type")?;
            let name = self
                .names
                .get((r.u()? & 0x3ffff) as usize)
                .context("Name")?;
            let include = match preview {
                Preview::Kit(target) => *name == target,
                Preview::Component("crash-cart") => !name.starts_with("Kit_"),
                _ => true,
            };
            ensure!(r.u()? == u32::MAX, "Nested scene");
            let mut local = Affine3A::IDENTITY;
            let mut mesh = None;
            for _ in 0..r.count(1024)? {
                let key = self
                    .names
                    .get(r.u()? as usize)
                    .context("Invalid property")?;
                let value = self
                    .values
                    .get(r.u()? as usize)
                    .context("Invalid property index")?;
                match (*key, value) {
                    ("transform", Property::Transform(t)) => local = *t,
                    ("mesh", Property::Mesh(id)) if *class == "MeshInstance3D" => mesh = Some(*id),
                    ("visible", Property::Visible(show)) => visible &= *show,
                    ("mesh" | "transform" | "visible" | "skin" | "top_level", _) => {
                        bail!("Unsupported placement")
                    }
                    _ => {}
                }
            }
            let groups = r.count(1024)?;
            r.take(groups * 4)?;
            let transform = global * local;
            hierarchy.push((transform, visible));
            if include
                && visible
                && let Some(id) = mesh
            {
                instances.push((id, transform));
            }
        }
        ensure!(
            r.0.is_empty() && !instances.is_empty(),
            "No complete static layout"
        );
        ensure!(
            !matches!(preview, Preview::Kit(_)) || instances.len() == 1,
            "Ambiguous kit"
        );
        Ok(instances)
    }
}

pub(super) fn transform(part: &mut Part, t: Affine3A) -> Result<()> {
    if t == Affine3A::IDENTITY {
        return Ok(());
    }
    let n = t.matrix3.inverse().transpose();
    for vertex in &mut part.vertices {
        let pos = t.transform_point3(Vec3::from_array(vertex.p));
        let dir = (n * Vec3::from_array(vertex.n)).normalize();
        ensure!(
            pos.is_finite() && pos.abs().max_element() < 10000. && dir.is_finite(),
            "Invalid placement"
        );
        vertex.p = pos.to_array();
        vertex.n = dir.to_array();
    }
    if t.matrix3.determinant() < 0. {
        for tri in part.ids.chunks_exact_mut(3) {
            tri.swap(1, 2);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kit_and_cart_do_not_overlap() -> Result<()> {
        let words = [
            u32::MAX,
            0,
            0,
            1,
            u32::MAX,
            1,
            2,
            0,
            0,
            0,
            0,
            0,
            3,
            u32::MAX,
            1,
            2,
            1,
            0,
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>();
        let mut scene = Nodes {
            count: 2,
            names: vec!["MeshInstance3D", "Frame", "mesh", "Kit_FieldDiag"],
            words: &words,
            values: vec![Property::Mesh(11), Property::Mesh(23)],
        };
        let kit = Preview::Kit("Kit_FieldDiag");
        assert_eq!(scene.placements(kit)?, vec![(23, Affine3A::IDENTITY)]);
        assert_eq!(
            scene.placements(Preview::Component("crash-cart"))?,
            vec![(11, Affine3A::IDENTITY)]
        );
        assert!(scene.placements(Preview::Kit("Kit_UPSBridge")).is_err());
        scene.names[1] = "Kit_FieldDiag";
        assert!(scene.placements(kit).is_err());
        scene.words = &words[..words.len() - 1];
        assert!(scene.placements(kit).is_err());
        Ok(())
    }
    #[test]
    fn local_placement_inherits_parent_transform() -> Result<()> {
        let words = [
            u32::MAX,
            0,
            0,
            1,
            u32::MAX,
            1,
            2,
            0,
            0,
            0,
            0,
            3,
            1,
            u32::MAX,
            2,
            4,
            1,
            2,
            2,
            0,
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>();
        let scene = Nodes {
            count: 2,
            names: vec!["Node3D", "Frame", "transform", "MeshInstance3D", "mesh"],
            words: &words,
            values: vec![
                Property::Transform(Affine3A::from_translation(Vec3::X)),
                Property::Mesh(1),
                Property::Transform(Affine3A::from_translation(Vec3::Z)),
            ],
        };
        let result = scene.placements(Preview::Component("rj45_jack"))?;
        assert_eq!(result[0].1.transform_point3(Vec3::ZERO), Vec3::X + Vec3::Z);
        Ok(())
    }
}
