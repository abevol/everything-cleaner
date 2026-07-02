use std::{env, path::PathBuf, fs};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let lib_dir = manifest_dir.join("lib");

    println!("cargo:rustc-link-search={}", lib_dir.display());
    println!("cargo:rustc-link-lib=Everything64");

    // Copy Everything64.dll to output directory
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let target_dir = out_dir.ancestors().nth(4).unwrap();
    let dll_src = manifest_dir.join("../../assets/Everything64.dll");
    let dll_dst = target_dir.join("Everything64.dll");
    if dll_src.exists() {
        fs::copy(&dll_src, &dll_dst).expect("Failed to copy Everything64.dll to output");
    }
}
