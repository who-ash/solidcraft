//! The browser build's brand, applied by `cargo xtask web-offline` (Trunk's post_build hook) to
//! the staging directory before its files are hashed. The same build-time variables as the app
//! (crates/brand); unset, the site is SolidCraft's as Trunk wrote it.
//! - `SOLIDCRAFT_BRAND_NAME`: the name in the page title, link previews, loading text and manifest.
//! - `SOLIDCRAFT_BRAND_LOGO`: a PNG copied over the favicon and install icons (browsers scale it).
//! - `SOLIDCRAFT_LOADER=ascii`: assets/styles/web/loading-ascii.svg in place of the animated mark.

use std::path::Path;

const DEFAULT_NAME: &str = "SolidCraft";
const ICONS: [&str; 3] = ["32x32", "256x256", "512x512"];

pub fn apply(root: &Path, dir: &Path) -> Result<(), String> {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    if let Some(name) = var("SOLIDCRAFT_BRAND_NAME").filter(|n| n != DEFAULT_NAME) {
        let html = name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
        let json = serde_json::to_string(&name).map_err(|e| e.to_string())?;
        replace_in(&dir.join("index.html"), &html)?;
        replace_in(&dir.join("manifest.webmanifest"), json.trim_matches('"'))?;
        println!("web-brand: name {name}");
    }
    if let Some(logo) = var("SOLIDCRAFT_BRAND_LOGO") {
        for size in ICONS {
            let to = dir.join("icons").join(size).join("io.tangencylabs.solidcraft.png");
            std::fs::copy(&logo, &to).map_err(|e| format!("web-brand: {logo} -> {}: {e}", to.display()))?;
        }
        println!("web-brand: logo {logo}");
    }
    if std::env::var("SOLIDCRAFT_LOADER").is_ok_and(|l| l.eq_ignore_ascii_case("ascii")) {
        let from = root.join("assets/styles/web/loading-ascii.svg");
        std::fs::copy(&from, dir.join("loading-logo.svg")).map_err(|e| format!("web-brand: {}: {e}", from.display()))?;
        println!("web-brand: ASCII loader");
    }
    Ok(())
}

/// Every "SolidCraft" in the file becomes `name` (already escaped for the file). Lower-case
/// identifiers (`solidcraft_canvas`, cache names) are left alone.
fn replace_in(path: &Path, name: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("web-brand: {}: {e}", path.display()))?;
    std::fs::write(path, text.replace(DEFAULT_NAME, name)).map_err(|e| format!("web-brand: {}: {e}", path.display()))
}
