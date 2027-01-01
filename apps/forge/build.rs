use std::path::{Path, PathBuf};

fn walk(dir: &Path, head: &str, out: &mut Vec<(String, String)>) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort();
    for p in all {
        let name = format!("{head}{}", p.file_name().unwrap_or_default().to_string_lossy());
        if p.is_dir() {
            walk(&p, &format!("{name}/"), out);
        } else if name.ends_with(".md") {
            println!("cargo:rerun-if-changed={}", p.display());
            let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("cannot read {}: {e}", p.display()));
            out.push((name, text.replace("\r\n", "\n")));
        }
    }
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let mut all = Vec::new();
    println!("cargo:rerun-if-changed=build.rs");
    walk(&root.join("../../skill/livwerk"), "", &mut all);
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default());
    std::fs::write(out.join("skill.rs"), format!("&{all:?}")).unwrap_or_else(|e| panic!("cannot write skill.rs: {e}"));
}
