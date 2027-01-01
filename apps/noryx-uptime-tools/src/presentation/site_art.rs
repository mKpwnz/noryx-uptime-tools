//! Small isometric illustrations from Mira's Islands site footprints. No game assets.
use gpui::{Div, ObjectFit, RenderImage, div, img, prelude::*, px};
use resvg::{tiny_skia, usvg};
use std::sync::{Arc, LazyLock};

type Building = [i32; 5];
const SITES: [&[Building]; 5] = [
    &[
        [0, 0, 42, 38, 27],
        [52, 0, 44, 38, 44],
        [0, 48, 42, 34, 19],
        [52, 48, 44, 34, 26],
    ],
    &[[13, 18, 66, 50, 21]],
    &[[5, 4, 80, 40, 28], [5, 52, 48, 30, 18]],
    &[[5, 9, 84, 66, 12], [12, 16, 30, 20, 20]],
    &[[0, 0, 29, 76, 25], [37, 0, 28, 76, 25], [73, 0, 28, 76, 25]],
];
fn render(site: &[Building]) -> Option<Arc<RenderImage>> {
    let mut svg = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="460" height="292" viewBox="-2 8 230 146">"#,
    );
    let point = |x: i32, y: i32, z: i32| {
        format!(
            "{:.2},{:.2}",
            108. + f64::from(x - y) * 0.98,
            57. + f64::from(x + y) * 0.46 - f64::from(z)
        )
    };
    let mut face = |[x, y, z]: [i32; 3], [dx, dy, dz]: [i32; 3], color: &str, edge: &str| {
        let coords = if dz == 0 {
            [
                point(x, y, z),
                point(x + dx, y, z),
                point(x + dx, y + dy, z),
                point(x, y + dy, z),
            ]
        } else {
            [
                point(x, y, z),
                point(x + dx, y + dy, z),
                point(x + dx, y + dy, z + dz),
                point(x, y, z + dz),
            ]
        };
        svg.push_str(&format!(
            r#"<polygon points="{}" fill="{color}" stroke="{edge}" stroke-width=".7"/>"#,
            coords.join(" ")
        ));
    };
    face([-5, -6, 0], [111, 94, 0], "#172c44", "#387299");
    for &[x, y, w, d, h] in site {
        let front = y + d;
        face([x, front, 0], [w, 0, h], "#28476a", "#6687a7");
        face([x + w, y, 0], [0, d, h], "#152e4e", "#506e90");
        for z in (4..h - 3).step_by(7) {
            for u in (x + 3..x + w - 4).step_by(6) {
                face(
                    [u, front, z],
                    [4, 0, 3],
                    if (z + u + x) % 5 < 2 {
                        "#77deff"
                    } else {
                        "#142b46"
                    },
                    "none",
                );
            }
            face([x + w, y + 3, z], [0, d - 6, 2], "#335679", "none");
        }
        face([x, y, h], [w, d, 0], "#708fab", "#b9d1e4");
        face([x + 3, y + 3, h], [w - 6, d - 6, 0], "#55748e", "#99b9d4");
        for u in (x + 6..x + w - 10).step_by(12) {
            face([u, y + 6, h + 1], [8, 7, 0], "#1d3650", "none");
            face([u, y + 6, h + 3], [8, 7, 0], "#a4bdd2", "none");
        }
    }
    svg.push_str("</svg>");
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(460, 292)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    let mut pixels = pixmap.take();
    for p in pixels.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(
        image::RgbaImage::from_raw(460, 292, pixels)?,
    )])))
}
pub(super) fn illustration(name: &str, width: f32) -> Div {
    static IMAGES: LazyLock<[Option<Arc<RenderImage>>; 5]> = LazyLock::new(|| SITES.map(render));
    let key = name.to_lowercase().replace('_', " ");
    let index = if key.contains("garage") {
        1
    } else if key.contains("basement") {
        3
    } else if key.contains("colo") {
        4
    } else if key.contains("small dc") || key.contains("data center") {
        2
    } else {
        0
    };
    div()
        .w(px(width))
        .h(px(width * 146. / 230.))
        .flex_none()
        .when_some(IMAGES[index].clone(), |v, image| {
            v.child(img(image).size_full().object_fit(ObjectFit::Contain))
        })
}
#[test]
fn all_site_illustrations_have_visible_geometry() {
    for site in SITES {
        assert!(render(site).is_some());
    }
}
