# Custom branding

A build can show another product name, logo and loader. Everything is chosen **when the app is
built** (a desktop app opened from the Finder or Start menu sees no shell variables, and the
browser build has none). With none of these set, the build is SolidCraft exactly as before.

| Variable | Effect |
|---|---|
| `SOLIDCRAFT_BRAND_NAME` | The name in every interface message (all languages), the window title, the macOS menu and Quit item, crash/restart and start-up error messages, and in the browser build the page title, link previews, loading text and install manifest. |
| `SOLIDCRAFT_BRAND_LOGO` | Absolute path to a square PNG (512 px or more; `cargo xtask brand-logo logo.svg logo.png` makes one from an SVG). The window/taskbar icon, `solidcraft-cli icon`, and in the browser build the favicon and install icons. A path that can't be read stops the build. |
| `SOLIDCRAFT_LOADER=ascii` | Spinners everywhere in the app turn into ASCII `\| / - \` frames, and the browser's loading screen becomes a shaded ASCII cube turning over a progress bar with CAD load stages (`assets/styles/web/loading-ascii.js`) in place of the animated mark. |

```sh
export SOLIDCRAFT_BRAND_NAME="Acme CAD"
export SOLIDCRAFT_BRAND_LOGO="$PWD/acme-logo.png"
export SOLIDCRAFT_LOADER=ascii
cargo build -p solidcraft --release          # desktop
(cd apps/solidcraft-web && trunk build --release)   # browser
```

### Your own web instance (Docker)

`SOLIDCRAFT_BRAND_LOGO` is an `https://` URL (downloaded during the image build) or a path in the
repository such as `branding/logo.svg`, of a PNG or an SVG; an SVG is drawn 1024 px square.

Then on the server:

```sh
export SOLIDCRAFT_BRAND_NAME="Acme CAD" SOLIDCRAFT_BRAND_LOGO=branding/logo.png SOLIDCRAFT_LOADER=ascii
docker compose -f packaging/docker/compose.yaml build
docker compose -f packaging/docker/compose.yaml up -d      # http://<server>:8080
```

Set `image:` in `packaging/docker/compose.yaml` to your own name (it is SolidCraft's published
image, which `docker compose pull` would bring back). Put an HTTPS reverse proxy in front: saving
designs in the browser needs HTTPS or localhost.

### Built by GitHub Actions

`.github/workflows/brand-image.yml` builds the image on every push to `feature/custom-branding` and
pushes `ghcr.io/<owner>/solidcraft:latest`. Set the brand once as repository variables (Settings ›
Secrets and variables › Actions › Variables): `SOLIDCRAFT_BRAND_NAME`, `SOLIDCRAFT_BRAND_LOGO`,
`SOLIDCRAFT_LOADER`. Actions › Brand image › Run workflow builds with other values for one run.

Cargo rebuilds what depends on these when they change. Unset them (or `cargo clean -p solidcraft-brand`)
to go back.

## Where it lives
- `crates/brand`: `NAME`, `LOGO_PNG`, `ASCII_LOADER`, the constants the Rust code reads.
- `crates/ui-egui/build.rs`: puts the name into the message catalogs as they are built.
- `crates/viewport/src/app_icon.rs`: draws the logo instead of the mark.
- `vendor/egui/crates/egui/src/widgets/spinner.rs`: the ASCII spinner (marked `SolidCraft:`).
- `xtask/src/web_brand.rs`: the browser build's page, manifest, icons and loader (Trunk's post_build hook).

## Deliberately unchanged
Renaming these would break existing users' files and settings, or other tools that look for them:
the settings folder and keychain entries, the app id and bundle id (`io.tangencylabs.solidcraft`),
the `app: "SolidCraft"` tag in design files and the "not a SolidCraft design" checks, the STEP
export header, HTTP user agents, log lines, the AI assistant/MCP texts, crate, binary and command
names (`solidcraft-cli`), file extensions, and the browser page's canonical/og URLs.

Not covered yet: installer icons (`.icns`, `.ico`, Linux hicolor PNGs under `assets/icons/app`)
and the SpaceMouse panel's app name and icon.

## Licence
`LICENSE-BRAND` §3c: a fork or modified build given to others may not use the SolidCraft name,
logo or app icon without the maintainers' written permission. Building with your own name and logo
is how to stay within it.
