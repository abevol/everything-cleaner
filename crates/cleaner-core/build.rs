use std::{env, path::PathBuf, fs};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let lib_dir = manifest_dir.join("lib");

    println!("cargo:rustc-link-search={}", lib_dir.display());
    println!("cargo:rustc-link-lib=Everything64");

    // Copy Everything64.dll next to the final binary
    // OUT_DIR = {target}/{profile}/build/{crate}/{hash}/out
    // We want {target}/{profile}/Everything64.dll
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let profile_dir = out_dir.parent().unwrap()
        .parent().unwrap()
        .parent().unwrap();
    let dll_src = manifest_dir.join("../../assets/Everything64.dll");
    let dll_dst = profile_dir.join("Everything64.dll");
    if dll_src.exists() {
        fs::copy(&dll_src, &dll_dst).expect("Failed to copy Everything64.dll to output");
    }
}
