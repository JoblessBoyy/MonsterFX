//! Embeds the bundled fonts so typography never depends on what is installed on the PC.
use std::{env, fs, path::Path};
fn main() {
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../assets/fonts");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut f: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "ttf")).collect();
    f.sort();
    let items: String = f.iter().map(|p| format!("({:?}, include_bytes!({:?})),\n", p.file_name().unwrap().to_str().unwrap(), p.canonicalize().unwrap())).collect();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("fonts.rs"), format!("pub static BUNDLED: &[(&str, &[u8])] = &[\n{items}];")).unwrap();
}
