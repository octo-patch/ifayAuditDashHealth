use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../build/Release");
    println!("cargo:rerun-if-changed=../build/Release/ifay_ffi.dll");
    println!("cargo:rerun-if-changed=../build/ifay_ffi.dll");
    println!("cargo:rustc-link-lib=ifay_ffi");
    println!("cargo:rustc-link-search=native=../build/Release");
    println!("cargo:rustc-link-search=native=../build");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let dll_source_dir = manifest_dir.join("../build/Release");
    if !dll_source_dir.exists() {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap_or_default());
    let profile_dir = out_dir
        .ancestors()
        .nth(3)
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("target/debug"));

    let targets = [profile_dir.clone(), profile_dir.join("deps")];

    let dll_names: Vec<String> = match fs::read_dir(&dll_source_dir) {
        Ok(entries) => entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let is_dll = path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("dll"))
                    .unwrap_or(false);
                if !is_dll {
                    return None;
                }
                path.file_name()
                    .and_then(|name| name.to_str())
                    .map(|name| name.to_string())
            })
            .collect(),
        Err(_) => Vec::new(),
    };

    if dll_names.is_empty() {
        return;
    }

    for target_dir in targets {
        if fs::create_dir_all(&target_dir).is_ok() {
            for dll_name in &dll_names {
                let _ = fs::copy(dll_source_dir.join(dll_name), target_dir.join(dll_name));
            }
        }
    }
}
