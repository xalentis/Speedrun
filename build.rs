//! The ALSA backend links against `libasound.so`. Machines without the
//! development package only have `libasound.so.2`, so point the linker at a
//! symlink we create in OUT_DIR. Harmless when the dev package is installed.

use std::path::Path;

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let candidates = [
        "/lib/x86_64-linux-gnu/libasound.so.2",
        "/usr/lib/x86_64-linux-gnu/libasound.so.2",
        "/usr/lib64/libasound.so.2",
        "/usr/lib/libasound.so.2",
    ];
    if let Some(src) = candidates.iter().find(|p| Path::new(p).exists()) {
        let link = Path::new(&out).join("libasound.so");
        if !link.exists() {
            #[cfg(unix)]
            let _ = std::os::unix::fs::symlink(src, &link);
        }
        println!("cargo:rustc-link-search=native={}", out);
    }
    println!("cargo:rerun-if-changed=build.rs");
}
