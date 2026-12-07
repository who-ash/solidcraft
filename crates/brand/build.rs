//! Copies the PNG that `SOLIDCRAFT_BRAND_LOGO` names into `$OUT_DIR/logo.png`, or writes an empty
//! file when it is unset, so `lib.rs` can `include_bytes!` it either way.
#![allow(clippy::print_stderr)]

fn main() {
    println!("cargo:rerun-if-env-changed=SOLIDCRAFT_BRAND_LOGO");
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap_or_default()).join("logo.png");
    let bytes = match std::env::var("SOLIDCRAFT_BRAND_LOGO") {
        Ok(path) if !path.is_empty() => {
            println!("cargo:rerun-if-changed={path}");
            match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(e) => fail(&format!("SOLIDCRAFT_BRAND_LOGO={path}: {e}")),
            }
        }
        _ => Vec::new(),
    };
    if let Err(e) = std::fs::write(&out, bytes) {
        fail(&format!("{}: {e}", out.display()));
    }
}

/// A logo that was asked for but cannot be read stops the build, rather than shipping the default.
fn fail(message: &str) -> ! {
    eprintln!("solidcraft-brand: {message}");
    std::process::exit(1)
}
