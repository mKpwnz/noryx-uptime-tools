use std::{env, fs, path::PathBuf};

fn main() {
    const PACK: &str = "assets/icons/icons.svgpack";
    println!("cargo:rerun-if-changed={PACK}");
    let icons = fs::read(PACK).expect("read bundled SVG catalogue");
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&icons, 6);
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo build directory"));
    fs::write(output.join("icons.zlib"), compressed).expect("write compressed SVG catalogue");
}
