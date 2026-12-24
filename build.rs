use std::path::Path;
use std::{env, fs};

fn main() {
    slint_build::compile("ui/app.slint").expect("the interface compiles");
    clips();
}

/// Builds every display clip into the program.
fn clips() {
    let root = env::var("CARGO_MANIFEST_DIR").expect("set by cargo");
    let folder = Path::new(&root).join("assets/clips");
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut files: Vec<_> =
        fs::read_dir(&folder).expect("the clips are there").map(|e| e.expect("readable").path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "lkd"));
    files.sort();
    let list: String = files
        .iter()
        .map(|f| format!("({:?}, include_bytes!({f:?}) as &[u8]),\n", f.file_stem().expect("has a name")))
        .collect();
    let out = Path::new(&env::var("OUT_DIR").expect("set by cargo")).join("clips.rs");
    fs::write(out, format!("&[\n{list}]")).expect("writable");
}
