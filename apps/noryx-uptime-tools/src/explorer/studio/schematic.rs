//! Dimensional view from the installed SDK. Connector positions are illustrative.
use super::{Marker, Mesh, Part, Vertex};
use glam::Vec3;
use serde_json::Value;

#[derive(Clone, Debug)]
pub struct Chassis {
    size: Vec3,
    ports: usize,
    inlets: usize,
    bays: usize,
    switch: bool,
    pub reference: Option<String>,
}
impl Chassis {
    pub fn parse(base: &Value) -> Option<Self> {
        let envelope = &base["envelope"];
        let dimension = |key: &str| {
            envelope[key]
                .as_f64()
                .filter(|v| (0.001..=4.0).contains(v))
                .map(|v| v as f32)
        };
        let count = |key: &str| base[key].as_u64().unwrap_or_default().min(256) as usize;
        Some(Self {
            size: Vec3::new(
                2. * dimension("half_width_m")?,
                dimension("height_m")?,
                dimension("depth_m")?,
            ),
            ports: count("physical_nics"),
            inlets: count("psu_inlets"),
            bays: count("disk_bays"),
            switch: base["kind"] == "switch",
            reference: crate::explorer::references::key(base),
        })
    }
}

impl Part {
    fn block(&mut self, center: Vec3, size: Vec3, tint: [f32; 3]) {
        for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
            for sign in [-1., 1.] {
                let n = u.cross(v) * sign;
                let start = self.vertices.len();
                for (a, b) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                    let p = center + (n + u * sign * a + v * b) * size * 0.5;
                    self.vertices.push(Vertex {
                        p: p.to_array(),
                        n: n.to_array(),
                        uv: [0., 0.],
                        tint,
                    });
                }
                self.ids.extend([0, 1, 2, 2, 3, 0].map(|i| i + start));
            }
        }
    }
}
impl Mesh {
    pub fn schematic(base: &Chassis) -> Self {
        let mut part = Part {
            slots: vec![0],
            vertices: vec![],
            ids: vec![],
            color: [1.; 3],
            material: [0.18, 0.63],
            texture: None,
        };
        let mut markers = vec![];
        let size = base.size;
        part.block(Vec3::ZERO, size, [0.145, 0.16, 0.19]);
        for sign in [-1., 1.] {
            part.block(
                Vec3::new(0., 0., sign * size.z * 0.5),
                size * Vec3::new(0.94, 0.88, 0.) + Vec3::Z * 0.003,
                [0.025, 0.031, 0.043],
            );
        }
        // Split the rear panel between power and host networking. Fit each
        // bank to its own region without inventing port positions from IDs.
        for (count, front, offset, width, kind) in [
            (base.bays, true, 0., 0.86, 0),
            (
                base.ports,
                base.switch,
                if base.switch { 0. } else { -0.14 },
                if base.switch { 0.86 } else { 0.57 },
                1,
            ),
            (base.inlets, false, 0.315, 0.235, 2),
        ] {
            if count == 0 {
                continue;
            }
            let pitch = [0.107, 0.016, 0.054][kind];
            let cols = ((size.x * width / pitch).round() as usize).clamp(1, count);
            let rows = count.div_ceil(cols);
            let step = Vec3::new(
                (size.x * width / cols as f32).min(pitch),
                (size.y * 0.8 / rows as f32).min(pitch * 0.75),
                0.004,
            );
            let sign = if front { 1. } else { -1. };
            for i in 0..count {
                let p = Vec3::new(
                    size.x * offset + step.x * ((i % cols) as f32 + 0.5 - cols as f32 / 2.),
                    step.y * (rows as f32 / 2. - 0.5 - (i / cols) as f32),
                    sign * (size.z * 0.5 + 0.003),
                );
                part.block(p, step * Vec3::new(0.93, 0.87, 1.), [0.29, 0.32, 0.36]);
                part.block(
                    p + Vec3::Z * sign * 0.002,
                    step * Vec3::new(0.77, 0.64, 0.6),
                    [0.008, 0.014, 0.022],
                );
                let led = p + step * Vec3::new(-0.31, 0.18, sign);
                part.block(led, step * Vec3::new(0.07, 0.085, 0.13), [0.01, 0.62, 0.85]);
                if kind != 0 {
                    markers.push(Marker {
                        p: (p + Vec3::Z * sign * 0.006).to_array(),
                        power: kind == 2,
                        psu: false,
                    });
                }
            }
        }
        Self {
            parts: vec![part],
            markers,
            scene: Default::default(),
        }
    }
}
