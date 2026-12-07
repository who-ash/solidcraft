//! The browser build's brand, applied by `cargo xtask web-offline` (Trunk's post_build hook) to
//! the staging directory before its files are hashed. The same build-time variables as the app
//! (crates/brand); unset, the site is SolidCraft's as Trunk wrote it.
//! - `SOLIDCRAFT_BRAND_NAME`: the name in the page title, link previews, loading text and manifest.
//! - `SOLIDCRAFT_BRAND_LOGO`: a PNG copied over the favicon and install icons (browsers scale it).
//! - `SOLIDCRAFT_LOADER=ascii`: assets/styles/web/loading-ascii.js (a turning ASCII cube over a
//!   progress bar) in place of the animated mark.

use std::path::Path;

use image::ImageEncoder as _;

const DEFAULT_NAME: &str = "SolidCraft";
const ICONS: [&str; 3] = ["32x32", "256x256", "512x512"];
/// The animated mark in index.html's loading screen, which the ASCII loader replaces.
const LOGO_IMG: &str = r#"<img src="loading-logo.svg" alt="">"#;
const LOADER_JS: &str = "loading-ascii.js";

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
        let from = root.join("assets/styles/web/loading-ascii.js");
        std::fs::copy(&from, dir.join(LOADER_JS)).map_err(|e| format!("web-brand: {}: {e}", from.display()))?;
        let index = dir.join("index.html");
        let html = std::fs::read_to_string(&index).map_err(|e| format!("web-brand: {}: {e}", index.display()))?;
        if !html.contains(LOGO_IMG) {
            return Err(format!("web-brand: {} has no `{LOGO_IMG}` to put the ASCII loader in place of", index.display()));
        }
        let ascii = format!("<pre id=\"solidcraft_ascii\" aria-hidden=\"true\"></pre><script src=\"{LOADER_JS}\"></script>");
        std::fs::write(&index, html.replace(LOGO_IMG, &ascii)).map_err(|e| format!("web-brand: {}: {e}", index.display()))?;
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

/// `cargo xtask brand-logo IN OUT`: the logo IN (a PNG, or an SVG drawn 1024 px square, centred)
/// as the PNG OUT that `SOLIDCRAFT_BRAND_LOGO` takes.
pub fn logo_png(input: Option<&str>, output: Option<&str>) -> Result<(), String> {
    let (Some(input), Some(output)) = (input, output) else {
        return Err("usage: cargo xtask brand-logo <logo.svg|logo.png> <out.png>".into());
    };
    let bytes = std::fs::read(input).map_err(|e| format!("brand-logo: {input}: {e}"))?;
    let png = if bytes.starts_with(b"\x89PNG") {
        bytes
    } else {
        let tree = resvg::usvg::Tree::from_data(&bytes, &resvg::usvg::Options::default())
            .map_err(|e| format!("brand-logo: {input} is neither a PNG nor an SVG: {e}"))?;
        const SIZE: u32 = 1024;
        let mut pixmap = resvg::tiny_skia::Pixmap::new(SIZE, SIZE).ok_or("brand-logo: empty canvas")?;
        let view = tree.size();
        let scale = SIZE as f32 / view.width().max(view.height());
        let (dx, dy) = ((SIZE as f32 - view.width() * scale) / 2.0, (SIZE as f32 - view.height() * scale) / 2.0);
        resvg::render(&tree, resvg::tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, dx, dy), &mut pixmap.as_mut());
        let rgba: Vec<u8> = pixmap
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect();
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(&rgba, SIZE, SIZE, image::ExtendedColorType::Rgba8)
            .map_err(|e| format!("brand-logo: {e}"))?;
        out
    };
    std::fs::write(output, png).map_err(|e| format!("brand-logo: {output}: {e}"))?;
    println!("brand-logo: {output}");
    Ok(())
}
