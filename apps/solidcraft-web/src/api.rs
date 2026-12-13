//! Promise-based access to the running app's existing control channel.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::Duration;

use serde_json::{Value, json};
use solidcraft_control::ControlRequest;
use solidcraft_engine::Session;
use solidcraft_engine::doc::{Document, Feature};
use std::sync::Arc;
use wasm_bindgen::{JsValue, closure::Closure};

const MAX_PENDING: usize = 256;
const MAX_JSON_BYTES: usize = 16 * 1024 * 1024;

struct Pending {
    reply: Receiver<Value>,
    resolve: js_sys::Function,
    reject: js_sys::Function,
}

#[derive(Clone)]
pub struct Api {
    sender: Sender<ControlRequest>,
    pending: Rc<RefCell<Vec<Pending>>>,
    ctx: egui::Context,
    timeline: Rc<RefCell<Timeline>>,
    actions: Rc<RefCell<Actions>>,
}

/// `solidcraft.onCommand` (docs/browser-api.md): the listeners and what they have been told.
#[derive(Default)]
struct Actions {
    listeners: Vec<js_sys::Function>,
    seen: Option<ActionsSeen>,
    seq: u64,
}

struct ActionsSeen {
    /// The action feed's sequence number already reported.
    feed: u64,
    /// The tool open, and whether a command ran while it was (its OK or Apply).
    tool: Option<&'static str>,
    tool_applied: bool,
    view: [f64; 8],
    /// When the view last moved (ms), and until when a view command's own animation is quiet.
    view_moved_at: f64,
    view_quiet_until: f64,
    /// The ribbon tab shown.
    tab: String,
    /// The toolbar button under the pointer, since when, and whether it was told.
    hover: Option<String>,
    hover_since: f64,
    hover_told: bool,
    /// The open dialog's values (what OK would run), when they last changed, when they were
    /// last read, and the values last told (or found when the tool opened).
    values: Option<Value>,
    values_changed_at: f64,
    values_read_at: f64,
    values_told: Option<Value>,
}

/// A view still this long before it moves again starts a new gesture (ms).
const VIEW_GESTURE_GAP_MS: f64 = 400.0;
/// How long a view command's camera animation is its own, not a gesture (ms).
const VIEW_COMMAND_ANIMATION_MS: f64 = 1500.0;
/// A pointer resting this long on a toolbar button is a hover (its tooltip's delay, ms).
const HOVER_MS: f64 = 700.0;
/// Typed values still this long are told (ms); reading them runs at most this often.
const VALUES_QUIET_MS: f64 = 800.0;
const VALUES_READ_MS: f64 = 250.0;

/// `solidcraft.onTimeline` (docs/browser-api.md): the listeners and the design they saw last.
/// Holding the last document keeps its `Arc` shared, so any edit makes a new one and a frame
/// with no change costs one pointer comparison.
#[derive(Default)]
struct Timeline {
    listeners: Vec<js_sys::Function>,
    seen: Option<Seen>,
    seq: u64,
}

struct Seen {
    doc: Arc<Document>,
    document_id: String,
    undo: usize,
    redo: usize,
}

/// Everything but the name and suppression, which have entries of their own.
fn same(a: &Feature, b: &Feature) -> bool {
    let mut b = b.clone();
    b.name.clone_from(&a.name);
    b.suppressed = a.suppressed;
    *a == b
}

fn params(value: &JsValue) -> Result<Value, String> {
    if value.is_undefined() || value.is_null() {
        return Ok(json!({}));
    }
    let text = js_sys::JSON::stringify(value).ok().and_then(|v| v.as_string()).ok_or("params must be JSON serializable")?;
    if text.len() > MAX_JSON_BYTES {
        return Err("params exceed 16 MiB".into());
    }
    serde_json::from_str(&text).map_err(|e| format!("invalid params: {e}"))
}

fn error(message: &str) -> JsValue {
    js_sys::Error::new(message).into()
}

impl Api {
    pub fn install(sender: Sender<ControlRequest>, ctx: egui::Context) -> Result<Self, JsValue> {
        let api = Self { sender, pending: Rc::default(), ctx, timeline: Rc::default(), actions: Rc::default() };
        let object = js_sys::Object::new();
        let request = api.clone();
        let execute = api.clone();
        let commands = api.clone();
        let inspect = api.clone();
        let buttons = api.ctx.clone();
        let on_timeline = api.timeline.clone();
        let on_command = api.actions.clone();
        for (name, function) in [
            (
                "request",
                Closure::<dyn Fn(String, JsValue) -> js_sys::Promise>::new(move |method: String, value: JsValue| {
                    request.request(&method, params(&value))
                })
                .into_js_value(),
            ),
            (
                "execute",
                Closure::<dyn Fn(String, JsValue) -> js_sys::Promise>::new(move |command: String, value: JsValue| {
                    execute.request("engine.execute", params(&value).map(|p| json!({"command": command, "params": p})))
                })
                .into_js_value(),
            ),
            ("commands", Closure::<dyn Fn() -> js_sys::Promise>::new(move || commands.request("engine.commands", Ok(json!({})))).into_js_value()),
            (
                "inspect",
                Closure::<dyn Fn(JsValue) -> js_sys::Promise>::new(move |value: JsValue| inspect.request("document.inspect", params(&value)))
                    .into_js_value(),
            ),
            // The mouse buttons egui holds now, by bit as in a pointer event's `buttons`
            // (1 primary, 2 secondary, 4 middle, 8 back, 16 forward): for checking that they
            // follow the browser's (`mouse_buttons`).
            (
                "buttons",
                Closure::<dyn Fn() -> u32>::new(move || {
                    crate::mouse_buttons::egui_down(&buttons).iter().enumerate().filter(|(_, down)| **down).map(|(bit, _)| 1 << bit).sum()
                })
                .into_js_value(),
            ),
            // Calls `listener` once for every change to the design's timeline, with
            // `{seq, document_id, cause, changes, features}`; returns a function that stops it.
            (
                "onTimeline",
                Closure::<dyn Fn(js_sys::Function) -> JsValue>::new(move |listener: js_sys::Function| {
                    on_timeline.borrow_mut().listeners.push(listener.clone());
                    let timeline = on_timeline.clone();
                    Closure::<dyn Fn()>::new(move || {
                        let mut t = timeline.borrow_mut();
                        t.listeners.retain(|l| l != &listener);
                        if t.listeners.is_empty() {
                            t.seen = None;
                        }
                    })
                    .into_js_value()
                })
                .into_js_value(),
            ),
            // Calls `listener` once for every action: each command (toolbar, menu, shortcut or
            // this API) with its parameters and result, each drag, each tool opened and closed,
            // and each turn, zoom or pan of the view; returns a function that stops it.
            (
                "onCommand",
                Closure::<dyn Fn(js_sys::Function) -> JsValue>::new(move |listener: js_sys::Function| {
                    on_command.borrow_mut().listeners.push(listener.clone());
                    let actions = on_command.clone();
                    Closure::<dyn Fn()>::new(move || {
                        let mut a = actions.borrow_mut();
                        a.listeners.retain(|l| l != &listener);
                        if a.listeners.is_empty() {
                            a.seen = None;
                        }
                    })
                    .into_js_value()
                })
                .into_js_value(),
            ),
        ] {
            js_sys::Reflect::set(&object, &name.into(), &function)?;
        }
        let window = web_sys::window().ok_or_else(|| error("no window"))?;
        js_sys::Reflect::set(&window, &"solidcraft".into(), &object)?;
        Ok(api)
    }

    fn request(&self, method: &str, params: Result<Value, String>) -> js_sys::Promise {
        let params = match params {
            Ok(params) => params,
            Err(message) => return js_sys::Promise::reject(&error(&message)),
        };
        if self.pending.borrow().len() >= MAX_PENDING {
            return js_sys::Promise::reject(&error(solidcraft_brand::text("too many pending SolidCraft requests (maximum 256)")));
        }
        js_sys::Promise::new(&mut |resolve, reject| {
            let (request, reply) = ControlRequest::new(method, params.clone());
            if self.sender.send(request).is_err() {
                let _ = reject.call1(&JsValue::UNDEFINED, &error(solidcraft_brand::text("SolidCraft is not running")));
                return;
            }
            self.pending.borrow_mut().push(Pending { reply, resolve, reject });
            self.ctx.request_repaint();
        })
    }

    /// Tells `onTimeline`'s listeners what changed since the design they saw last: each feature
    /// added, removed, edited, renamed, moved or (un)suppressed, and why (`edit`, `undo`, `redo`,
    /// or `replaced` for another design opened in its place).
    pub fn watch(&self, session: &Session) {
        let mut t = self.timeline.borrow_mut();
        if t.listeners.is_empty() {
            return;
        }
        let now = Seen { doc: session.doc.clone(), document_id: session.document_id.clone(), undo: session.undo.len(), redo: session.redo.len() };
        let Some(seen) = t.seen.take() else {
            t.seen = Some(now);
            return;
        };
        if Arc::ptr_eq(&seen.doc, &now.doc) && seen.document_id == now.document_id {
            t.seen = Some(seen);
            return;
        }
        let replaced = seen.document_id != now.document_id;
        let cause = if replaced {
            "replaced"
        } else if now.redo > seen.redo && now.undo < seen.undo {
            "undo"
        } else if now.redo < seen.redo && now.undo > seen.undo {
            "redo"
        } else {
            "edit"
        };
        let changes = crate::timeline_events::diff(
            &seen.doc.features,
            &now.doc.features,
            |f| crate::timeline_events::Key { id: f.id, name: &f.name, kind: f.kind.type_name(), suppressed: f.suppressed },
            same,
        );
        let features = now.doc.features.len();
        let document_id = now.document_id.clone();
        t.seen = Some(now);
        if changes.is_empty() && !replaced {
            return;
        }
        t.seq += 1;
        let event = json!({"seq": t.seq, "document_id": document_id, "cause": cause, "changes": changes, "features": features});
        let listeners = t.listeners.clone();
        // Release the state before calling JavaScript, which can subscribe or stop.
        drop(t);
        let Ok(value) = js_sys::JSON::parse(&event.to_string()) else { return };
        for listener in listeners {
            let _ = listener.call1(&JsValue::UNDEFINED, &value);
        }
    }

    /// Tells `onCommand`'s listeners every action since the last frame: commands and drags from
    /// the app's action feed, a tool opened or closed (with whether it applied), and the start of
    /// each turn, zoom or pan of the view.
    pub fn watch_actions(&self, app: &solidcraft_ui_egui::SolveApp, pointer: Option<egui::Pos2>) {
        let mut a = self.actions.borrow_mut();
        if a.listeners.is_empty() {
            return;
        }
        let now = js_sys::Date::now();
        let tool = app.open_tool();
        let view = app.view_key();
        let tab = app.ribbon_tab().to_string();
        let hover = pointer.and_then(solidcraft_ui_egui::SolveApp::button_at);
        let Some(mut seen) = a.seen.take() else {
            let feed = app.actions_after(u64::MAX).0;
            let values = app.tool_values();
            a.seen = Some(ActionsSeen {
                feed,
                tool,
                tool_applied: false,
                view,
                view_moved_at: now,
                view_quiet_until: 0.0,
                tab,
                hover: None,
                hover_since: now,
                hover_told: false,
                values_told: values.clone(),
                values,
                values_changed_at: now,
                values_read_at: now,
            });
            return;
        };
        let mut events = Vec::new();
        // Values typed or picked in the open dialog, once the person pauses (and before the
        // dialog closes, so values typed and then cancelled are kept too).
        if tool == seen.tool && now - seen.values_read_at >= VALUES_READ_MS {
            seen.values_read_at = now;
            let values = app.tool_values();
            if values != seen.values {
                seen.values = values;
                seen.values_changed_at = now;
            }
        }
        if let Some(command) = seen.tool
            && seen.values.is_some()
            && seen.values != seen.values_told
            && (tool != seen.tool || now - seen.values_changed_at >= VALUES_QUIET_MS)
        {
            events.push(json!({"kind": "input", "command": command, "params": seen.values}));
            seen.values_told = seen.values.clone();
        }
        let (feed, items) = app.actions_after(seen.feed);
        seen.feed = feed;
        for mut item in items {
            let drag = item.get("drag").is_some();
            let command = item.get("command").and_then(Value::as_str).unwrap_or_default();
            if command.starts_with("view.") {
                seen.view_quiet_until = now + VIEW_COMMAND_ANIMATION_MS;
            }
            if seen.tool.is_some() && !drag && item.get("ok").and_then(Value::as_bool) == Some(true) {
                seen.tool_applied = true;
            }
            if let Some(o) = item.as_object_mut() {
                o.remove("drag");
                o.insert("kind".into(), json!(if drag { "drag" } else { "command" }));
            }
            events.push(item);
        }
        if tool != seen.tool {
            if let Some(old) = seen.tool {
                events.push(json!({"kind": "tool_closed", "command": old, "applied": seen.tool_applied}));
            }
            if let Some(new) = tool {
                events.push(json!({"kind": "tool_opened", "command": new}));
            }
            seen.tool = tool;
            seen.tool_applied = false;
            // The new tool's starting values are its defaults, not typed.
            seen.values = app.tool_values();
            seen.values_told = seen.values.clone();
            seen.values_changed_at = now;
        }
        if tab != seen.tab {
            events.push(json!({"kind": "tab", "tab": tab}));
            seen.tab = tab;
        }
        if hover != seen.hover {
            seen.hover = hover;
            seen.hover_since = now;
            seen.hover_told = false;
        } else if let Some(command) = &seen.hover
            && !seen.hover_told
            && now - seen.hover_since >= HOVER_MS
        {
            events.push(json!({"kind": "hover", "command": command}));
            seen.hover_told = true;
        }
        if view != seen.view {
            if now - seen.view_moved_at > VIEW_GESTURE_GAP_MS && now > seen.view_quiet_until {
                events.push(json!({"kind": "view"}));
            }
            seen.view = view;
            seen.view_moved_at = now;
        }
        a.seen = Some(seen);
        if events.is_empty() {
            return;
        }
        let first = a.seq;
        a.seq += events.len() as u64;
        let listeners = a.listeners.clone();
        // Release the state before calling JavaScript, which can subscribe or stop.
        drop(a);
        for (i, mut event) in events.into_iter().enumerate() {
            event["seq"] = json!(first + i as u64 + 1);
            let Ok(value) = js_sys::JSON::parse(&event.to_string()) else { continue };
            for listener in &listeners {
                let _ = listener.call1(&JsValue::UNDEFINED, &value);
            }
        }
    }

    pub fn poll(&self) {
        let mut completed = Vec::new();
        self.pending.borrow_mut().retain_mut(|pending| {
            let result = match pending.reply.try_recv() {
                Ok(reply) => {
                    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
                        js_sys::JSON::parse(&reply.get("result").unwrap_or(&Value::Null).to_string())
                    } else {
                        Err(error(reply.get("error").and_then(Value::as_str).unwrap_or(solidcraft_brand::text("SolidCraft request failed"))))
                    }
                }
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => Err(error(solidcraft_brand::text("SolidCraft request dropped"))),
            };
            completed.push((pending.resolve.clone(), pending.reject.clone(), result));
            false
        });
        // Release the queue before calling JavaScript, which can submit another request.
        for (resolve, reject, result) in completed {
            match result {
                Ok(value) => {
                    let _ = resolve.call1(&JsValue::UNDEFINED, &value);
                }
                Err(error) => {
                    let _ = reject.call1(&JsValue::UNDEFINED, &error);
                }
            }
        }
        if !self.pending.borrow().is_empty() {
            self.ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}
