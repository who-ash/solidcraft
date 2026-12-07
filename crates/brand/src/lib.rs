//! The product name, logo and loader a build shows. Chosen when the app is built, not when it
//! runs: a desktop app opened from the Finder or Start menu sees no shell variables, and the
//! browser build has none. Unset, every one is SolidCraft's own.
//!
//! ```sh
//! SOLIDCRAFT_BRAND_NAME="Acme CAD" SOLIDCRAFT_BRAND_LOGO=/abs/logo.png SOLIDCRAFT_LOADER=ascii cargo build -p solidcraft
//! ```
//!
//! What stays "SolidCraft" whatever the brand (settings folder, app id, the design file format's
//! tag): see BRANDING.md at the repository root.

/// The product name the interface shows: `SOLIDCRAFT_BRAND_NAME`, or "SolidCraft".
pub const NAME: &str = match option_env!("SOLIDCRAFT_BRAND_NAME") {
    Some(name) if !name.is_empty() => name,
    _ => "SolidCraft",
};

/// The name every shipped text was written with; [`NAME`] replaces it.
pub const DEFAULT_NAME: &str = "SolidCraft";

const LOGO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/logo.png"));

/// The PNG `SOLIDCRAFT_BRAND_LOGO` named, or `None` for SolidCraft's own mark.
pub const LOGO_PNG: Option<&[u8]> = if LOGO.is_empty() { None } else { Some(LOGO) };

/// `SOLIDCRAFT_LOADER=ascii`: loading indicators are ASCII frames instead of the drawn arc and
/// the browser's animated mark.
pub const ASCII_LOADER: bool = match option_env!("SOLIDCRAFT_LOADER") {
    Some(loader) => loader.eq_ignore_ascii_case("ascii"),
    None => false,
};

/// `text` with "SolidCraft" replaced by [`NAME`], for a fixed message a function hands out as
/// `&'static str`. Unbranded, `text` itself; branded, each text is made once and kept for the run.
pub fn text(text: &'static str) -> &'static str {
    if NAME == DEFAULT_NAME || !text.contains(DEFAULT_NAME) {
        return text;
    }
    static MADE: std::sync::Mutex<Vec<(&'static str, &'static str)>> = std::sync::Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, branded)) = made.iter().find(|(from, _)| *from == text) {
        return branded;
    }
    // ponytail: leaks one copy per distinct literal (a few dozen at most), never per call.
    let branded: &'static str = Box::leak(text.replace(DEFAULT_NAME, NAME).into_boxed_str());
    made.push((text, branded));
    branded
}

#[cfg(test)]
mod tests {
    #[test]
    fn unset_is_solidcraft() {
        if option_env!("SOLIDCRAFT_BRAND_NAME").is_none() {
            assert_eq!(super::NAME, super::DEFAULT_NAME);
        }
        if option_env!("SOLIDCRAFT_BRAND_LOGO").is_none() {
            assert!(super::LOGO_PNG.is_none());
        }
        assert_eq!(super::text("About SolidCraft"), format!("About {}", super::NAME));
        assert_eq!(super::text("no name here"), "no name here");
    }
}
