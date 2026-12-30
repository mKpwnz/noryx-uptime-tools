mod desktop {
    include!("../../build-support/desktop.rs");
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    desktop::build_desktop(
        "NORYX | Uptime Tools",
        "noryx-uptime-tools.exe",
        std::path::Path::new("../../crates/noryx-ui/assets"),
        "#0792f1",
    )?;
    let output = std::path::PathBuf::from(std::env::var("OUT_DIR")?);
    bundle_floorplans(&output)?;
    let mut summary = format!(
        "NORYX | Uptime Tools {}\nFull license texts: https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v{}/noryx-uptime-tools-v{}-licenses.txt\n\n{}",
        std::env::var("CARGO_PKG_VERSION")?,
        std::env::var("CARGO_PKG_VERSION")?,
        std::env::var("CARGO_PKG_VERSION")?,
        std::fs::read_to_string("../../LICENSE")?
    );
    for path in [
        "assets/fonts/OFL.txt",
        "assets/MAP_ICONS_LICENSE.txt",
        "assets/icons/LICENSE.md",
        "NOTICE-LUCIDE",
    ] {
        let source = std::path::Path::new("../../crates/noryx-ui").join(path);
        println!("cargo:rerun-if-changed={}", source.display());
        let text = std::fs::read_to_string(source)?;
        if text.len() > 64 * 1024 {
            return Err("Asset attribution exceeds limit".into());
        }
        summary.push_str(&format!("\n=== {path} ===\n{text}\n"));
    }
    std::fs::write(output.join("license-summary.txt"), summary)?;
    Ok(())
}

// Keep the themed SVGs portable and independent of the display resolution.
fn bundle_floorplans(output: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    for site in ["garage", "basement", "small_colo", "small_campus"] {
        let path = format!("assets/floorplans/0.2.2/{site}-background.svg");
        println!("cargo:rerun-if-changed={path}");
        // Theme only the bundled SVG. The shared vector masters stay untouched.
        let mut svg = std::fs::read_to_string(path)?;
        for (replacement, colors) in [
            ("121214", "141819"),
            ("1d1d21", "1c2022"),
            ("35353f", "303638 364448 383f41"),
            ("29292f", "293337 262b2e"),
            ("25252b", "253033 252e30 252b2e 252b2d"),
            ("151518", "131d20"),
            ("202024", "222b2e"),
            ("60606a", "577075 53666a 596266 545d60 505d61"),
            ("46464e", "42484a 424a4d 434b4e 474e50"),
            ("797982", "737e83 768388 717b7f 666f72 738e91"),
            ("b9b9c1", "939c9e a1adaf b1b9bc b2c6c6 b3bfc1 ccd5d6"),
            ("efeff1", "ebf3ee f6f7f7"),
        ] {
            for color in colors.split_whitespace() {
                svg = svg.replace(&format!("#{color}"), &format!("#{replacement}"));
            }
        }
        let svg = anchor_grid(&svg)?;
        std::fs::write(output.join(format!("{site}.svg")), svg)?;
    }
    Ok(())
}

// resvg rounds a repeating pattern's period to whole device pixels. Over
// dozens of cells the error moves the grid away from the floor coordinates.
// Expand the four bundled Carbon R2 grids once, in the floor's own SVG space.
fn anchor_grid(svg: &str) -> Result<String, Box<dyn std::error::Error>> {
    use resvg::usvg::roxmltree::Document;

    let doc = Document::parse(svg)?;
    let pattern = doc
        .descendants()
        .find(|n| n.attribute("id") == Some("dots"))
        .ok_or("Missing grid")?;
    let dot = pattern
        .children()
        .find(|n| n.has_tag_name("circle"))
        .ok_or("Missing grid dot")?;
    let floor = doc
        .descendants()
        .find(|n| n.attribute("fill") == Some("url(#dots)"))
        .ok_or("Missing floor")?;
    let pitch = pattern
        .attribute("width")
        .ok_or("Missing grid pitch")?
        .parse::<i32>()?;
    let radius = dot.attribute("r").ok_or("Missing radius")?.parse::<f32>()?;
    let fill = dot.attribute("fill").ok_or("Missing grid color")?;
    let opacity = floor.attribute("opacity").ok_or("Missing grid opacity")?;
    if pattern.range().end > floor.range().start
        || pattern.attribute("width") != pattern.attribute("height")
        || pattern.attribute("patternUnits") != Some("userSpaceOnUse")
        || !(1..=1000).contains(&pitch)
        || !radius.is_finite()
        || radius <= 0.
        || radius >= pitch as f32 * 0.5
    {
        return Err("Unexpected floor grid dimensions".into());
    }
    let cx = dot
        .attribute("cx")
        .ok_or("Missing grid x")?
        .parse::<i32>()?;
    let cy = dot
        .attribute("cy")
        .ok_or("Missing grid y")?
        .parse::<i32>()?;
    if !(0..pitch).contains(&cx) || !(0..pitch).contains(&cy) {
        return Err("Grid origin outside cell".into());
    }
    let outline = floor.attribute("d").ok_or("Missing grid outline")?;
    let paths = grid_rows(outline, pitch, [cx, cy], radius, fill, opacity)?;
    if paths.is_empty() {
        return Err("Empty floor grid".into());
    }
    let mut output = svg.to_owned();
    output.replace_range(floor.range(), &format!(r#"<g id="floor-grid">{paths}</g>"#));
    output.replace_range(pattern.range(), "");
    Ok(output)
}

fn grid_rows(
    outline: &str,
    pitch: i32,
    [cx, cy]: [i32; 2],
    radius: f32,
    fill: &str,
    opacity: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    use std::fmt::Write;

    let mut paths = String::new();
    let mut remaining = 12000usize;
    for strip in outline.split_terminator('Z') {
        let [left, top, right, bottom] = floor_strip(strip)?;
        let columns = (left - cx).div_euclid(pitch)..=(right - cx).div_euclid(pitch);
        for row in (top - cy).div_euclid(pitch)..=(bottom - cy).div_euclid(pitch) {
            let y = row * pitch + cy;
            if y < top || y >= bottom {
                continue;
            }
            let mut line = String::new();
            for col in columns.clone() {
                let x = col * pitch + cx;
                if x < left || x >= right {
                    continue;
                }
                remaining = remaining.checked_sub(1).ok_or("Floor grid too large")?;
                let diameter = 2. * radius;
                write!(
                    line,
                    "M{x} {y}m-{radius} 0a{radius} {radius} 0 1 0 {diameter} 0a{radius} {radius} 0 1 0 -{diameter} 0Z"
                )?;
            }
            if !line.is_empty() {
                write!(
                    paths,
                    r#"<path fill="{fill}" fill-opacity="{opacity}" d="{line}"/>"#
                )?;
            }
        }
    }
    Ok(paths)
}

// The bundled outlines are horizontal strips in integer centimetres.
// Reject changes to that contract rather than drawing over walls or voids.
fn floor_strip(strip: &str) -> Result<[i32; 4], Box<dyn std::error::Error>> {
    let invalid = "Unsupported floor strip";
    let strip = strip.strip_prefix('M').ok_or(invalid)?;
    let (left, strip) = strip.split_once(' ').ok_or(invalid)?;
    let (top, strip) = strip.split_once('H').ok_or(invalid)?;
    let (right, strip) = strip.split_once('V').ok_or(invalid)?;
    let (bottom, back) = strip.split_once('H').ok_or(invalid)?;
    let coord = |s: &str| s.strip_suffix(".0").unwrap_or(s).parse::<i32>();
    let bounds = [coord(left)?, coord(top)?, coord(right)?, coord(bottom)?];
    if left != back
        || bounds[0] >= bounds[2]
        || bounds[1] >= bounds[3]
        || bounds.iter().any(|c| !(-20000..=20000).contains(c))
    {
        return Err(invalid.into());
    }
    Ok(bounds)
}
