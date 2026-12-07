// The browser's loading screen with SOLIDCRAFT_LOADER=ascii (xtask/src/web_brand.rs puts it in
// place of loading-logo.svg): a shaded ASCII cube turning over a progress bar. There is no load
// event to follow, so progress is simulated; it jumps to 100 % ("Ready") when the app marks the
// loading screen done, and the loop stops once the app removes it.
(() => {
  const STAGES = [
    "Initializing geometry kernel",
    "Loading constraint solver",
    "Parsing assembly tree",
    "Tessellating B-rep surfaces",
    "Building BVH",
    "Compiling viewport shaders",
    "Ready",
  ];
  const SHADES = ".,-~:;=!*#"; // face shading, darkest to brightest
  const EDGE = "@";
  const SPINNER = "|/-\\";
  const BAR_CELLS = 32;
  const COLS = 60, ROWS = 24;
  // [normal, tangentU, tangentV] for each cube face
  const FACES = [
    [[0, 0, 1], [1, 0, 0], [0, 1, 0]],
    [[0, 0, -1], [1, 0, 0], [0, 1, 0]],
    [[1, 0, 0], [0, 0, 1], [0, 1, 0]],
    [[-1, 0, 0], [0, 0, 1], [0, 1, 0]],
    [[0, 1, 0], [1, 0, 0], [0, 0, 1]],
    [[0, -1, 0], [1, 0, 0], [0, 0, 1]],
  ];

  function renderCube(A, B, W, H) {
    const buf = new Array(W * H).fill(" ");
    const zbuf = new Float32Array(W * H);
    const cA = Math.cos(A), sA = Math.sin(A), cB = Math.cos(B), sB = Math.sin(B);
    const K2 = 5; // camera distance
    const K1 = H * 0.75; // projection scale
    const step = 0.045;
    const rot = (x, y, z) => {
      const y1 = y * cA - z * sA;
      const z1 = y * sA + z * cA;
      return [x * cB + z1 * sB, y1, -x * sB + z1 * cB];
    };
    for (const [n, t, s] of FACES) {
      const [, ny, nz] = rot(n[0], n[1], n[2]);
      if (nz > 0) continue; // back-face cull
      const lum = (ny - nz) * 0.7071; // light from above and toward the viewer
      const shade = SHADES[Math.max(0, Math.min(SHADES.length - 1, Math.floor(lum * SHADES.length)))];
      for (let u = -1; u <= 1.0001; u += step) {
        for (let v = -1; v <= 1.0001; v += step) {
          const [x, y, z] = rot(n[0] + u * t[0] + v * s[0], n[1] + u * t[1] + v * s[1], n[2] + u * t[2] + v * s[2]);
          const ooz = 1 / (z + K2);
          const xp = Math.floor(W / 2 + K1 * 2 * ooz * x); // x2 for the characters' aspect ratio
          const yp = Math.floor(H / 2 - K1 * ooz * y);
          if (xp < 0 || xp >= W || yp < 0 || yp >= H) continue;
          const i = yp * W + xp;
          if (ooz > zbuf[i]) {
            zbuf[i] = ooz;
            buf[i] = Math.abs(u) > 0.96 || Math.abs(v) > 0.96 ? EDGE : shade;
          }
        }
      }
    }
    let out = "";
    for (let r = 0; r < H; r++) out += buf.slice(r * W, r * W + W).join("") + "\n";
    return out;
  }

  function statusBlock(p, tick, W) {
    const pct = Math.max(0, Math.min(100, p));
    const idx = pct >= 100 ? STAGES.length - 1 : Math.min(STAGES.length - 2, Math.floor((pct / 100) * (STAGES.length - 1)));
    const spin = pct >= 100 ? "+" : SPINNER[tick % SPINNER.length];
    const filled = Math.round((pct / 100) * BAR_CELLS);
    const bar = `[${"█".repeat(filled)}${"░".repeat(BAR_CELLS - filled)}] ${String(Math.floor(pct)).padStart(3)}%`;
    const label = `${spin} ${STAGES[idx]}${pct >= 100 ? "" : "...".slice(0, (tick >> 2) % 4)}`;
    const pad = (s) => " ".repeat(Math.max(0, Math.floor((W - s.length) / 2))) + s;
    return `\n${pad(label.padEnd(36))}\n${pad(bar)}`;
  }

  const wrap = document.getElementById("solidcraft_loading");
  const pre = document.getElementById("solidcraft_ascii");
  if (!wrap || !pre) return;
  wrap.setAttribute("role", "progressbar");
  wrap.setAttribute("aria-valuemin", "0");
  wrap.setAttribute("aria-valuemax", "100");
  Object.assign(pre.style, {
    margin: "0",
    fontFamily: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
    fontSize: "12px",
    lineHeight: "1.05",
    whiteSpace: "pre",
    userSelect: "none",
  });

  const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  let last = 0, tick = 0, A = 0.6, B = 0.8, sim = 0;
  const frame = (t) => {
    if (!wrap.isConnected) return; // the app removed the loading screen
    requestAnimationFrame(frame);
    if (t - last < 33) return; // ~30 fps
    last = t;
    tick++;
    if (!reduce) { A += 0.04; B += 0.025; }
    sim = wrap.classList.contains("done") ? 100 : Math.min(99, sim + (100 - sim) * 0.006 + 0.08);
    pre.textContent = renderCube(A, B, COLS, ROWS) + statusBlock(sim, tick, COLS);
    wrap.setAttribute("aria-valuenow", String(Math.floor(sim)));
  };
  requestAnimationFrame(frame);
})();
