# Browser command API

After the browser app starts, `window.solidcraft` controls the design open in that tab.
Calls use the same command ids, parameters, control handlers and undo history as the desktop
control channel. No separate engine or server is started.

| Call | Result |
|---|---|
| `solidcraft.request(method, params?)` | Any [control method](control-protocol.md), such as `ui.inspect`, `document.inspect` or `engine.batch` |
| `solidcraft.execute(command, params?)` | Run an engine command without opening its interactive dialog |
| `solidcraft.commands()` | Discover commands, their parameters and current enablement |
| `solidcraft.inspect(params?)` | Inspect the active document, optionally with `{measure: true}` |
| `solidcraft.buttons()` | The mouse buttons the app holds now, as a pointer event's `buttons` bitmask (1 primary, 2 secondary, 4 middle); returns at once, not a promise |
| `solidcraft.onTimeline(listener)` | Calls `listener` with each change to the feature timeline; returns a function that stops listening, not a promise |
| `solidcraft.onCommand(listener)` | Calls `listener` with every action: each command, drag, tool opened or closed, and view gesture; returns a function that stops listening, not a promise |

Every call but `buttons()`, `onTimeline()` and `onCommand()` returns a promise. It resolves to the control reply's `result`, or rejects with an
`Error`. Omitted or `null` parameters become `{}`. Parameters must be JSON serializable and
at most 16 MiB of JSON. At most 256 requests may be pending; excess requests reject without
running. Requests run on the UI thread between frames. A hidden or suspended tab can delay
completion; keep it active while driving the app. A reload ends the session and its pending work.

In the browser's developer console, on an empty design:

```js
await solidcraft.commands();
await solidcraft.request("ui.home", {open: false});
await solidcraft.execute("solid.box", {
  length: 30, width: 20, height: 10, body_name: "Browser API box"
});
await solidcraft.inspect({measure: true});
await solidcraft.execute("edit.undo");
await solidcraft.execute("edit.redo");
await solidcraft.request("ui.inspect");
```

## Timeline changes

`onTimeline` reports what changed in the feature tree after each frame that changed the document:

```js
const stop = solidcraft.onTimeline(e => console.log(e));
// {seq: 3, document_id: "…", cause: "edit", changes: [
//   {op: "added", id: 7, type: "Extrude", name: "Extrude 2", index: 3}
// ], features: 4}
stop();
```

`cause` is `edit`, `undo`, `redo` or `replaced` (another document opened or loaded). Each change's
`op` is `added`, `removed`, `edited` (its parameters changed), `renamed` (with `from`), `moved`,
`suppressed` or `unsuppressed`; `index` is its place in the timeline. Removals come first, then
the timeline in order. A document change that leaves every feature as it was sends nothing,
except `replaced`, which is always sent. Listening costs nothing until a listener is added.

## Every action

`onCommand` reports what the person did, whether or not it changed the design:

```js
const stop = solidcraft.onCommand(e => console.log(e));
// {seq: 1, kind: "tool_opened", command: "solid.extrude"}
// {seq: 2, kind: "command", command: "solid.extrude", ok: true, params: {distance: "10 mm", …}}
// {seq: 3, kind: "tool_closed", command: "solid.extrude", applied: true}
// {seq: 4, kind: "view"}
// {seq: 5, kind: "command", command: "solid.fillet", ok: false, error: "…"}
// {seq: 6, kind: "tab", tab: "SURFACE"}
// {seq: 7, kind: "hover", command: "surface.patch"}
// {seq: 8, kind: "input", command: "surface.patch", params: [{command: "surface.patch", params: {…}}]}
stop();
```

`kind` is one of:

- `command`: a command ran, from the toolbar, a menu, a shortcut or this API. It has `ok`, `error` when it
  failed, and `params` as a problem report keeps them: the home folder written `~`, only the file's
  name for commands that name files, and `params_omitted` past 32 KB of JSON.
- `drag`: a drag of a part, a joint or a handle began. It is reported once, however many frames it runs.
- `tool_opened` and `tool_closed`: a command dialog, a sketch tool or Change Parameters opened or closed.
  `applied` says whether a command ran while it was open; `false` means it was cancelled.
- `view`: the view began to turn, zoom or pan. It is reported once for each gesture, and not for a view
  command's own animation.
- `tab`: the ribbon tab changed (`tab` is its name).
- `hover`: the pointer rested on a toolbar button for 0.7 s (its tooltip's delay); once per rest.
- `input`: values typed or picked in an open command dialog, once the person pauses for 0.8 s and
  before the dialog closes. `params` is what OK would run then: each command with its parameters.

Reading the page's own state (`document.revision`, `document.export`, `document.inspect`) is not an
action and isn't reported. Listening costs nothing until a listener is added.

An agent with JavaScript evaluation access to this tab can make the same calls. The API does
not register WebMCP tools or expose a network listener. Scripts executing in the page can use
the API with the page's browser permissions. File paths refer to the browser's virtual file
system, not arbitrary files on the user's computer. Native-only operations remain subject to
the browser host's limitations; this API does not grant desktop filesystem or window access.

Call `file.save` and `file.save_as` with standalone `solidcraft.execute` requests. For a file in
browser storage or on the computer, the promise settles after the host finishes writing.
Explicit virtual paths such as `/upload/` stay in memory for the current page.

## A host page that keeps the designs

`?embed=editor` runs the app as an editing embed: the ribbon, browser, timeline and properties,
without the application bar or start page, and with nothing kept in the browser. A page that
frames it from the same origin reaches this API as `frame.contentWindow.solidcraft`, keeps the
designs itself and moves them with three [control methods](control-protocol.md):

```js
const app = frame.contentWindow.solidcraft;
const kept = await app.request("document.export"); // {document_id, name, revision, dirty, format: "json", text}
// ...the page stores kept.text, and says so:
await app.request("document.saved", {revision: kept.revision});
// ...and later puts it back, timeline and parameters as saved:
await app.request("document.import", {text: kept.text, name: "Bracket"});
```

The 16 MiB limit on parameters applies to `document.import`'s `text`. A design that links other
design files keeps those links as paths; the files themselves are not in `text`.

## Verify a browser build

Build the app with `trunk build` in `apps/solidcraft-web`, then run from the repository root:

```sh
cargo xtask web-api-test --site dist/web
```

The test starts a local server and headless Chrome, discovers commands, creates a box in the
live document, checks undo and redo, and verifies error handling and the pending-request limit.
It also checks that Ctrl+Tab and Ctrl+Shift+Tab are left to the browser, which switches tabs with them.
It checks that the app's mouse buttons follow the browser's after chords (two buttons held
at once), a drag let go outside the window, a release the page never heard of and the window losing focus,
and that the focus moving inside the page (to a text field's hidden input and back) lets go of none.
Last, in a tab of its own, it makes the drawing milestone's test plate and its drawing by commands
(`examples/acceptance/drawing_m2.json`) and exports the sheet as SVG and PNG. It then starts the app
again with the design put back (`document.export`, `document.import`): the drawing reads and exports the same.
Set `CHROME` to a Chrome or Chromium executable if it is not installed in a usual location.

For a short startup check, use `cargo xtask web-api-test --smoke --site dist/web`.
It starts a separate headless Chrome with a fresh profile and reports early JavaScript or wasm errors.
It creates a synthetic 30 × 20 × 10 mm box, saves it, opens the saved design and checks its
6000 mm³ volume. It then changes the camera three times and requires different frames through
`ui.screenshot`, whose request tokens identify frames painted after each camera command.
Each run uses a free local server port; it never controls an existing browser.
The smoke runs in the WebAssembly job in the merge queue, for a group that touches the web app or
what it builds from, and nightly; pull requests skip it so their CI stays fast. The full API and offline tests still run in Pages.
