//! The MCP server of `emb-cli mcp` (P22 Milestone 9, ADR 0176).
//!
//! The AI agent of the user (an MCP client) starts `emb-cli mcp` and talks
//! to it on standard input and output: JSON-RPC 2.0, one message on each
//! line (the stdio transport of MCP). The program has no AI in it and no
//! network code (ADR 0109): the agent of the user uses the functions of the
//! program through the tools of this server. The assistant of P10 stays
//! benched.
//!
//! The server keeps one design (a [`Document`] with its undo history).
//! Each change is one `Document::edit`, so one undo step; a change that
//! the document refuses (out of the range of a project) gives its reason.
//! A tool refuses an argument that it does not take, and names the ones
//! that it takes; a tool that only reads says so (`readOnlyHint`).
//! Coordinates are mm from the middle of the hoop, x to the right and y
//! down; angles are degrees.
//!
//! The protocol: the handshake `initialize` of MCP 2025-11-25 (and of the
//! versions before it), `server/discover` of MCP 2026-07-28, `ping`,
//! `tools/list` and `tools/call`. Nothing but messages goes to standard
//! output.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use emb_geom::path::PathCmd;
use emb_geom::{BBox, Path as Outline, Point, Transform};
use emb_model::letter_colors::{FLOURISH_COLOR, MAX_FONT_COLOR, UNDERLINE_COLOR};
use emb_model::{Design, Document, HoopCatalog, HoopSelection, MachineCatalog, ObjectId, ObjectKind, Rgb, project};
use serde_json::{Map, Value, json};

use crate::{Input, plan, plan_options, read_input};

/// The versions of MCP with the handshake `initialize`, the newest first.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// The version of MCP with no handshake (`server/discover`).
const STATELESS: &str = "2026-07-28";

/// What the agent reads first.
const INSTRUCTIONS: &str = "ShokujoDX makes machine embroidery designs. This server keeps one \
design: start with new_design or open_design (set_design changes its machine, hoop and \
fabric), add objects with add_shape (SVG path text) and \
add_lettering, change them with set_settings, move_objects, scale_objects, rotate_objects and \
delete_objects, look at it with picture and check_design, and keep it with save_design or \
export. show opens it in the program. Each change is one undo step (undo, redo). Coordinates \
are mm from the middle of the hoop, x to the right and y down; angles are degrees.";

/// The most characters of the text of lettering that the tools take: a
/// text of 1 MB kept the server busy for more than 30 s (the audit of
/// 2026-11-26), and no hoop holds 2,000 letters.
const MAX_TEXT_CHARS: usize = 2_000;

/// Serves one agent: reads messages from `input` until it ends, and
/// writes the replies to `output`, one on each line. A line that is not
/// UTF-8 text gets an error, and the session goes on (its design is not
/// lost).
pub fn serve(mut input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    let mut server = Session::new();
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        if input.read_until(b'\n', &mut bytes)? == 0 {
            return Ok(());
        }
        let reply = match std::str::from_utf8(&bytes) {
            Err(_) => Some(error(Value::Null, -32700, "the line is not UTF-8 text")),
            Ok(line) => {
                // A byte order mark at the start of the stream is not JSON.
                let line = line.trim_start_matches('\u{feff}');
                if line.trim().is_empty() {
                    continue;
                }
                match serde_json::from_str::<Value>(line) {
                    Ok(Value::Array(_)) => Some(error(Value::Null, -32600, "a batch of messages is not taken")),
                    Ok(message @ Value::Object(_)) => server.handle(&message),
                    Ok(_) => Some(error(Value::Null, -32600, "a message must be a JSON object")),
                    Err(e) => Some(error(Value::Null, -32700, &format!("not JSON: {e}"))),
                }
            }
        };
        if let Some(r) = reply {
            serde_json::to_writer(&mut output, &r)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn reply(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn server_info() -> Value {
    json!({"name": "shokujodx", "title": "ShokujoDX", "version": env!("CARGO_PKG_VERSION")})
}

/// A number for the bytes of a file (`None`: it cannot be read).
fn hash_of_file(path: &Path) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    let bytes = std::fs::read(path).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    Some(h.finish())
}

/// One name for a file, with each way to write its path.
fn real_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The design of the agent, and its project file.
pub struct Session {
    doc: Document,
    path: Option<PathBuf>,
    /// The file in the temp folder that `show` writes for a design with no
    /// file (the design stays not saved).
    shown: Option<PathBuf>,
    /// The bytes of the file of the design after the last open or save of
    /// this session (their hash): the user can save it in the program.
    known: std::collections::BTreeMap<PathBuf, u64>,
    /// The stitches of the objects, for the next plans.
    cache: std::cell::RefCell<emb_stitch::StitchCache>,
    /// The last stitch plan and the state of the design that it is of.
    planned: std::cell::RefCell<Option<(u64, std::sync::Arc<emb_stitch::StitchPlan>)>>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Session {
        Session {
            doc: Document::new(Design::new("Design")),
            path: None,
            shown: None,
            known: Default::default(),
            cache: Default::default(),
            planned: Default::default(),
        }
    }

    /// The stitch plan of the design, made one time for each state of it.
    fn plan(&self) -> std::sync::Arc<emb_stitch::StitchPlan> {
        let state = self.doc.state_id();
        if let Some((s, p)) = &*self.planned.borrow()
            && *s == state
        {
            return p.clone();
        }
        let d = self.design();
        let opts = plan_options(d, None).unwrap_or_default().for_design(d);
        let p = std::sync::Arc::new(emb_stitch::build_plan(d, &opts, &mut self.cache.borrow_mut()));
        *self.planned.borrow_mut() = Some((state, p.clone()));
        p
    }

    /// The stitch numbers of the design.
    fn numbers(&self) -> Value {
        numbers_of(&self.plan())
    }

    /// Notes what is in the file of the design now.
    fn note_file(&mut self, path: &Path) {
        if let Some(h) = hash_of_file(path) {
            self.known.insert(real_path(path), h);
        }
    }

    /// An error if the file `path` can have work of the user: it is there,
    /// and it is not as this session read or wrote it (ADR 0176, ADR 0250).
    fn may_write(&self, path: &Path, overwrite: bool) -> Result<(), String> {
        if overwrite || !path.exists() {
            return Ok(());
        }
        match self.known.get(&real_path(path)) {
            Some(h) if hash_of_file(path) == Some(*h) => Ok(()),
            Some(_) => Err(format!(
                "{} changed since this session read or wrote it: the user saved it in another program. \
                 Use open_design with this file to get those changes (discard_changes: true), or \
                 save_design with this path and overwrite: true.",
                path.display()
            )),
            None => Err(format!(
                "{} is there already, and it is not a file of this session. Use another name or folder, \
                 or overwrite: true (ask the user first).",
                path.display()
            )),
        }
    }

    /// Writes the design in `path`, if [`Session::may_write`] permits it.
    fn save_to(&mut self, path: &Path, overwrite: bool) -> Result<(), String> {
        self.may_write(path, overwrite)?;
        project::save(self.design(), path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.note_file(path);
        Ok(())
    }

    /// The reply to one message (`None` for a notification or a reply of
    /// the client).
    pub fn handle(&mut self, m: &Value) -> Option<Value> {
        let Some(method) = m.get("method").and_then(Value::as_str) else {
            // A reply of the client (a result or an error) gets no reply; a
            // request with no method gets an error, so the client does not
            // wait for ever.
            return match m.get("id") {
                Some(id) if m.get("result").is_none() && m.get("error").is_none() => {
                    Some(error(id.clone(), -32600, "a request needs a method (text)"))
                }
                _ => None,
            };
        };
        // A message with no id is a notification: no reply.
        let id = m.get("id").cloned()?;
        let params = m.get("params").cloned().unwrap_or(json!({}));
        let result = match method {
            "initialize" => {
                let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
                let version = VERSIONS.iter().find(|v| **v == asked).copied().unwrap_or(VERSIONS[0]);
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": server_info(),
                    "instructions": INSTRUCTIONS,
                })
            }
            "server/discover" => {
                let mut supported = vec![STATELESS];
                supported.extend(VERSIONS);
                json!({
                    "resultType": "complete",
                    "supportedVersions": supported,
                    "capabilities": {"tools": {}},
                    "_meta": {"io.modelcontextprotocol/serverInfo": server_info()},
                    "instructions": INSTRUCTIONS,
                })
            }
            "ping" => json!({}),
            "tools/list" => json!({
                "resultType": "complete",
                "tools": TOOLS.iter().map(Tool::listing).collect::<Vec<_>>(),
            }),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let Some(tool) = TOOLS.iter().find(|t| t.name == name) else {
                    return Some(error(id, -32602, &format!("Unknown tool: {name}")));
                };
                let args = match params.get("arguments") {
                    None | Some(Value::Null) => Map::new(),
                    Some(Value::Object(a)) => a.clone(),
                    Some(_) => return Some(error(id, -32602, "the arguments must be an object")),
                };
                self.call(tool, &args)
            }
            _ => return Some(error(id, -32601, &format!("Method not found: {method}"))),
        };
        Some(reply(id, result))
    }

    /// Calls `tool` with `args`: the result of the tool, or its error as a
    /// result with `isError` (the agent can correct its call).
    fn call(&mut self, tool: &Tool, args: &Map<String, Value>) -> Value {
        // A fault (a panic) in a tool gives an error, and the session and
        // its design stay (the audit of 2026-11-26: a color with a letter
        // that is not ASCII stopped the server).
        // A change is made in the design in place, so the document of before
        // comes back (its objects are shared: the copy is small).
        let before = (!tool.reads).then(|| self.doc.clone());
        let out = check_args(tool, args).and_then(|()| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (tool.run)(self, &Args(args)))).unwrap_or_else(
                |_| {
                    if let Some(doc) = before {
                        self.doc = doc;
                    }
                    Err(format!("{} stopped with a fault of the program.", tool.name))
                },
            )
        });
        let news = self.doc.take_blend_news();
        match out {
            Ok(mut out) => {
                if let (1.., Some(v)) = (news.joined, out.value.as_object_mut()) {
                    v.insert(
                        "blends_joined".into(),
                        json!("A blend is one object now, in the color of its first layer: its layers cannot share rows any more."),
                    );
                }
                let mut content = vec![json!({"type": "text", "text": out.value.to_string()})];
                if let Some(png) = &out.png {
                    content.push(json!({"type": "image", "data": base64(png), "mimeType": "image/png"}));
                }
                json!({
                    "resultType": "complete",
                    "content": content,
                    "structuredContent": out.value,
                    "isError": false,
                })
            }
            Err(e) => json!({
                "resultType": "complete",
                "content": [{"type": "text", "text": e}],
                "isError": true,
            }),
        }
    }

    pub fn design(&self) -> &Design {
        self.doc.design()
    }

    /// One change of the design: one undo step. A change that the document
    /// refuses gives its reason.
    fn change<R>(&mut self, label: &str, f: impl FnOnce(&mut Design) -> R) -> Result<R, String> {
        let r = self.doc.edit(label, f);
        match self.doc.take_refused() {
            Some(why) => Err(format!("The change was refused: {why}.")),
            None => Ok(r),
        }
    }

    /// The design can go: it has no changes that are not saved, or the
    /// agent says to discard them.
    fn may_replace(&self, args: &Args) -> Result<(), String> {
        let discard = args.flag("discard_changes")?.unwrap_or(false);
        if self.doc.is_modified() && !self.design().objects().is_empty() && !discard {
            return Err(
                "The design has changes that are not saved. Use save_design first, or discard_changes: true.".into(),
            );
        }
        Ok(())
    }

    /// The design now: its name, file, machine, hoop, size, threads and
    /// stitch numbers.
    fn summary(&self) -> Value {
        let d = self.design();
        let size = d
            .view_extents()
            .map(|b| json!({"width": round(b.width()), "height": round(b.height())}));
        let hoop = match &d.hoop.selection {
            HoopSelection::Preset { id } => HoopCatalog::builtin()
                .get(id)
                .map(|h| json!({"id": id, "name": h.name, "width": h.width_mm, "height": h.height_mm})),
            HoopSelection::OpenField => None,
        };
        json!({
            "name": d.name,
            "file": self.path.as_ref().map(|p| p.display().to_string()),
            "saved": !self.doc.is_modified(),
            "machine": d.machine,
            "hoop": hoop,
            "fabric": d.fabric,
            "size_mm": size,
            "objects": d.objects().len(),
            "threads": d.threads.iter().map(|t| json!({"id": t.id.0, "name": t.name, "color": t.color.to_hex()})).collect::<Vec<_>>(),
            "stitches": self.numbers(),
            "undo_steps": self.doc.undo_len(),
            "undo": self.doc.undo_label(),
            "redo": self.doc.redo_label(),
        })
    }
}

/// A value of a tool, and a picture.
struct Out {
    value: Value,
    png: Option<Vec<u8>>,
}

fn out(value: Value) -> Result<Out, String> {
    Ok(Out { value, png: None })
}

/// The type of an argument.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Number,
    Text,
    Flag,
    Ids,
    Texts,
    Object,
    Objects,
}

struct Param {
    name: &'static str,
    kind: Kind,
    required: bool,
    about: &'static str,
}

const fn p(name: &'static str, kind: Kind, required: bool, about: &'static str) -> Param {
    Param {
        name,
        kind,
        required,
        about,
    }
}

/// A tool: a function of the program.
struct Tool {
    name: &'static str,
    title: &'static str,
    about: &'static str,
    params: &'static [Param],
    /// It only reads (the design and files); it changes nothing.
    reads: bool,
    /// It can take away work: a design that is not saved, objects, a file.
    destroys: bool,
    run: fn(&mut Session, &Args) -> Result<Out, String>,
}

impl Tool {
    fn listing(&self) -> Value {
        let mut properties = Map::new();
        for p in self.params {
            let mut s = match p.kind {
                Kind::Number => json!({"type": "number"}),
                Kind::Text => json!({"type": "string"}),
                Kind::Flag => json!({"type": "boolean"}),
                Kind::Ids => json!({"type": "array", "items": {"type": "integer"}}),
                Kind::Texts => json!({"type": "array", "items": {"type": "string"}}),
                Kind::Object => json!({"type": "object"}),
                Kind::Objects => json!({"type": "array", "items": {"type": "object"}}),
            };
            s["description"] = json!(p.about);
            properties.insert(p.name.into(), s);
        }
        let required: Vec<&str> = self.params.iter().filter(|p| p.required).map(|p| p.name).collect();
        let about = if self.reads {
            format!("{} It only reads.", self.about)
        } else {
            self.about.to_string()
        };
        json!({
            "name": self.name,
            "title": self.title,
            "description": about,
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false,
            },
            "annotations": {
                "title": self.title,
                "readOnlyHint": self.reads,
                "destructiveHint": self.destroys,
                "idempotentHint": self.reads,
                "openWorldHint": false,
            },
        })
    }
}

/// A tool refuses an argument that it does not take (and names the ones
/// that it takes), an argument that it needs and does not get, and an
/// argument of the wrong type.
fn check_args(tool: &Tool, args: &Map<String, Value>) -> Result<(), String> {
    let names = || tool.params.iter().map(|p| p.name).collect::<Vec<_>>().join(", ");
    for k in args.keys() {
        if !tool.params.iter().any(|p| p.name == k) {
            return Err(if tool.params.is_empty() {
                format!("{} takes no arguments (it got `{k}`).", tool.name)
            } else {
                format!("{} takes no argument `{k}`. It takes: {}.", tool.name, names())
            });
        }
    }
    let a = Args(args);
    for p in tool.params {
        let present = args.get(p.name).is_some_and(|v| !v.is_null());
        if p.required && !present {
            return Err(format!("{} needs `{}`: {}", tool.name, p.name, p.about));
        }
        if !present {
            continue;
        }
        match p.kind {
            Kind::Number => a.number(p.name).map(|_| ())?,
            Kind::Text => a.text(p.name).map(|_| ())?,
            Kind::Flag => a.flag(p.name).map(|_| ())?,
            Kind::Ids => a.ids(p.name).map(|_| ())?,
            Kind::Texts => a.texts(p.name).map(|_| ())?,
            Kind::Object => a.object(p.name).map(|_| ())?,
            Kind::Objects => a.objects(p.name).map(|_| ())?,
        }
    }
    Ok(())
}

/// The arguments of a call.
struct Args<'a>(&'a Map<String, Value>);

impl Args<'_> {
    fn get(&self, k: &str) -> Option<&Value> {
        self.0.get(k).filter(|v| !v.is_null())
    }

    fn number(&self, k: &str) -> Result<Option<f64>, String> {
        match self.get(k) {
            None => Ok(None),
            Some(v) => v
                .as_f64()
                .filter(|x| x.is_finite())
                .map(Some)
                .ok_or_else(|| format!("`{k}` must be a number")),
        }
    }

    fn need_number(&self, k: &str) -> Result<f64, String> {
        self.number(k)?.ok_or_else(|| format!("`{k}` is needed"))
    }

    fn text(&self, k: &str) -> Result<Option<&str>, String> {
        match self.get(k) {
            None => Ok(None),
            Some(v) => v.as_str().map(Some).ok_or_else(|| format!("`{k}` must be text")),
        }
    }

    fn need_text(&self, k: &str) -> Result<&str, String> {
        self.text(k)?.ok_or_else(|| format!("`{k}` is needed"))
    }

    fn flag(&self, k: &str) -> Result<Option<bool>, String> {
        match self.get(k) {
            None => Ok(None),
            Some(v) => v
                .as_bool()
                .map(Some)
                .ok_or_else(|| format!("`{k}` must be true or false")),
        }
    }

    fn ids(&self, k: &str) -> Result<Vec<ObjectId>, String> {
        let bad = || format!("`{k}` must be a list of object ids (whole numbers; list_objects gives them)");
        match self.get(k) {
            None => Ok(Vec::new()),
            Some(Value::Array(a)) => a.iter().map(|v| v.as_u64().map(ObjectId).ok_or_else(bad)).collect(),
            Some(_) => Err(bad()),
        }
    }

    fn texts(&self, k: &str) -> Result<Vec<String>, String> {
        let bad = || format!("`{k}` must be a list of texts");
        match self.get(k) {
            None => Ok(Vec::new()),
            Some(Value::Array(a)) => a
                .iter()
                .map(|v| v.as_str().map(str::to_string).ok_or_else(bad))
                .collect(),
            Some(_) => Err(bad()),
        }
    }

    fn objects(&self, k: &str) -> Result<Vec<&Map<String, Value>>, String> {
        let bad = || format!("`{k}` must be a list of objects");
        match self.get(k) {
            None => Ok(Vec::new()),
            Some(Value::Array(a)) => a.iter().map(|v| v.as_object().ok_or_else(bad)).collect(),
            Some(_) => Err(bad()),
        }
    }

    fn object(&self, k: &str) -> Result<Option<&Map<String, Value>>, String> {
        match self.get(k) {
            None => Ok(None),
            Some(v) => v
                .as_object()
                .map(Some)
                .ok_or_else(|| format!("`{k}` must be an object")),
        }
    }
}

/// The ids, all of them in the design.
fn objects_of(s: &Session, a: &Args) -> Result<Vec<ObjectId>, String> {
    let mut ids = a.ids("ids")?;
    // An id two times moves, scales or turns its object one time.
    let mut seen = std::collections::HashSet::new();
    ids.retain(|id| seen.insert(*id));
    if ids.is_empty() {
        return Err("`ids` is empty: give the ids of the objects (list_objects)".into());
    }
    if let Some(id) = ids.iter().find(|id| s.design().object(**id).is_none()) {
        return Err(format!(
            "the design has no object {} (list_objects gives the ids)",
            id.0
        ));
    }
    Ok(ids)
}

static TOOLS: [Tool; 30] = [
    Tool {
        name: "new_design",
        title: "New design",
        about: "Starts a new, empty design in place of the design of the session.",
        params: &[
            p("name", Kind::Text, false, "The name of the design."),
            p(
                "machine",
                Kind::Text,
                false,
                "The id of the machine (list_catalog machines).",
            ),
            p("hoop", Kind::Text, false, "The id of the hoop (list_catalog hoops)."),
            p(
                "fabric",
                Kind::Text,
                false,
                "The id of the fabric (list_catalog fabrics): the settings of new objects suit it.",
            ),
            p(
                "discard_changes",
                Kind::Flag,
                false,
                "Discard the changes of the design now that are not saved.",
            ),
        ],
        reads: false,
        destroys: true,
        run: new_design,
    },
    Tool {
        name: "set_design",
        title: "Design settings",
        about: "Changes the name, machine, hoop or fabric of the design, as one undo step. A new fabric changes the settings of the satin, fill and lettering objects for it, and of new objects.",
        params: &[
            p("name", Kind::Text, false, "The name of the design."),
            p(
                "machine",
                Kind::Text,
                false,
                "The id of the machine (list_catalog machines).",
            ),
            p("hoop", Kind::Text, false, "The id of the hoop (list_catalog hoops)."),
            p(
                "fabric",
                Kind::Text,
                false,
                "The id of the fabric (list_catalog fabrics), or \"none\".",
            ),
        ],
        reads: false,
        destroys: false,
        run: set_design,
    },
    Tool {
        name: "open_design",
        title: "Open design",
        about: "Opens a design: a project (.embproj), a machine file (as stitch objects) or an SVG file.",
        params: &[
            p("path", Kind::Text, true, "The file."),
            p(
                "discard_changes",
                Kind::Flag,
                false,
                "Discard the changes of the design now that are not saved.",
            ),
        ],
        reads: false,
        destroys: true,
        run: open_design,
    },
    Tool {
        name: "save_design",
        title: "Save design",
        about: "Saves the design as a project file (.embproj).",
        params: &[
            p(
                "path",
                Kind::Text,
                false,
                "The project file. Not needed if the design has a file.",
            ),
            p(
                "overwrite",
                Kind::Flag,
                false,
                "true: write over a file that is there already, or over changes that the user saved in the program. Ask the user first.",
            ),
        ],
        reads: false,
        destroys: true,
        run: save_design,
    },
    Tool {
        name: "design_info",
        title: "Design information",
        about: "The design: its name, file, machine, hoop (its field is round the middle, 0, 0), fabric, size and box, if it fits the hoop, threads, stitches, color changes, trims, the travel that shows, and the undo steps.",
        params: &[],
        reads: true,
        destroys: false,
        run: design_info,
    },
    Tool {
        name: "list_objects",
        title: "List objects",
        about: "The objects in sew order: id, kind, thread, box (mm: x and y of the top left corner, width, height), if the shape fits the hoop, and settings.",
        params: &[p("ids", Kind::Ids, false, "Only these objects.")],
        reads: true,
        destroys: false,
        run: list_objects,
    },
    Tool {
        name: "add_shape",
        title: "Add a shape",
        about: "Adds an object from SVG path text (M, L, H, V, C, S, Q, T, A, Z; mm): a run along the path, a fill of its closed parts (the first part the outline, the others holes), a satin column with the path as its middle line, or a vector shape with no stitches. Coordinates are mm from the middle of the hoop, x to the right and y down.",
        params: &[
            p(
                "svg_path",
                Kind::Text,
                true,
                "SVG path data in mm, for example \"M -30 0 A 30 30 0 1 0 30 0 A 30 30 0 1 0 -30 0 Z\".",
            ),
            p("stitch", Kind::Text, true, "run, fill, satin or vector."),
            p(
                "width_mm",
                Kind::Number,
                false,
                "The full width of a satin column, mm: half of it on each side of the path (4 if not given).",
            ),
            p(
                "color",
                Kind::Text,
                false,
                "The thread color, #rrggbb. The first thread if not given.",
            ),
        ],
        reads: false,
        destroys: false,
        run: add_shape,
    },
    Tool {
        name: "add_lettering",
        title: "Add lettering",
        about: "Adds lettering in a bundled embroidery font, with its middle at x, y.",
        params: &[
            p("text", Kind::Text, true, "The text (a new line starts a line)."),
            p(
                "font",
                Kind::Text,
                false,
                "A bundled embroidery font (list_catalog fonts). Block Sans if not given.",
            ),
            p(
                "height_mm",
                Kind::Number,
                false,
                "The height of the capital letters (15 if not given).",
            ),
            p(
                "x",
                Kind::Number,
                false,
                "The middle of the lettering, mm (0 if not given).",
            ),
            p(
                "y",
                Kind::Number,
                false,
                "The middle of the lettering, mm (0 if not given).",
            ),
            p(
                "color",
                Kind::Text,
                false,
                "The thread color, #rrggbb. The first thread if not given.",
            ),
        ],
        reads: false,
        destroys: false,
        run: add_lettering,
    },
    Tool {
        name: "lettering_from_shapes",
        title: "Lettering from shapes",
        about: "Makes lettering from fills, satin columns and vector shapes that are the text of a logo with no font (ADR 0182): the lettering engine sews each shape as a letter, with satin columns along its strokes and few trims. A small shape over or under a letter (a dot, an accent) is a part of it. The shapes of each thread (of vectors: each color) become lettering objects of that thread, in the place of the first of them in the sew order; the given runs in the area of the satin columns (their travel) go with them. The other objects and shapes with no area stay as they are. The lettering has the settings of lettering, with no text and no font.",
        params: &[
            p("ids", Kind::Ids, true, "The shapes of the letters (list_objects)."),
            p(
                "japanese",
                Kind::Flag,
                false,
                "The text is Japanese (kana and kanji): the letters get the steps of Japanese letters, so the ends of the strokes stay in the shapes (false if not given).",
            ),
        ],
        reads: false,
        destroys: true,
        run: lettering_from_shapes,
    },
    Tool {
        name: "make_letters_again",
        title: "Make letters again",
        about: "Makes the letters of lettering from shapes again from its kept shapes, with the lettering engine of this version (a design keeps the letters of the version that made them, ADR 0215). The letters, their places, the settings and the changes of single letters stay. With japanese, the letters are made as Japanese text or not (ADR 0218), and the lettering keeps the choice. Gives the number of letters that changed and if the order in which they sew changed (the lines of an older version can sew in a new order, ADR 0221); no undo step if nothing changed.",
        params: &[
            p("ids", Kind::Ids, true, "Lettering from shapes (list_objects)."),
            p(
                "japanese",
                Kind::Flag,
                false,
                "Make the letters as Japanese text (true) or not (false). If not given, each lettering keeps its choice.",
            ),
        ],
        reads: false,
        destroys: false,
        run: make_letters_again,
    },
    Tool {
        name: "set_settings",
        title: "Change settings",
        about: "Changes the settings of objects: the names that list_objects shows for each object, for example {\"spacing_mm\": 0.4, \"angle_deg\": 45} for a fill. Lettering also takes text, height_mm, font (the name of a font) and its other settings, and keeps the middle of its box. A wrong value gives an error that names the values that are allowed.",
        params: &[
            p("ids", Kind::Ids, true, "The objects."),
            p("settings", Kind::Object, true, "The settings to change, by name."),
        ],
        reads: false,
        destroys: false,
        run: set_settings,
    },
    Tool {
        name: "set_thread",
        title: "Change thread",
        about: "Gives objects the thread of a color (a thread of the design with that color, else a new thread).",
        params: &[
            p("ids", Kind::Ids, true, "The objects."),
            p("color", Kind::Text, true, "The color, #rrggbb."),
            p("name", Kind::Text, false, "The name of a new thread."),
        ],
        reads: false,
        destroys: false,
        run: set_thread,
    },
    Tool {
        name: "set_letter_threads",
        title: "Threads of letters",
        about: "Gives letters of one lettering threads of their own. `letters` sets all of them: a list of {\"index\": 0, \"color\": \"#rrggbb\"}, where index is the place of the letter in the text (from 0; spaces and line breaks count); the letters that are not in the list get the thread of the object, so an empty list takes the threads away. `parts` does the same for the parts that a font marks with a color and for the ornaments: {\"part\": \"flourish\", \"color\": \"#rrggbb\"}, \"underline\", or the color number of the font (1 is Color 2 of the font). A list that is not given stays as it is. The letters of a color sew together, with the fewest color changes. list_objects shows them as letter_threads.",
        params: &[
            p("id", Kind::Number, true, "The lettering."),
            p("letters", Kind::Objects, false, "The threads of letters."),
            p(
                "parts",
                Kind::Objects,
                false,
                "The threads of marked parts and ornaments.",
            ),
        ],
        reads: false,
        destroys: false,
        run: set_letter_threads,
    },
    Tool {
        name: "set_functions",
        title: "Functions at stitches",
        about: "Sets all the machine functions at stitches of one object (an empty list takes them away). Each one is {\"at\": [x, y], \"kind\": \"stop\", \"note\": \"Put on the foam\"}, {\"at\": [x, y], \"kind\": \"trim\"} or {\"at\": [x, y], \"kind\": \"color\", \"color\": \"#rrggbb\"}; also the kinds empty_stitches and empty_jumps with \"count\" (1 to 50), and needle_out and needle_in (between them the frame moves along the object with no stitches), and object with \"id\": another object that sews at that point, inside this one. It sews at the stitch of the object that is nearest to the point, also after a change of the object; with \"under\": true at a stitch of its underlay. After a color, the object goes on with that thread to its end. list_objects shows them as functions_at_stitches.",
        params: &[
            p("id", Kind::Number, true, "The object."),
            p("functions", Kind::Objects, true, "The functions."),
        ],
        reads: false,
        destroys: false,
        run: set_functions,
    },
    Tool {
        name: "move_objects",
        title: "Move",
        about: "Moves objects by dx and dy, or puts the middle of their box at x and y (0, 0 is the middle of the hoop).",
        params: &[
            p("ids", Kind::Ids, true, "The objects."),
            p("dx", Kind::Number, false, "To the right, mm."),
            p("dy", Kind::Number, false, "Down, mm."),
            p("x", Kind::Number, false, "The new middle of the box, mm (not with dx)."),
            p("y", Kind::Number, false, "The new middle of the box, mm (not with dy)."),
        ],
        reads: false,
        destroys: false,
        run: move_objects,
    },
    Tool {
        name: "scale_objects",
        title: "Scale",
        about: "Scales objects about the middle of their box: factor for both directions, or sx and sy.",
        params: &[
            p("ids", Kind::Ids, true, "The objects."),
            p("factor", Kind::Number, false, "The factor, for example 1.5."),
            p("sx", Kind::Number, false, "The factor across."),
            p("sy", Kind::Number, false, "The factor down."),
        ],
        reads: false,
        destroys: false,
        run: scale_objects,
    },
    Tool {
        name: "rotate_objects",
        title: "Rotate",
        about: "Rotates objects about the middle of their box, clockwise on the screen.",
        params: &[
            p("ids", Kind::Ids, true, "The objects."),
            p("degrees", Kind::Number, true, "The angle."),
        ],
        reads: false,
        destroys: false,
        run: rotate_objects,
    },
    Tool {
        name: "delete_objects",
        title: "Delete",
        about: "Deletes objects.",
        params: &[p("ids", Kind::Ids, true, "The objects.")],
        reads: false,
        destroys: true,
        run: delete_objects,
    },
    Tool {
        name: "undo",
        title: "Undo",
        about: "Takes back the last change.",
        params: &[],
        reads: false,
        destroys: false,
        run: undo,
    },
    Tool {
        name: "redo",
        title: "Redo",
        about: "Makes the last change that undo took back again.",
        params: &[],
        reads: false,
        destroys: false,
        run: redo,
    },
    Tool {
        name: "run_script",
        title: "Run a script",
        about: "Runs a script of the program (Rhai; the help topic Scripts has its functions) on the design. Its change is one undo step.",
        params: &[
            p("source", Kind::Text, true, "The script."),
            p("ids", Kind::Ids, false, "The selection that the script sees."),
            p(
                "inputs",
                Kind::Object,
                false,
                "The inputs of the script, by name (numbers, true or false, texts).",
            ),
        ],
        reads: false,
        destroys: false,
        run: run_script,
    },
    Tool {
        name: "check_design",
        title: "Check",
        about: "The warnings of the design: stitches outside the field of the hoop, the warnings of the stitch plan (density, sizes), travel that shows, loose parts of lace, the faults of stitch objects.",
        params: &[],
        reads: true,
        destroys: false,
        run: check_design,
    },
    Tool {
        name: "picture",
        title: "Picture",
        about: "A picture of the design with the 3D thread look (PNG), and its file if a path is given.",
        params: &[
            p("path", Kind::Text, false, "A PNG file to write."),
            p(
                "px_per_mm",
                Kind::Number,
                false,
                "Pixels for each mm (4 if not given; 0.5 to 20, and at most 2,000 pixels on a side).",
            ),
            p(
                "background",
                Kind::Text,
                false,
                "A plain color behind the design, #rrggbb, or \"none\" (clear). If not given: the fabric of the design (its weave in its color, else white).",
            ),
            p(
                "flat",
                Kind::Flag,
                false,
                "The flat look (lines) in place of the 3D look.",
            ),
        ],
        reads: false,
        destroys: true,
        run: picture,
    },
    Tool {
        name: "export",
        title: "Export",
        about: "Writes the output files of the design to a folder: machine files and, if asked, the worksheet, the approval sheet and the picture. A design in hoopings has a machine file for each hooping (name_1, name_2). Also the project file, which becomes the file of the design. PES and PEC files keep each thread as the nearest of the 64 colors of the Brother palette.",
        params: &[
            p("folder", Kind::Text, true, "The folder."),
            p(
                "formats",
                Kind::Texts,
                false,
                "Machine formats by extension, for example [\"pes\", \"dst\"]. The format of the machine if not given.",
            ),
            p("worksheet", Kind::Flag, false, "The production worksheet (PDF)."),
            p("approval", Kind::Flag, false, "The approval sheet (PDF)."),
            p(
                "colorways",
                Kind::Flag,
                false,
                "The colorway sheet: a picture and the threads of each colorway (PDF).",
            ),
            p(
                "films",
                Kind::Flag,
                false,
                "The color films: a picture for each thread (PDF).",
            ),
            p(
                "pattern",
                Kind::Flag,
                false,
                "The pieces of the appliqués at full size on paper (PDF), with their numbers on the worksheet.",
            ),
            p("picture", Kind::Flag, false, "The picture (PNG)."),
            p(
                "overwrite",
                Kind::Flag,
                false,
                "true: write over a project file in the folder that is not the file of this session. Ask the user first.",
            ),
        ],
        reads: false,
        destroys: true,
        run: export,
    },
    Tool {
        name: "test_swatches",
        title: "Test swatches",
        about: "Writes a new project with copies of objects, one for each value of a setting in equal steps, each with its value under it (sew it to find the setting for a fabric). The design of the session does not change.",
        params: &[
            p("ids", Kind::Ids, true, "The objects to copy."),
            p(
                "setting",
                Kind::Text,
                true,
                "spacing (the density: mm from one stitch to the next), stitch length, pull compensation, width, angle, underlay, lean, band overlap, distance from the curve, random rows, pull in percent, overlap of the parts, spacing for the thread, short stitches, longest point or corner overlap.",
            ),
            p(
                "from",
                Kind::Number,
                false,
                "The value of the first copy: mm, degrees for angle and lean, percent for random rows, pull in percent, spacing for the thread, short stitches and corner overlap, half widths for longest point (not for underlay).",
            ),
            p(
                "to",
                Kind::Number,
                false,
                "The value of the last copy (not for underlay).",
            ),
            p(
                "copies",
                Kind::Number,
                false,
                "The number of copies (5 if not given, at most 24).",
            ),
            p("path", Kind::Text, true, "The project file to write."),
            p(
                "overwrite",
                Kind::Flag,
                false,
                "true: write over a file that is there already. Ask the user first.",
            ),
        ],
        reads: false,
        destroys: true,
        run: test_swatches,
    },
    Tool {
        name: "quicker_to_sew",
        title: "Quicker to Sew",
        about: "Makes the design quicker to sew: merges similar threads, removes small details, joins color blocks, and sets the trim distance. Gives the numbers before and after and what changes (changed; with dry_run nothing changes, and would_change says if it would).",
        params: &[
            p(
                "merge_threads",
                Kind::Number,
                false,
                "Merge threads whose colors differ by this or less (CIE76; 5 if not given; 0: only the same color).",
            ),
            p(
                "small_details_mm",
                Kind::Number,
                false,
                "Remove fills, satin columns and lines smaller than this, mm (1 if not given; 0: none).",
            ),
            p(
                "fewer_color_changes",
                Kind::Flag,
                false,
                "Join color blocks (true if not given).",
            ),
            p(
                "gap_mm",
                Kind::Number,
                false,
                "Sew across gaps up to this, mm (3 if not given). Lettering has its own setting for the gaps between letters (trim_over_mm).",
            ),
            p("dry_run", Kind::Flag, false, "Only give the numbers; change nothing."),
        ],
        reads: false,
        destroys: true,
        run: quicker_to_sew,
    },
    Tool {
        name: "check_machine_file",
        title: "Check a machine file",
        about: "Checks the stitches of a machine file (or of the stitch objects of a project): short and long stitches, color changes to the same thread, long jumps with no trim, short pieces, no lock stitches, travel that shows. Also its size, stitches, colors, trims and threads (the colors that the file keeps).",
        params: &[
            p("path", Kind::Text, true, "The file."),
            p(
                "machine",
                Kind::Text,
                false,
                "The id of the machine for the stitch lengths.",
            ),
            p(
                "hoop",
                Kind::Text,
                false,
                "The id of a hoop: the result says if the stitches fit its field with their middle at the middle of the hoop (as the machine puts them).",
            ),
        ],
        reads: true,
        destroys: false,
        run: check_machine_file,
    },
    Tool {
        name: "fix_machine_file",
        title: "Fix a machine file",
        about: "Fixes the stitches of a machine file and writes the result: joins color blocks of the same thread, removes short stitches, splits long stitches, trims long jumps, adds lock stitches. The other needle points stay.",
        params: &[
            p("path", Kind::Text, true, "The file."),
            p(
                "out",
                Kind::Text,
                true,
                "The file to write (its extension gives the format).",
            ),
            p(
                "fixes",
                Kind::Texts,
                false,
                "Some of join, short, long, jumps, locks (all if not given).",
            ),
            p(
                "machine",
                Kind::Text,
                false,
                "The id of the machine for the stitch lengths.",
            ),
        ],
        reads: false,
        destroys: true,
        run: fix_machine_file,
    },
    Tool {
        name: "show",
        title: "Show in the program",
        about: "Saves the design (to its file, or to a file in the folder for temporary files) and opens it in ShokujoDX: in a tab of the program that runs, else in a new program.",
        params: &[],
        reads: false,
        destroys: false,
        run: show,
    },
    Tool {
        name: "list_catalog",
        title: "List names",
        about: "The names to use in other tools: fonts (kind, size range in mm, quality score), machines (brand, formats, hoops), hoops, fabrics or swatch settings.",
        params: &[p(
            "what",
            Kind::Text,
            true,
            "fonts, machines, hoops, fabrics or settings.",
        )],
        reads: true,
        destroys: false,
        run: list_catalog,
    },
];

// --- The tools -----------------------------------------------------------

fn new_design(s: &mut Session, a: &Args) -> Result<Out, String> {
    s.may_replace(a)?;
    let mut d = Design::new(a.text("name")?.unwrap_or("Design"));
    if let Some(m) = a.text("machine")? {
        if MachineCatalog::builtin().get(m).is_none() {
            return Err(format!("no machine {m:?} (list_catalog machines)"));
        }
        d.machine = Some(m.to_string());
    }
    if let Some(h) = a.text("hoop")? {
        if HoopCatalog::builtin().get(h).is_none() {
            return Err(format!("no hoop {h:?} (list_catalog hoops)"));
        }
        d.hoop.selection = HoopSelection::Preset { id: h.to_string() };
    }
    if let Some(f) = a.text("fabric")? {
        let fabrics = emb_model::FabricCatalog::builtin();
        if fabrics.get(f).is_none() {
            return Err(format!("no fabric {f:?} (list_catalog fabrics)"));
        }
        d.set_fabric(&fabrics, Some(f), false);
    }
    s.doc = Document::new(d);
    s.path = None;
    s.shown = None;
    s.known.clear();
    out(s.summary())
}

fn set_design(s: &mut Session, a: &Args) -> Result<Out, String> {
    let name = a.text("name")?.map(str::to_string);
    let machine = a.text("machine")?.map(str::to_string);
    let hoop = a.text("hoop")?.map(str::to_string);
    let fabrics = emb_model::FabricCatalog::builtin();
    let fabric = match a.text("fabric")? {
        None => None,
        Some(f) if f.eq_ignore_ascii_case("none") => Some(None),
        Some(f) if fabrics.get(f).is_some() => Some(Some(f.to_string())),
        Some(f) => return Err(format!("no fabric {f:?} (list_catalog fabrics)")),
    };
    if name.is_none() && machine.is_none() && hoop.is_none() && fabric.is_none() {
        return Err("give one or more of name, machine, hoop, fabric".into());
    }
    if let Some(m) = &machine
        && MachineCatalog::builtin().get(m).is_none()
    {
        return Err(format!("no machine {m:?} (list_catalog machines)"));
    }
    if let Some(h) = &hoop
        && HoopCatalog::builtin().get(h).is_none()
    {
        return Err(format!("no hoop {h:?} (list_catalog hoops)"));
    }
    let changed = s.change("Design settings", |d| {
        if let Some(n) = name {
            d.name = n;
        }
        if let Some(m) = machine {
            d.machine = Some(m);
        }
        if let Some(h) = hoop {
            d.hoop.selection = HoopSelection::Preset { id: h };
        }
        fabric.map(|f| d.set_fabric(&fabrics, f.as_deref(), true).len())
    })?;
    let mut v = s.summary();
    if let Some(n) = changed {
        v["objects_changed_for_the_fabric"] = json!(n);
    }
    out(v)
}

fn open_design(s: &mut Session, a: &Args) -> Result<Out, String> {
    s.may_replace(a)?;
    let path = PathBuf::from(a.need_text("path")?);
    let d = match read_input(&path)? {
        Input::Design(d) => *d,
        Input::Stitches(st, n) => crate::design_of_file(&st, &n, &crate::stem(&path)),
    };
    let is_project = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(project::FILE_EXTENSION));
    s.doc = Document::new(d);
    s.shown = None;
    s.known.clear();
    if is_project {
        s.note_file(&path);
    }
    s.path = is_project.then_some(path);
    out(s.summary())
}

fn save_design(s: &mut Session, a: &Args) -> Result<Out, String> {
    let path = match a.text("path")? {
        Some(p) => {
            let mut p = PathBuf::from(p);
            match p.extension().map(|e| e.to_string_lossy().to_lowercase()) {
                None => {
                    p.set_extension(project::FILE_EXTENSION);
                }
                Some(e) if e == project::FILE_EXTENSION => {}
                Some(e) => {
                    return Err(format!(
                        "a project file ends in .{}, not in .{e} (export writes machine files and pictures)",
                        project::FILE_EXTENSION
                    ));
                }
            }
            p
        }
        None => s.path.clone().ok_or("the design has no file yet: give `path`")?,
    };
    s.save_to(&path, a.flag("overwrite")?.unwrap_or(false))?;
    s.doc.mark_saved();
    s.path = Some(path.clone());
    out(json!({"saved": path.display().to_string()}))
}

fn design_info(s: &mut Session, _: &Args) -> Result<Out, String> {
    let mut v = s.summary();
    let d = s.design();
    v["box_mm"] = json!(boxes(d, &d.objects().iter().map(|o| o.id).collect::<Vec<_>>()).map(box_value));
    if let Some(h) = hoop_of(d) {
        let p = s.plan();
        v["fits_hoop"] = json!(outside_hoop(d, &h, &p).is_empty());
    }
    out(v)
}

fn list_objects(s: &mut Session, a: &Args) -> Result<Out, String> {
    let only = a.ids("ids")?;
    let d = s.design();
    let list: Vec<Value> = d
        .objects()
        .iter()
        .filter(|o| only.is_empty() || only.contains(&o.id))
        .map(|o| {
            let b = boxes(d, &[o.id]);
            let thread = d.thread(o.thread);
            let mut v = json!({
                "id": o.id.0,
                "fits_hoop": shape_fits_hoop(d, o.id),
                "kind": o.type_name(),
                "thread": {"id": o.thread.0, "color": thread.map(|t| t.color.to_hex())},
                "box_mm": b.map(box_value),
                "settings": shown_settings(&o.kind),
            });
            if let Some(n) = &o.name {
                v["name"] = json!(n);
            }
            if o.locked {
                v["locked"] = json!(true);
            }
            if let ObjectKind::Lettering(l) = &o.kind
                && let Some(t) = letter_threads(d, l)
            {
                v["letter_threads"] = t;
            }
            if !o.stitch_functions.is_empty() {
                v["functions_at_stitches"] = json!(o.stitch_functions);
            }
            v
        })
        .collect();
    out(json!({"objects": list}))
}

fn add_shape(s: &mut Session, a: &Args) -> Result<Out, String> {
    let stitch = a.need_text("stitch")?.to_lowercase();
    let svg = a.need_text("svg_path")?;
    let color = a.text("color")?.map(parse_color).transpose()?;
    let width = a.number("width_mm")?.unwrap_or(4.0);
    let current = s.design().current.clone();
    let kind = match stitch.as_str() {
        "vector" => {
            let mut kinds = svg_kinds(svg)?;
            if kinds.len() > 1 {
                return Err("the path text gives more than one shape".into());
            }
            kinds.remove(0)
        }
        "run" => ObjectKind::Running {
            path: svg_outline(svg)?,
            params: current.running,
        },
        "satin" => {
            if width <= 0.0 {
                return Err("`width_mm` must be more than 0".into());
            }
            ObjectKind::Satin {
                geometry: emb_model::SatinGeometry::from_centerline(&svg_outline(svg)?, width),
                params: current.satin,
            }
        }
        "fill" => {
            let mut parts = subpaths(&svg_outline(svg)?).into_iter();
            let outer = parts.next().ok_or("the path text gives no shape")?;
            ObjectKind::Fill {
                outer,
                holes: parts.collect(),
                params: current.fill,
            }
        }
        other => return Err(format!("`stitch` is run, fill, satin or vector, not {other:?}")),
    };
    let id = s.change("Add shape", |d| {
        let t = thread_of(d, color);
        d.add_object(t, kind)
    })?;
    out(json!({"added": id.0, "object": object_value(s.design(), id)}))
}

fn add_lettering(s: &mut Session, a: &Args) -> Result<Out, String> {
    let text = a.need_text("text")?;
    if text.trim().is_empty() {
        return Err("`text` is empty".into());
    }
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(format!("`text` has more than {MAX_TEXT_CHARS} characters"));
    }
    let family = a.text("font")?.unwrap_or(emb_letter::bundled::DEFAULT_EMBROIDERY);
    let font = emb_letter::bundled::embroidery(family)
        .ok_or_else(|| format!("no bundled embroidery font {family:?} (list_catalog fonts)"))?;
    let height = a.number("height_mm")?.unwrap_or(15.0);
    if height <= 0.0 {
        return Err("`height_mm` must be more than 0".into());
    }
    let at = Point::new(a.number("x")?.unwrap_or(0.0), a.number("y")?.unwrap_or(0.0));
    let color = a.text("color")?.map(parse_color).transpose()?;
    let mut l = emb_model::Lettering::new(text, emb_letter::LetterSource::font_ref(&font), height, Point::ZERO);
    emb_letter::relayout(&mut l, &font);
    let mut kind = ObjectKind::Lettering(Box::new(l));
    if let Some(b) = kind_box(&kind) {
        let c = b.center();
        kind.transform(&Transform::translate(at.x - c.x, at.y - c.y));
    }
    let id = s.change("Add lettering", |d| {
        let mut kind = kind;
        d.fabric_change(&emb_model::FabricCatalog::builtin()).object(&mut kind);
        let t = thread_of(d, color);
        if let ObjectKind::Lettering(l) = &mut kind {
            let own = d.thread(t).map(|t| t.color);
            emb_letter::special::set_up(d, l, own, &font, None);
        }
        d.add_object(t, kind)
    })?;
    out(json!({"added": id.0, "object": object_value(s.design(), id)}))
}

fn lettering_from_shapes(s: &mut Session, a: &Args) -> Result<Out, String> {
    use emb_letter::shape_objects;
    let ids = objects_of(s, a)?;
    let mut parts = shape_objects::parts(s.design(), |id| ids.contains(&id));
    if parts.is_empty() {
        return Err("none of the objects is a fill, satin column or vector shape with an area".into());
    }
    let japanese = a.flag("japanese")?.unwrap_or(false);
    let shapes: Vec<_> = parts.iter_mut().map(|p| std::mem::take(&mut p.shapes)).collect();
    let none = || std::sync::atomic::AtomicUsize::new(0);
    let made = shape_objects::make(
        &shapes,
        japanese,
        &none(),
        &none(),
        &std::sync::atomic::AtomicBool::new(false),
    )
    .ok_or("the letters were not made")?;
    let change = s.design().fabric_change(&emb_model::FabricCatalog::builtin());
    let kinds = shape_objects::lettering(made, &change);
    if kinds.iter().all(Vec::is_empty) {
        return Err("no letters were found in the shapes".into());
    }
    let colors = s.design().color_functions();
    let new = s.change("Lettering from shapes", |d| shape_objects::place(d, &parts, kinds))?;
    let d = s.design();
    let lost = colors.saturating_sub(d.color_functions());
    let mut v = json!({
        "made": new.iter().map(|id| id.0).collect::<Vec<_>>(),
        "letters": new.iter().filter_map(|id| d.object(*id)).filter_map(|o| shape_objects::kept_shapes(&o.kind)).map(|k| k.letters.len()).sum::<usize>(),
        "objects": new.iter().map(|id| object_value(d, *id)).collect::<Vec<_>>(),
    });
    if lost > 0 {
        // Color changes at stitches of the shapes.
        v["lost_color_changes"] = json!(lost);
    }
    out(v)
}

fn make_letters_again(s: &mut Session, a: &Args) -> Result<Out, String> {
    use emb_letter::shape_objects;
    let ids = objects_of(s, a)?;
    let objects: Vec<_> = s
        .design()
        .objects()
        .iter()
        .filter(|o| ids.contains(&o.id))
        .cloned()
        .collect();
    if let Some(o) = objects.iter().find(|o| shape_objects::kept_shapes(&o.kind).is_none()) {
        return Err(format!(
            "object {} is not lettering from shapes (lettering_from_shapes makes it)",
            o.id.0
        ));
    }
    let groups = shape_objects::found_again(&objects, a.flag("japanese")?);
    let made = emb_letter::shape_letters::make_letters(
        &groups,
        &std::sync::atomic::AtomicBool::new(false),
        &std::sync::atomic::AtomicUsize::new(0),
    )
    .ok_or("the letters were not made")?;
    let again = shape_objects::again(&objects, made);
    let (changed, letters, order, step) = (again.changed, again.letters, again.order_changed, !again.new.is_empty());
    if step {
        s.change("Make letters again", |d| shape_objects::set_again(d, again.new))?;
    }
    out(json!({
        "letters": letters,
        "changed_letters": changed,
        "order_changed": order,
        "changed": step,
    }))
}

fn set_settings(s: &mut Session, a: &Args) -> Result<Out, String> {
    let ids = objects_of(s, a)?;
    let patch = a.object("settings")?.cloned().unwrap_or_default();
    if patch.is_empty() {
        return Err("`settings` is empty".into());
    }
    // All the new settings first: an error changes nothing.
    let mut new = Vec::new();
    for id in &ids {
        let o = s.design().object(*id).ok_or("no object")?;
        new.push((
            *id,
            with_settings(&o.kind, &patch).map_err(|e| format!("object {}: {e}", id.0))?,
        ));
    }
    s.change("Change settings", |d| {
        for (id, kind) in new {
            // Lettering that is laid out again keeps the middle of its box.
            let keep = matches!(kind, ObjectKind::Lettering(_))
                .then(|| boxes(d, &[id]).map(|b| b.center()))
                .flatten();
            if let Some(o) = d.object_mut(id) {
                o.kind = kind;
            }
            if let (Some(was), Some(now)) = (keep, boxes(d, &[id]).map(|b| b.center()))
                && was.distance(now) > 1e-9
            {
                d.transform_objects(&[id], &Transform::translate(was.x - now.x, was.y - now.y));
            }
        }
    })?;
    let changed: Vec<Value> = ids.iter().map(|id| object_value(s.design(), *id)).collect();
    out(json!({"changed": changed}))
}

fn set_thread(s: &mut Session, a: &Args) -> Result<Out, String> {
    let ids = objects_of(s, a)?;
    let color = parse_color(a.need_text("color")?)?;
    let name = a.text("name")?.map(str::to_string);
    let t = s.change("Change thread", |d| {
        let had = d.threads.iter().any(|t| t.color == color && !t.borer);
        let t = d.thread_for_color(color);
        if !had
            && let Some(n) = name
            && let Some(th) = d.threads.iter_mut().find(|th| th.id == t)
        {
            th.name = n;
        }
        for id in &ids {
            if let Some(o) = d.object_mut(*id) {
                o.thread = t;
            }
        }
        d.remove_unused_threads();
        t
    })?;
    out(json!({"thread": t.0, "objects": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))
}

/// The threads of the letters and of the marked parts of `l`, for a reply;
/// `None` if all have the thread of the object.
fn letter_threads(d: &Design, l: &emb_model::Lettering) -> Option<Value> {
    l.named_threads().next()?;
    let color = |t| d.thread(t).map(|t| t.color.to_hex());
    let letters: Vec<Value> = (l.edits.iter())
        .filter_map(|e| {
            let letter = l.letters.iter().find(|x| x.index == e.index)?;
            Some(json!({"index": e.index, "letter": letter.text, "color": color(e.thread?)}))
        })
        .collect();
    let parts: Vec<Value> = (l.part_threads.iter())
        .map(|p| json!({"part": part_name(p.color), "color": color(p.thread)}))
        .collect();
    Some(json!({"letters": letters, "parts": parts}))
}

/// The name of the color number of a part of lettering.
fn part_name(color: u32) -> Value {
    match color {
        FLOURISH_COLOR => json!("flourish"),
        UNDERLINE_COLOR => json!("underline"),
        n => json!(n),
    }
}

fn set_letter_threads(s: &mut Session, a: &Args) -> Result<Out, String> {
    let n = a.need_number("id")?;
    let id = ObjectId(n as u64);
    let o = s.design().object(id).filter(|o| n == o.id.0 as f64);
    let o = o.ok_or_else(|| format!("the design has no object {n}"))?;
    let ObjectKind::Lettering(l) = &o.kind else {
        return Err("the object is not lettering".into());
    };
    if l.piece.is_some() {
        return Err(
            "the lettering has only the letters of one thread of a text: change the thread of the object".into(),
        );
    }
    if a.get("letters").is_none() && a.get("parts").is_none() {
        return Err("`letters` or `parts` is needed".into());
    }
    let color_of = |m: &Map<String, Value>| {
        let c = m.get("color").and_then(Value::as_str);
        parse_color(c.ok_or("`color` must be #rrggbb")?)
    };
    // The letters and the parts that the window offers too.
    let letters: Vec<usize> = (l.letters.iter())
        .filter(|x| !x.text.is_empty())
        .map(|x| x.index)
        .collect();
    let mut of_letters: Vec<(usize, Rgb)> = Vec::new();
    for m in a.objects("letters")? {
        let index = m.get("index").and_then(Value::as_u64).map(|i| i as usize);
        let index = index
            .filter(|i| letters.contains(i))
            .ok_or_else(|| format!("no letter has the index {}", m.get("index").unwrap_or(&Value::Null)))?;
        of_letters.push((index, color_of(m)?));
    }
    let mut allowed: Vec<u32> = l.colors().into_iter().filter(|c| *c <= MAX_FONT_COLOR).collect();
    let ornaments = !l.direction.is_stacked();
    allowed.extend((l.flourish.is_some() && ornaments).then_some(FLOURISH_COLOR));
    allowed.extend((l.underline.is_some() && ornaments).then_some(UNDERLINE_COLOR));
    let mut of_parts: Vec<(u32, Rgb)> = Vec::new();
    for m in a.objects("parts")? {
        let part = m.get("part").unwrap_or(&Value::Null);
        let color = allowed.iter().copied().find(|c| part_name(*c) == *part);
        let color = color.ok_or_else(|| {
            let names: Vec<String> = allowed.iter().map(|c| part_name(*c).to_string()).collect();
            format!("the lettering has no part {part} (it has: {})", names.join(", "))
        })?;
        of_parts.push((color, color_of(m)?));
    }
    let (own, mut l) = (o.thread, l.clone());
    if a.get("parts").is_some() {
        // The layout is necessary below: an error of it changes nothing.
        with_settings(&o.kind, &Map::new())?;
    }
    let (has_letters, has_parts) = (a.get("letters").is_some(), a.get("parts").is_some());
    s.change("Threads of letters", |d| {
        if has_letters {
            l.edits.iter_mut().for_each(|e| e.thread = None);
            for (index, c) in of_letters {
                let t = d.thread_for_color(c);
                l.edit_mut(index).thread = (t != own).then_some(t);
            }
            l.prune_edits();
        }
        if has_parts {
            l.part_threads.clear();
            for (color, c) in of_parts {
                // (Also the thread of the object: its letter can have another.)
                let t = d.thread_for_color(c);
                l.set_color_thread(color, Some(t));
            }
        }
        // An ornament gets its color number in the layout.
        let kind = ObjectKind::Lettering(l);
        let laid = has_parts.then(|| with_settings(&kind, &Map::new()).ok()).flatten();
        let kind = laid.unwrap_or(kind);
        if let Some(o) = d.object_mut(id) {
            o.kind = kind;
        }
        d.remove_unused_threads();
    })?;
    let mut v = numbers(s.design());
    if let Some(ObjectKind::Lettering(l)) = s.design().object(id).map(|o| &o.kind) {
        v["letter_threads"] = letter_threads(s.design(), l).unwrap_or(Value::Null);
    }
    out(v)
}

fn set_functions(s: &mut Session, a: &Args) -> Result<Out, String> {
    let n = a.need_number("id")?;
    let id = ObjectId(n as u64);
    let o = s.design().object(id).filter(|o| n == o.id.0 as f64);
    if !o.ok_or_else(|| format!("the design has no object {n}"))?.kind.sews() {
        return Err("the object sews no stitches".into());
    }
    // A color becomes a thread of the design in the same change.
    let mut list = Vec::new();
    for f in a.objects("functions")? {
        let mut f = f.clone();
        let color = match f.remove("color") {
            None => None,
            Some(Value::String(c)) => Some(parse_color(&c)?),
            Some(_) => return Err("`color` must be #rrggbb".into()),
        };
        if color.is_some() {
            f.insert("to".into(), json!(0));
        }
        let f: emb_model::StitchFunction =
            serde_json::from_value(Value::Object(f)).map_err(|e| format!("a function is wrong: {e}"))?;
        // The thread of a color comes later.
        let mut probe = f.clone();
        if color.is_some() {
            probe.kind = emb_model::FunctionKind::Trim;
        }
        s.design().check_functions(std::slice::from_ref(&probe))?;
        list.push((f, color));
    }
    if list.len() > emb_model::StitchFunction::MAX {
        return Err(format!("more than {} functions", emb_model::StitchFunction::MAX));
    }
    s.change("Functions at stitches", |d| {
        let list = list
            .into_iter()
            .map(|(mut f, color)| {
                if let (Some(c), Some(t)) = (color, f.thread_mut()) {
                    *t = d.thread_for_color(c);
                }
                f
            })
            .collect();
        if let Some(o) = d.object_mut(id) {
            o.stitch_functions = list;
        }
        d.remove_unused_threads();
    })?;
    // The functions that sew: one at the end of the object does nothing.
    let p = plan(s.design(), &plan_options(s.design(), None).unwrap_or_default());
    let sews = p.functions.iter().filter(|f| f.object == id).count();
    let mut v = numbers_of(&p);
    v["functions"] = json!(s.design().object(id).map_or(0, |o| o.stitch_functions.len()));
    v["functions_that_sew"] = json!(sews);
    out(v)
}

fn move_objects(s: &mut Session, a: &Args) -> Result<Out, String> {
    let ids = objects_of(s, a)?;
    let (x, y, dx, dy) = (a.number("x")?, a.number("y")?, a.number("dx")?, a.number("dy")?);
    if (x.is_some() && dx.is_some()) || (y.is_some() && dy.is_some()) {
        return Err("give dx or x, and dy or y, not both".into());
    }
    let c = boxes(s.design(), &ids).map(|b| b.center()).unwrap_or(Point::ZERO);
    let t = Transform::translate(
        x.map_or(dx.unwrap_or(0.0), |x| x - c.x),
        y.map_or(dy.unwrap_or(0.0), |y| y - c.y),
    );
    transform(s, "Move", &ids, t)
}

fn scale_objects(s: &mut Session, a: &Args) -> Result<Out, String> {
    let ids = objects_of(s, a)?;
    let f = a.number("factor")?;
    let (sx, sy) = (
        a.number("sx")?.or(f).unwrap_or(1.0),
        a.number("sy")?.or(f).unwrap_or(1.0),
    );
    if !(sx > 0.0 && sy > 0.0) {
        return Err("the factors must be more than 0".into());
    }
    let t = about_middle(s.design(), &ids, Transform::scale(sx, sy))?;
    transform(s, "Scale", &ids, t)
}

fn rotate_objects(s: &mut Session, a: &Args) -> Result<Out, String> {
    let ids = objects_of(s, a)?;
    let t = about_middle(s.design(), &ids, Transform::rotate_deg(a.need_number("degrees")?))?;
    transform(s, "Rotate", &ids, t)
}

fn delete_objects(s: &mut Session, a: &Args) -> Result<Out, String> {
    let ids = objects_of(s, a)?;
    s.change("Delete", |d| {
        for id in &ids {
            d.remove_object(*id);
        }
        d.remove_unused_threads();
    })?;
    out(json!({"deleted": ids.iter().map(|i| i.0).collect::<Vec<_>>(), "objects": s.design().objects().len()}))
}

fn undo(s: &mut Session, _: &Args) -> Result<Out, String> {
    let label = s.doc.undo().ok_or("nothing to undo")?;
    out(json!({"undone": label, "objects": s.design().objects().len()}))
}

fn redo(s: &mut Session, _: &Args) -> Result<Out, String> {
    let label = s.doc.redo().ok_or("nothing to redo")?;
    out(json!({"redone": label, "objects": s.design().objects().len()}))
}

fn run_script(s: &mut Session, a: &Args) -> Result<Out, String> {
    let source = a.need_text("source")?;
    let selection = a.ids("ids")?;
    let mut inputs = BTreeMap::new();
    for (k, v) in a.object("inputs")?.into_iter().flatten() {
        let value = match v {
            Value::Number(n) => emb_script::InputValue::Number(n.as_f64().unwrap_or(0.0)),
            Value::Bool(b) => emb_script::InputValue::Bool(*b),
            Value::String(t) => emb_script::InputValue::Text(t.clone()),
            _ => return Err(format!("the input `{k}` must be a number, true or false, or text")),
        };
        inputs.insert(k.clone(), value);
    }
    let catalog = MachineCatalog::builtin();
    let profile = s.design().machine.as_deref().and_then(|m| catalog.get(m));
    let outcome = emb_script::run(
        source,
        s.design(),
        &selection,
        &inputs,
        profile,
        &emb_script::Limits::default(),
    )
    .map_err(|e| match e.line {
        Some(l) => format!("the script stopped at line {l}: {}", e.message),
        None => format!("the script stopped: {}", e.message),
    })?;
    if outcome.changed {
        let new = outcome.design;
        s.change("Run script", |d| *d = new)?;
    }
    out(json!({
        "changed": outcome.changed,
        "messages": outcome.messages,
        "selection": outcome.selection.iter().map(|i| i.0).collect::<Vec<_>>(),
    }))
}

fn check_design(s: &mut Session, _: &Args) -> Result<Out, String> {
    let d = s.design();
    let opts = plan_options(d, None).unwrap_or_default();
    let p = s.plan();
    let mut warnings: Vec<Value> = Vec::new();
    // My Hoops and My Machines are in the settings of the program.
    if let HoopSelection::Preset { id } = &d.hoop.selection
        && hoop_of(d).is_none()
    {
        warnings.push(json!({"object": null, "text": format!(
            "The hoop {id} is not in the catalog (it can be one of My Hoops of the program): the field was not checked."
        )}));
    }
    if let Err(e) = plan_options(d, None) {
        warnings.push(json!({"object": null, "text": format!("{e}; the limits of a usual machine were used.")}));
    }
    if let Some(h) = hoop_of(d) {
        for (object, at) in outside_hoop(d, &h, &p) {
            warnings.push(json!({
                "object": object.0,
                "text": format!("Stitches outside the field of the hoop {} ({} × {} mm)", h.name, h.width_mm, h.height_mm),
                "at_mm": [round(at.x), round(at.y)],
            }));
        }
    }
    warnings.extend(
        p.warnings
            .iter()
            .map(|w| json!({"object": w.object.map(|o| o.0), "text": w.message})),
    );
    // Travel that shows (P22 Milestone 1, ADR 0167): the limits of Design
    // info.
    if !emb_stitch::lace::is_lace(d, &emb_model::FabricCatalog::builtin()) {
        let shown = emb_stitch::shown_travel::shown_travel(&p);
        for o in shown.by_object() {
            if o.on_stitches_mm > 2.0 {
                warnings.push(json!({"object": o.object.0, "text": format!("Travel shows on top of sewn stitches: {:.1} mm", o.on_stitches_mm)}));
            }
            if let Some(piece) = o.longest_on_fabric.map(|i| &shown.pieces[i])
                && piece.length() >= 4.0
            {
                warnings.push(json!({"object": o.object.0, "text": format!("Travel shows on the fabric: {:.1} mm in one piece", piece.length())}));
            }
        }
    }
    if let Some(lace) = crate::lace_report(d, None)? {
        warnings.push(json!({"object": null, "text": lace}));
    }
    // The stitch objects as a machine file (ADR 0172).
    let stitch_ids: Vec<ObjectId> = d
        .objects()
        .iter()
        .filter(|o| matches!(o.kind, ObjectKind::Stitches { .. }))
        .map(|o| o.id)
        .collect();
    if !stitch_ids.is_empty() {
        let (records, owner) = emb_model::records_of_stitch_objects(d, &stitch_ids);
        let c = emb_art::file_check::check(&records, &opts.for_design(d));
        for f in &c.found {
            let object = owner.get(f.record).and_then(|&k| stitch_ids.get(k)).map(|i| i.0);
            warnings
                .push(json!({"object": object, "text": f.fault.cli_text(), "at_mm": [round(f.at.x), round(f.at.y)]}));
        }
    }
    out(json!({"warnings": warnings, "stitches": numbers_of(&p)}))
}

fn picture(s: &mut Session, a: &Args) -> Result<Out, String> {
    // A picture is written only to a PNG file (not over a project).
    if let Some(path) = a.text("path")?
        && !path.to_lowercase().ends_with(".png")
    {
        return Err(format!("`path` must be a .png file (it is {path:?})"));
    }
    let d = s.design();
    let b = d.view_extents().ok_or("the design has nothing to show")?;
    let mut px = a.number("px_per_mm")?.unwrap_or(4.0).clamp(0.5, 20.0);
    let side = b.width().max(b.height()) + 4.0;
    if side * px > 2000.0 {
        px = 2000.0 / side;
    }
    let p = s.plan();
    let preset = emb_model::FabricCatalog::builtin().of(d);
    let flat = a.flag("flat")?.unwrap_or(false);
    let plain = a.text("background")?.is_some();
    // A color that the agent gives is plain (no weave of the fabric); with
    // no color the fabric of the design shows (its weave in its color, else
    // white).
    let look = if plain && !flat {
        emb_render::raster::Look::three_d(None)
    } else {
        crate::picture_look(d, flat)
    };
    let (background, ground) = match a.text("background")? {
        Some(t) if t.eq_ignore_ascii_case("none") => (None, None),
        Some(t) => (Some(parse_color(t)?), None),
        None => (
            Some(d.background.unwrap_or(Rgb(255, 255, 255))),
            Some(emb_render::fabric::Ground::of(&preset, d)),
        ),
    };
    let spans = p.spans.iter().map(|s| (s.object, s.records.clone()));
    let pic = emb_render::picture::design_picture(d, &p.stitches, spans, ground, px, 2.0, background, &look);
    let png = pic.png();
    let mut value = json!({"width": pic.width, "height": pic.height, "px_per_mm": round(px)});
    if let Some(path) = a.text("path")? {
        emb_geom::file::write(Path::new(path), &png).map_err(|e| format!("{path}: {e}"))?;
        value["file"] = json!(path);
    }
    Ok(Out { value, png: Some(png) })
}

fn export(s: &mut Session, a: &Args) -> Result<Out, String> {
    let folder = PathBuf::from(a.need_text("folder")?);
    let d = s.design();
    let name = file_name_of(&d.name);
    let proj = folder.join(format!("{name}.{}", project::FILE_EXTENSION));
    // The checks first: a wrong format or machine leaves no file.
    plan_options(d, None)?;
    for f in a.texts("formats")? {
        let f = f.trim_start_matches('.').to_lowercase();
        if !emb_formats::WRITE_EXTENSIONS.contains(&f.as_str()) {
            return Err(format!("no format {f:?} (list_catalog formats)"));
        }
    }
    let overwrite = a.flag("overwrite")?.unwrap_or(false);
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    s.save_to(&proj, overwrite)?;
    let o = crate::OutputOptions {
        formats: a
            .texts("formats")?
            .iter()
            .map(|f| f.trim_start_matches('.').to_lowercase())
            .collect(),
        worksheet: a.flag("worksheet")?.unwrap_or(false),
        approval: a.flag("approval")?.unwrap_or(false),
        colorways: a.flag("colorways")?.unwrap_or(false),
        films: a.flag("films")?.unwrap_or(false),
        picture: a.flag("picture")?.unwrap_or(false),
        svg: false,
        paper: emb_render::page::Paper::default(),
        fabric: None,
        barcode: emb_render::barcode::BarcodeKind::None,
        stone_template: false,
        stone_clearance_mm: 0.3,
        stone_files: Default::default(),
        pattern: a.flag("pattern")?.unwrap_or(false),
        flat_picture: false,
        picture_dpi: crate::DEFAULT_DPI,
        clear_picture: false,
        sewout_gif: false,
        replace: false,
    };
    let (files, _) = crate::output(&proj, &folder, None, &o)?;
    let mut files: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
    if !files.contains(&proj.display().to_string()) {
        files.insert(0, proj.display().to_string());
    }
    let exts: std::collections::BTreeSet<&str> = files.iter().filter_map(|f| Some(f.rsplit_once('.')?.1)).collect();
    let catalog = MachineCatalog::builtin();
    let profile = s.design().machine.as_deref().and_then(|m| catalog.get(m));
    let warnings: Vec<String> = crate::hooping_files(s.design(), None)?
        .into_iter()
        .flat_map(|h| h.warnings)
        .chain(
            exts.into_iter()
                .flat_map(|e| emb_formats::file_notes(e, s.design(), profile)),
        )
        .collect();
    s.doc.mark_saved();
    s.note_file(&proj);
    s.path = Some(proj);
    let mut v = json!({"files": files});
    if !warnings.is_empty() {
        v["warnings"] = json!(warnings);
    }
    out(v)
}

fn test_swatches(s: &mut Session, a: &Args) -> Result<Out, String> {
    let ids = objects_of(s, a)?;
    let name = a.need_text("setting")?;
    let setting = crate::swatch_setting_named(name)
        .ok_or_else(|| format!("no swatch setting {name:?} (list_catalog settings)"))?;
    let copies = a
        .number("copies")?
        .map_or(emb_letter::swatch::DEFAULT_COPIES, |c| c.max(0.0) as usize);
    let made = crate::swatch_design(s.design(), &ids, setting, a.number("from")?, a.number("to")?, copies)?;
    let path = PathBuf::from(a.need_text("path")?);
    if s.path.as_ref().is_some_and(|p| real_path(p) == real_path(&path)) {
        return Err(format!(
            "{} is the file of this session: give the swatches another file",
            path.display()
        ));
    }
    s.may_write(&path, a.flag("overwrite")?.unwrap_or(false))?;
    project::save(&made.design, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    s.note_file(&path);
    let mut v = json!({
        "file": path.display().to_string(),
        "values": made.values.iter().map(|v| round(*v)).collect::<Vec<_>>(),
        "grid": [made.columns, made.rows],
        "size_mm": [round(made.size.0), round(made.size.1)],
        "fits_the_hoop": made.fits,
    });
    if !made.fits {
        v["warning"] = json!(
            "The swatches do not fit the field of the hoop: use fewer copies, a smaller object, or a larger hoop."
        );
    }
    out(v)
}

fn quicker_to_sew(s: &mut Session, a: &Args) -> Result<Out, String> {
    use emb_model::quicker::{QuickerToSew, apply};
    let standard = QuickerToSew::STANDARD;
    let q = QuickerToSew {
        merge_threads: Some(
            a.number("merge_threads")?
                .or(standard.merge_threads)
                .unwrap_or(0.0)
                .max(0.0),
        ),
        small_details_mm: a
            .number("small_details_mm")?
            .or(standard.small_details_mm)
            .filter(|v| *v > 0.0),
        fewer_color_changes: a.flag("fewer_color_changes")?.unwrap_or(standard.fewer_color_changes),
        gap_mm: Some(
            a.number("gap_mm")?
                .or(standard.gap_mm)
                .unwrap_or(3.0)
                .clamp(0.0, emb_model::quicker::MAX_TRIM_GAP_MM),
        ),
    };
    let before = s.numbers();
    // How much each thread sews: the thread that sews more stays.
    let d = s.design().clone();
    let p = s.plan();
    let mut sews: std::collections::HashMap<emb_model::ThreadId, usize> = Default::default();
    let mut block = 0;
    for r in &p.stitches.records {
        block += usize::from(r.kind == emb_model::StitchKind::ColorChange);
        if let Some(t) = p.stitches.threads.get(block) {
            *sews.entry(t.id).or_default() += 1;
        }
    }
    let sews_of = |t| sews.get(&t).copied().unwrap_or(0);
    let mut after_design = d.clone();
    let report = apply(&mut after_design, &q, &sews_of);
    let after = numbers(&after_design);
    let changes = !after_design.same_content(&d);
    let dry = a.flag("dry_run")?.unwrap_or(false);
    if !dry && changes {
        s.change("Quicker to Sew", |d| {
            apply(d, &q, &sews_of);
        })?;
    }
    out(json!({
        "before": before,
        "after": after,
        "merged_threads": report.merged.iter().map(|(gone, stays)| json!({"gone": gone.0, "now": stays.0})).collect::<Vec<_>>(),
        "removed_objects": report.removed.iter().map(|o| o.0).collect::<Vec<_>>(),
        "trim_distance_mm": {"before": d.trim_gap_mm, "after": after_design.trim_gap_mm},
        "changed": !dry && changes,
        "would_change": dry && changes,
    }))
}

fn check_machine_file(_: &mut Session, a: &Args) -> Result<Out, String> {
    let input = read_input(Path::new(a.need_text("path")?))?;
    let st = crate::file_stitches(&input)?;
    let opts = crate::file_check_options(&input, a.text("machine")?)?;
    let c = emb_art::file_check::check(&st, &opts);
    let counts: Map<String, Value> = emb_art::file_check::Fault::ALL
        .iter()
        .map(|f| (f.key().to_string(), json!(c.count(*f))))
        .collect();
    let needle = st
        .records
        .iter()
        .filter(|r| r.kind == emb_model::StitchKind::Stitch)
        .map(|r| r.pos);
    let mut v = json!({
        "faults": counts,
        "report": crate::check_report(&c),
        "box_mm": BBox::from_points(needle.clone()).map(box_value),
        "stitches": st.stitch_count(),
        "colors": st.color_count(),
        "trims": st.trim_count(),
        "threads": st.threads.iter().map(|t| json!({"color": t.color.to_hex(), "name": t.name})).collect::<Vec<_>>(),
    });
    if let Some(id) = a.text("hoop")? {
        let h = HoopCatalog::builtin()
            .get(id)
            .cloned()
            .ok_or_else(|| format!("no hoop {id:?} (list_catalog hoops)"))?;
        v["fits_hoop"] = json!(fits_centered(needle, &h));
    }
    out(v)
}

/// Returns `true` if the needle points fit the field of the hoop `h` when
/// the middle of their box is at the middle of the hoop, as the machine
/// puts a design. The origin of a machine file is not always its middle:
/// it can be the first stitch or a corner (the audit of 2026-11-26).
fn fits_centered(needle: impl Iterator<Item = Point> + Clone, h: &emb_model::HoopPreset) -> bool {
    BBox::from_points(needle.clone()).is_some_and(|b| {
        let c = b.center();
        needle.into_iter().all(|p| h.contains(p - c, 0.0))
    })
}

fn fix_machine_file(_: &mut Session, a: &Args) -> Result<Out, String> {
    let input = read_input(Path::new(a.need_text("path")?))?;
    let st = crate::file_stitches(&input)?;
    let machine = a.text("machine")?;
    let opts = crate::file_check_options(&input, machine)?;
    let fixes = a.texts("fixes")?;
    let which = if fixes.is_empty() {
        emb_art::file_check::Fixes::ALL
    } else {
        crate::parse_fixes(&fixes.join(","))?
    };
    let (fixed, n) = emb_art::file_check::fix(&st, &opts, which);
    let out_path = a.need_text("out")?;
    crate::write_output_for(&input, &fixed, Path::new(out_path), machine)?;
    let mut v = json!({
        "file": out_path,
        "joined": n.joined,
        "removed": n.removed,
        "split": n.split,
        "trimmed": n.trimmed,
        "locked": n.locked,
    });
    let notes = crate::notes_for(&input, Path::new(out_path), machine);
    if !notes.is_empty() {
        v["warnings"] = json!(notes);
    }
    out(v)
}

fn show(s: &mut Session, _: &Args) -> Result<Out, String> {
    let path = match (&s.path, &s.shown) {
        (Some(p), _) => {
            let p = p.clone();
            s.save_to(&p, false)?;
            s.doc.mark_saved();
            p
        }
        // A design with no file: a file of this session in the temp folder
        // (a clean name, so it stays in the folder). The design stays not
        // saved: save_design writes it where the agent says.
        (None, shown) => {
            let p = match shown {
                Some(p) => p.clone(),
                None => {
                    let dir = std::env::temp_dir().join("ShokujoDX agent");
                    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                    // Each design of the session has its own file.
                    let name = file_name_of(&s.design().name);
                    let id = std::process::id();
                    (1..)
                        .map(|n| match n {
                            1 => format!("{name} {id}"),
                            n => format!("{name} {id}-{n}"),
                        })
                        .map(|n| dir.join(format!("{n}.{}", project::FILE_EXTENSION)))
                        .find(|p| !p.exists())
                        .unwrap_or_default()
                }
            };
            s.save_to(&p, false)?;
            s.shown = Some(p.clone());
            p
        }
    };
    let program = program()?;
    // The program gives the file to the program that runs (its inbox, P22
    // Milestone 8), else it opens a window. Its output is not this output.
    start_program(&program, &std::path::absolute(&path).unwrap_or_else(|_| path.clone()))
        .map_err(|e| format!("{}: {e}", program.display()))?;
    out(json!({"shown": path.display().to_string()}))
}

/// Starts `program` with the file `file`, and reads its end on a thread (so
/// it leaves no process entry behind).
#[cfg(not(windows))]
fn start_program(program: &Path, file: &Path) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let mut child = Command::new(program)
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Starts `program` with the file `file` through the shell of Windows
/// (PowerShell `Start-Process`). A process that `Command` starts gets each
/// handle of this process that a child can take, also the pipes of the
/// client: the client then sees no end of the output of the server until
/// the program closes (the audit of 2026-11-26 measured it: 15 s for a
/// program that ran 15 s). The shell starts the program with none of them
/// (0.2 s). The paths go in environment variables, so no text of a path is
/// read as a command.
#[cfg(windows)]
fn start_program(program: &Path, file: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    /// No console window for PowerShell.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let shell = std::env::var_os("SystemRoot").map_or_else(
        || PathBuf::from("powershell.exe"),
        |r| PathBuf::from(r).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    );
    let mut child = Command::new(shell)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Start-Process -FilePath $env:SHOKUJODX_SHOW_PROGRAM -ArgumentList $env:SHOKUJODX_SHOW_ARGUMENT -ErrorAction Stop",
        ])
        .env("SHOKUJODX_SHOW_PROGRAM", program)
        .env("SHOKUJODX_SHOW_ARGUMENT", format!("\"{}\"", file.display()))
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // PowerShell stops when the program has started: a program that does
    // not start is an error of the tool. A shell that is slow goes on alone.
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(10) {
        match child.try_wait()? {
            Some(s) if s.success() => return Ok(()),
            Some(s) => return Err(std::io::Error::other(format!("the program did not start ({s})"))),
            None => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// A name for a file from the name of a design: letters, digits, spaces,
/// `-` and `_` (other characters become `_`); "design" for a name with
/// none of them.
fn file_name_of(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.trim().is_empty() {
        "design".to_string()
    } else {
        clean
    }
}

/// The program ShokujoDX: `SHOKUJODX_PROGRAM`, else next to `emb-cli`.
fn program() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("SHOKUJODX_PROGRAM") {
        return Ok(PathBuf::from(p));
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("no folder of emb-cli")?;
    let names: &[&str] = if cfg!(windows) {
        &["ShokujoDX.exe", "emb-app.exe"]
    } else {
        &["ShokujoDX", "shokujodx", "emb-app"]
    };
    names
        .iter()
        .map(|n| dir.join(n))
        .find(|p| p.is_file())
        .ok_or_else(|| format!("ShokujoDX is not next to emb-cli ({})", dir.display()))
}

fn list_catalog(_: &mut Session, a: &Args) -> Result<Out, String> {
    let what = a.need_text("what")?.to_lowercase();
    let list: Vec<Value> = match what.as_str() {
        "fonts" => font_list().clone(),
        "machines" => MachineCatalog::builtin()
            .machines
            .iter()
            .map(|m| {
                json!({
                    "id": m.id,
                    "name": m.name,
                    "brand": m.brand,
                    "formats": m.formats,
                    "default_format": m.default_format,
                    "hoops": m.hoops,
                })
            })
            .collect(),
        "hoops" => HoopCatalog::builtin()
            .hoops
            .iter()
            .map(|h| json!({"id": h.id, "name": h.name, "width": h.width_mm, "height": h.height_mm}))
            .collect(),
        "fabrics" => emb_model::FabricCatalog::builtin()
            .fabrics
            .iter()
            .map(|f| json!({"id": f.id, "name": f.name, "description": f.description, "topping": f.topping}))
            .collect(),
        "settings" => emb_letter::swatch::SwatchSetting::ALL
            .iter()
            .map(|s| json!(s.name().to_lowercase()))
            .collect(),
        other => {
            return Err(format!(
                "`what` is fonts, machines, hoops, fabrics or settings, not {other:?}"
            ));
        }
    };
    let mut m = Map::new();
    m.insert(what, Value::Array(list));
    out(Value::Object(m))
}

// --- Helpers -------------------------------------------------------------

/// The bundled embroidery fonts: name, kind, size range and score (read
/// one time).
fn font_list() -> &'static Vec<Value> {
    static LIST: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        emb_letter::bundled::EMBROIDERY
            .iter()
            .map(|(name, _)| {
                let font = emb_letter::bundled::embroidery(name);
                let fill = emb_letter::bundled::is_fill(name);
                json!({
                    "name": name,
                    "kind": if fill { "fill letters" } else { "satin columns" },
                    "sizes_mm": font.map(|f| [round(f.min_height_mm), round(f.max_height_mm)]),
                    "score": emb_letter::bundled::quality(name).map(|q| q.score),
                })
            })
            .collect()
    })
}

/// The hoop of the design (none for an open field).
fn hoop_of(d: &Design) -> Option<emb_model::HoopPreset> {
    match &d.hoop.selection {
        HoopSelection::Preset { id } => HoopCatalog::builtin().get(id).cloned(),
        HoopSelection::OpenField => None,
    }
}

/// The objects with stitches outside the field of the hoop `h`, and the
/// first such stitch of each (design coordinates).
fn outside_hoop(d: &Design, h: &emb_model::HoopPreset, p: &emb_stitch::StitchPlan) -> Vec<(ObjectId, Point)> {
    let back = d.from_hoop_transform();
    // (An object with another one inside it has two spans or more.)
    let mut seen = std::collections::HashSet::new();
    p.spans
        .iter()
        .filter_map(|span| {
            p.stitches.records[span.records.clone()]
                .iter()
                .filter(|r| r.kind == emb_model::StitchKind::Stitch)
                .find(|r| !h.contains(r.pos, 0.0))
                .map(|r| (span.object, back.apply(r.pos)))
        })
        .filter(|(id, _)| seen.insert(*id))
        .collect()
}

/// The shape of the object is in the field of the hoop (`None`: no hoop).
/// The stitches can go out a little more (pull compensation):
/// check_design checks them.
fn shape_fits_hoop(d: &Design, id: ObjectId) -> Option<bool> {
    let h = hoop_of(d)?;
    let o = d.object(id)?;
    let t = d.output_transform();
    if matches!(o.kind, ObjectKind::CrossStitch(_) | ObjectKind::Bling(_)) {
        let b = o.kind.control_bbox()?;
        let corners = [b.min, b.max, Point::new(b.min.x, b.max.y), Point::new(b.max.x, b.min.y)];
        return Some(corners.iter().all(|p| h.contains(t.apply(*p), 0.0)));
    }
    Some(
        o.kind
            .paths()
            .flat_map(|p| p.flatten(0.05))
            .all(|l| l.points.iter().all(|p| h.contains(t.apply(*p), 0.0))),
    )
}

/// Puts `patch` in `into`: an object goes into the object that is there
/// (a group of settings keeps the settings that the patch does not name),
/// except when the patch changes its kind (`mode` or `type`); other values
/// take the place of the value that is there.
fn merge_value(into: &mut Value, patch: Value) {
    match (into, patch) {
        (Value::Object(old), Value::Object(new))
            if ["mode", "type"]
                .iter()
                .all(|tag| new.get(*tag).is_none_or(|t| old.get(*tag) == Some(t))) =>
        {
            for (k, v) in new {
                merge_value(old.entry(k).or_insert(Value::Null), v);
            }
        }
        (slot, v) => *slot = v,
    }
}

/// The box of the shapes of `ids` (the curves, not their control points).
fn boxes(d: &Design, ids: &[ObjectId]) -> Option<BBox> {
    ids.iter()
        .filter_map(|id| d.object(*id))
        .filter_map(|o| kind_box(&o.kind))
        .reduce(BBox::union)
}

fn box_value(b: BBox) -> Value {
    json!({"x": round(b.min.x), "y": round(b.min.y), "width": round(b.width()), "height": round(b.height())})
}

/// Moves, scales or rotates `ids` by `t` as one undo step.
fn transform(s: &mut Session, label: &str, ids: &[ObjectId], t: Transform) -> Result<Out, String> {
    // No undo step for a move of 0 (or a scale of 1).
    if t != Transform::IDENTITY {
        s.change(label, |d| d.transform_objects(ids, &t))?;
    }
    let b = boxes(s.design(), ids);
    out(json!({
        "objects": ids.iter().map(|i| i.0).collect::<Vec<_>>(),
        "box_mm": b.map(box_value),
    }))
}

/// `t` about the middle of the box of `ids`.
fn about_middle(d: &Design, ids: &[ObjectId], t: Transform) -> Result<Transform, String> {
    let c = boxes(d, ids).ok_or("the objects have no size")?.center();
    Ok(Transform::translate(-c.x, -c.y)
        .then(t)
        .then(Transform::translate(c.x, c.y)))
}

/// The thread of the color, or the first thread (a new one if the design
/// has none).
fn thread_of(d: &mut Design, color: Option<Rgb>) -> emb_model::ThreadId {
    match (color, d.threads.first()) {
        (Some(c), _) => d.thread_for_color(c),
        (None, Some(t)) => t.id,
        (None, None) => d.thread_for_color(Rgb(0x1f, 0x4e, 0x9e)),
    }
}

/// The stitch numbers of a design.
fn numbers(d: &Design) -> Value {
    numbers_of(&plan(d, &plan_options(d, None).unwrap_or_default()))
}

/// The stitch numbers of the plan `p`.
fn numbers_of(p: &emb_stitch::StitchPlan) -> Value {
    let shown = emb_stitch::shown_travel::shown_travel(p);
    json!({
        "stitches": p.stitches.stitch_count(),
        "colors": p.stitches.color_count(),
        "trims": p.stitches.trim_count(),
        "travel_on_stitches_mm": round(shown.on_stitches_mm()),
        "warnings": p.warnings.len(),
    })
}

/// One object for a reply.
fn object_value(d: &Design, id: ObjectId) -> Value {
    let Some(o) = d.object(id) else { return Value::Null };
    let b = boxes(d, &[id]);
    json!({
        "id": id.0,
        "kind": o.type_name(),
        "thread": o.thread.0,
        "box_mm": b.map(box_value),
        "fits_hoop": shape_fits_hoop(d, id),
        "settings": shown_settings(&o.kind),
    })
}

/// The settings of lettering that the layout makes (not for the agent).
const LAID_OUT: [&str; 9] = [
    "letters",
    "edits",
    "part_threads",
    "piece",
    "placement",
    "envelope_box",
    "range_mm",
    "shapes",
    "lines",
];

/// The settings of lettering that its file leaves out while they are at
/// their start (P27). A probe in [`is_setting`] does not find them all: some
/// are words, some have parts that must be there.
const LEFT_OUT: [&str; 8] = [
    "width_percent",
    "slant_deg",
    "spacing_table",
    "fit",
    "upright",
    "line_order",
    "flourish",
    "applique",
];

/// All the settings of `kind` (of lettering also what the layout makes).
fn all_settings(kind: &ObjectKind) -> Option<Value> {
    let v = match kind {
        ObjectKind::Running { params, .. } => serde_json::to_value(params),
        ObjectKind::Satin { params, .. } => serde_json::to_value(params),
        ObjectKind::Fill { params, .. } => serde_json::to_value(params),
        ObjectKind::Applique { params, .. } => serde_json::to_value(params),
        ObjectKind::Vector { style, .. } => serde_json::to_value(style),
        ObjectKind::Lettering(l) => serde_json::to_value(l),
        _ => return None,
    };
    v.ok()
}

/// The settings that the agent sees and changes.
fn shown_settings(kind: &ObjectKind) -> Value {
    let Some(mut v) = all_settings(kind) else {
        return Value::Null;
    };
    if let (ObjectKind::Lettering(l), Some(m)) = (kind, v.as_object_mut()) {
        for k in LAID_OUT {
            m.remove(k);
        }
        // Lettering from shapes has no text and no font (ADR 0182).
        if l.from_shapes() {
            m.remove("text");
            m.remove("font");
        }
    }
    v
}

/// Puts the settings `v` (all of them) in `kind`.
fn put_settings(kind: &mut ObjectKind, v: Value) -> Result<(), String> {
    let e = |e: serde_json::Error| e.to_string();
    match kind {
        ObjectKind::Running { params, .. } => *params = serde_json::from_value(v).map_err(e)?,
        ObjectKind::Satin { params, .. } => *params = serde_json::from_value(v).map_err(e)?,
        ObjectKind::Fill { params, .. } => *params = serde_json::from_value(v).map_err(e)?,
        ObjectKind::Applique { params, .. } => *params = serde_json::from_value(v).map_err(e)?,
        ObjectKind::Vector { style, .. } => *style = serde_json::from_value(v).map_err(e)?,
        ObjectKind::Lettering(l) => **l = serde_json::from_value(v).map_err(e)?,
        _ => return Err("this object has no settings that the tools change".into()),
    }
    Ok(())
}

/// `key` is a setting of `kind`: it is in its settings, or a value makes
/// it so (a setting at its default value is not written), or it cannot have
/// a value of another kind (a group of settings, as `cord`: `{}` is its
/// default value).
fn is_setting(kind: &ObjectKind, key: &str) -> bool {
    let Some(Value::Object(all)) = all_settings(kind) else {
        return false;
    };
    if all.contains_key(key) || (matches!(kind, ObjectKind::Lettering(_)) && LEFT_OUT.contains(&key)) {
        return true;
    }
    [
        json!(1.0),
        json!(1),
        json!(true),
        json!("x"),
        json!({}),
        json!([1.0, 1.0]),
    ]
    .into_iter()
    .any(|probe| {
        let mut m = all.clone();
        m.insert(key.into(), probe);
        let mut k = kind.clone();
        put_settings(&mut k, Value::Object(m)).is_err() || all_settings(&k).is_some_and(|v| v.get(key).is_some())
    })
}

/// The most that the panel gives for a jagged edge, mm.
const MAX_JAGGED_MM: f64 = 5.0;

/// Why the settings `named` of `kind` cannot sew as they are: a value out
/// of its range, or a setting that the fill type does not use. (The program
/// itself sews the nearest value.)
fn wrong_setting(kind: &ObjectKind, named: &[String]) -> Option<String> {
    use emb_model::{Cord, HandLook, PatternLayout};
    let has = |k: &str| named.iter().any(|n| n == k);
    let (hand, jagged) = match kind {
        ObjectKind::Running { params, .. } => {
            if has("cord") && *params.cord != params.cord.sound() {
                return Some(format!(
                    "`cord` is out of range: width_mm is {} to {} mm, hold_spacing_mm is {} to {} mm, and name has at most {} characters",
                    Cord::WIDTHS_MM.start(),
                    Cord::WIDTHS_MM.end(),
                    Cord::HOLD_SPACINGS_MM.start(),
                    Cord::HOLD_SPACINGS_MM.end(),
                    Cord::MAX_NAME
                ));
            }
            (&params.hand_look, None)
        }
        ObjectKind::Satin { params, .. } => (&params.hand_look, params.jagged_b_mm),
        ObjectKind::Fill { params, .. } => {
            if has("even_density") && params.even_density && !params.pattern.has_even_density() {
                return Some(
                    "`even_density` is for the fill types contour, radial, guided and florentine: this fill type has no use for it"
                        .into(),
                );
            }
            let l = &params.layout;
            let real = l.turn_deg.is_finite() && (0.0..=PatternLayout::MAX_HOLE_MM).contains(&l.hole_mm);
            if has("layout") && !(real && PatternLayout::SIZES.contains(&l.size_percent)) {
                return Some(format!(
                    "`layout` is out of range: size_percent is {} to {}, and hole_mm is 0 to {} mm",
                    PatternLayout::SIZES.start(),
                    PatternLayout::SIZES.end(),
                    PatternLayout::MAX_HOLE_MM
                ));
            }
            (&params.hand_look, params.jagged_b_mm)
        }
        _ => return None,
    };
    if has("hand_look") && **hand != hand.sound() {
        return Some(format!(
            "`hand_look` is out of range: along_mm and across_mm are 0 to {} mm, thick_percent is 0 to 100, and look is 0 to {}",
            HandLook::MAX_MM,
            HandLook::MAX_LOOK
        ));
    }
    if has("jagged_b_mm") && jagged.is_some_and(|v| !(0.0..=MAX_JAGGED_MM).contains(&v)) {
        return Some(format!("`jagged_b_mm` is out of range: it is 0 to {MAX_JAGGED_MM} mm"));
    }
    None
}

/// `kind` with the settings of `patch`; lettering is laid out again.
fn with_settings(kind: &ObjectKind, patch: &Map<String, Value>) -> Result<ObjectKind, String> {
    let Some(Value::Object(mut all)) = all_settings(kind) else {
        return Err(format!("a {} has no settings that the tools change", kind.type_name()));
    };
    let lettering = matches!(kind, ObjectKind::Lettering(_));
    // Lettering from shapes has no text and no font (ADR 0182).
    if let ObjectKind::Lettering(l) = kind
        && l.from_shapes()
        && let Some(k) = ["text", "font"].into_iter().find(|k| patch.contains_key(*k))
    {
        return Err(format!(
            "lettering from shapes has no `{k}`: its letters are the shapes of a logo"
        ));
    }
    // The font of lettering by its name, as add_lettering takes it.
    let mut patch = patch.clone();
    if lettering && let Some(Value::String(name)) = patch.get("font").cloned() {
        let font = emb_letter::bundled::embroidery(&name)
            .ok_or_else(|| format!("no bundled embroidery font {name:?} (list_catalog fonts)"))?;
        let font = serde_json::to_value(emb_letter::LetterSource::font_ref(&font)).map_err(|e| e.to_string())?;
        patch.insert("font".into(), font);
    }
    let unknown: Vec<&str> = patch
        .keys()
        .map(String::as_str)
        .filter(|k| (lettering && LAID_OUT.contains(k)) || !is_setting(kind, k))
        .collect();
    if !unknown.is_empty() {
        let shown = shown_settings(kind);
        let names: Vec<&str> = shown
            .as_object()
            .map(|m| m.keys().map(String::as_str).collect())
            .unwrap_or_default();
        return Err(format!(
            "`{}` is not a setting of a {}. Its settings: {}.",
            unknown.join("`, `"),
            kind.type_name(),
            names.join(", ")
        ));
    }
    // The changes and the threads of single letters stay with their letters.
    if let (ObjectKind::Lettering(l), Some(Value::String(text))) = (kind, patch.get("text")) {
        let mut l = l.clone();
        l.retarget_edits(text);
        let edits = serde_json::to_value(&l.edits).map_err(|e| e.to_string())?;
        all.insert("edits".into(), edits);
    }
    let named: Vec<String> = patch.keys().cloned().collect();
    for (k, v) in patch {
        merge_value(all.entry(k).or_insert(Value::Null), v);
    }
    let mut new = kind.clone();
    put_settings(&mut new, Value::Object(all)).map_err(|e| format!("these settings do not fit: {e}"))?;
    if let Some(why) = wrong_setting(&new, &named) {
        return Err(why);
    }
    if let ObjectKind::Lettering(l) = &mut new {
        if emb_letter::relayout_shapes(l) {
            return Ok(new);
        }
        if l.text.chars().count() > MAX_TEXT_CHARS {
            return Err(format!("`text` has more than {MAX_TEXT_CHARS} characters"));
        }
        let font = emb_letter::bundled::embroidery(&l.font.family).ok_or_else(|| {
            format!(
                "the font {:?} is not a bundled embroidery font: the tools lay out only those",
                l.font.family
            )
        })?;
        emb_letter::relayout(l, &font);
    }
    Ok(new)
}

/// The kinds of the SVG path text `d` (in mm): vector shapes. The SVG
/// reader of the program reads the path (all the commands of SVG); a
/// viewBox of mm keeps the coordinates, and they are rounded to 0.1 µm (the
/// reader keeps them in 32-bit numbers).
fn svg_kinds(d: &str) -> Result<Vec<ObjectKind>, String> {
    if d.contains(['"', '<', '>', '&']) {
        return Err("the path text has characters that SVG path data does not have".into());
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1000mm" height="1000mm" viewBox="0 0 1000 1000"><path d="{d}" fill="none" stroke="black"/></svg>"#
    );
    let import =
        emb_formats::artwork::import_artwork("svg", svg.as_bytes(), true).map_err(|e| format!("the path text: {e}"))?;
    let mut kinds: Vec<ObjectKind> = import.objects.into_iter().map(|o| o.kind).collect();
    if kinds.is_empty() {
        return Err("the path text gives no shape".into());
    }
    for k in &mut kinds {
        for p in k.paths_mut() {
            *p = rounded(p);
        }
    }
    Ok(kinds)
}

/// The path of the SVG path text `d`, in mm.
fn svg_outline(d: &str) -> Result<Outline, String> {
    let kinds = svg_kinds(d)?;
    Ok(Outline {
        cmds: kinds
            .iter()
            .flat_map(|k| k.paths().flat_map(|p| p.cmds.clone()))
            .collect(),
    })
}

fn rounded(p: &Outline) -> Outline {
    let r = |q: Point| Point::new((q.x * 1e4).round() / 1e4, (q.y * 1e4).round() / 1e4);
    Outline {
        cmds: p
            .cmds
            .iter()
            .map(|c| match *c {
                PathCmd::MoveTo(a) => PathCmd::MoveTo(r(a)),
                PathCmd::LineTo(a) => PathCmd::LineTo(r(a)),
                PathCmd::CubicTo(a, b, e) => PathCmd::CubicTo(r(a), r(b), r(e)),
                PathCmd::Close => PathCmd::Close,
            })
            .collect(),
    }
}

/// The parts of a path (each starts at a move), each closed.
fn subpaths(p: &Outline) -> Vec<Outline> {
    let mut out: Vec<Outline> = Vec::new();
    for c in &p.cmds {
        match c {
            PathCmd::MoveTo(_) => out.push(Outline { cmds: vec![*c] }),
            _ => match out.last_mut() {
                Some(o) => o.cmds.push(*c),
                None => out.push(Outline { cmds: vec![*c] }),
            },
        }
    }
    for o in &mut out {
        if !matches!(o.cmds.last(), Some(PathCmd::Close)) {
            o.cmds.push(PathCmd::Close);
        }
    }
    out.retain(|o| o.cmds.len() > 2);
    out
}

/// The box of the shapes of `k`: the curves, not their control points.
fn kind_box(k: &ObjectKind) -> Option<BBox> {
    if matches!(k, ObjectKind::CrossStitch(_) | ObjectKind::Bling(_)) {
        return k.control_bbox();
    }
    k.paths()
        .flat_map(|p| p.flatten(0.01))
        .filter_map(|l| BBox::from_points(l.points))
        .reduce(BBox::union)
        .or_else(|| k.control_bbox())
}

fn parse_color(s: &str) -> Result<Rgb, String> {
    let h = s.trim();
    Rgb::from_hex(&format!("#{}", h.strip_prefix('#').unwrap_or(h)))
        .ok_or_else(|| format!("{s:?} is not a color: use #rrggbb"))
}

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// `bytes` in base64 (for the pictures of the replies).
fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_is_the_standard_one() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    /// make_letters_again (ADR 0215, 0216): lettering from shapes with a
    /// letter that an older version made (no columns) gets its columns
    /// again, in one undo step.
    #[test]
    fn letters_of_an_older_version_are_made_again() {
        let mut s = Session::new();
        let call = |s: &mut Session, name: &str, args: Value| -> Value {
            let m =
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
            let reply = s.handle(&m).unwrap();
            assert_eq!(reply["result"]["isError"], false, "{reply}");
            reply["result"]["structuredContent"].clone()
        };
        let ids: Vec<Value> = [
            "M -14 36 L -10 36 L -10 46 L -4 46 L -4 50 L -14 50 Z",
            "M -2 36 L 10 36 L 10 40 L 6 40 L 6 50 L 2 50 L 2 40 L -2 40 Z",
        ]
        .into_iter()
        .map(|path| call(&mut s, "add_shape", json!({"svg_path": path, "stitch": "fill"}))["added"].clone())
        .collect();
        let made = call(&mut s, "lettering_from_shapes", json!({"ids": ids}));
        let id = ObjectId(made["made"][0].as_u64().unwrap());
        s.doc.edit("older", |d| {
            let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind else {
                panic!()
            };
            let first = &mut l.shapes.as_mut().unwrap().letters[0];
            assert!(!first.columns.is_empty());
            first.columns.clear();
            first.routed = false;
            first.columns_cover = false;
            emb_letter::relayout_shapes(l);
        });
        let steps = s.doc.undo_len();
        let again = call(&mut s, "make_letters_again", json!({"ids": [id.0]}));
        assert_eq!(again["changed_letters"], 1, "{again}");
        assert_eq!(again["order_changed"], false, "{again}");
        assert_eq!(again["changed"], true, "{again}");
        assert_eq!(s.doc.undo_len(), steps + 1);
        // As Japanese text (ADR 0218): the lettering keeps the choice, and
        // made again with no choice it stays.
        let japanese = |s: &Session| match &s.doc.design().object(id).unwrap().kind {
            ObjectKind::Lettering(l) => l.shapes.as_ref().unwrap().japanese,
            _ => unreachable!(),
        };
        let again = call(&mut s, "make_letters_again", json!({"ids": [id.0], "japanese": true}));
        assert_eq!(again["changed"], true, "{again}");
        assert!(japanese(&s));
        let again = call(&mut s, "make_letters_again", json!({"ids": [id.0]}));
        assert_eq!(again["changed"], false, "{again}");
        assert!(japanese(&s));
        assert_eq!(s.doc.undo_len(), steps + 2);
    }

    /// The path text keeps its coordinates, also below 0.
    #[test]
    fn svg_path_text_keeps_its_millimetres() {
        let o = svg_outline("M -5 -3 L 25 -3 L 25 7 Z").unwrap();
        let b = o.control_bbox().unwrap();
        assert_eq!((b.min.x, b.min.y, b.max.x, b.max.y), (-5.0, -3.0, 25.0, 7.0));
        let circle = svg_outline("M -30 0 A 30 30 0 1 0 30 0 A 30 30 0 1 0 -30 0 Z").unwrap();
        let b = circle.control_bbox().unwrap();
        assert!((b.width() - 60.0).abs() < 0.01 && b.center().x.abs() < 0.01, "{b:?}");
        assert!(svg_outline("M 0 0 L 10 0\" onload=\"x").is_err());
    }

    /// A group of settings keeps the settings that a change does not name;
    /// a change of its kind takes its place.
    #[test]
    fn settings_go_into_their_groups() {
        let mut v = json!({"satin": {"spacing_mm": 0.4, "split_mm": 7.0, "underlay": {"mode": "auto"}}});
        merge_value(
            &mut v,
            json!({"satin": {"spacing_mm": 0.5, "underlay": {"mode": "none"}}}),
        );
        assert_eq!(
            v,
            json!({"satin": {"spacing_mm": 0.5, "split_mm": 7.0, "underlay": {"mode": "none"}}})
        );
        let mut v = json!({"underlay": {"mode": "custom", "layers": [{"type": "center_walk"}]}});
        merge_value(&mut v, json!({"underlay": {"mode": "light"}}));
        assert_eq!(v, json!({"underlay": {"mode": "light"}}));
    }

    /// Lines that are not messages get an error, and the session goes on:
    /// bytes that are not UTF-8, JSON that is not an object, a byte order
    /// mark (the audit of 2026-11-26: a line that was not UTF-8 stopped the
    /// server, and its design was lost).
    #[test]
    fn lines_that_are_not_messages_do_not_stop_the_server() {
        let mut input = Vec::new();
        input.extend_from_slice(b"\xff\xfe\n5\nnull\n");
        input.extend_from_slice("\u{feff}{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n".as_bytes());
        input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n");
        let mut out = Vec::new();
        serve(std::io::Cursor::new(input), &mut out).unwrap();
        let replies: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let codes: Vec<Value> = replies.iter().map(|r| r["error"]["code"].clone()).collect();
        assert_eq!(
            codes,
            [json!(-32700), json!(-32600), json!(-32600), Value::Null, Value::Null]
        );
        assert_eq!(
            (replies[3]["id"].clone(), replies[4]["id"].clone()),
            (json!(1), json!(2))
        );
    }

    /// A text of lettering longer than `MAX_TEXT_CHARS` is refused, as a new
    /// object and as a setting.
    #[test]
    fn functions_at_stitches() {
        let mut s = Session::new();
        let mut call = |name: &str, args: Value| {
            let m = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": args}});
            s.handle(&m).unwrap()["result"].clone()
        };
        let r = call(
            "add_shape",
            json!({"svg_path": "M -15 -10 H 15 V 10 H -15 Z", "stitch": "fill", "color": "#cc0000"}),
        );
        assert_eq!(r["isError"], false, "{r}");
        let id = r["structuredContent"]["added"].clone();
        let list = json!([
            {"at": [0, 0], "kind": "stop", "note": "Foam"},
            {"at": [5, 5], "kind": "color", "color": "#0000cc"},
        ]);
        let r = call("set_functions", json!({"id": id, "functions": list}));
        assert_eq!(r["isError"], false, "{r}");
        assert_eq!(r["structuredContent"]["functions_that_sew"], 2, "{r}");
        assert_eq!(r["structuredContent"]["colors"], 2, "{r}");
        let r = call("list_objects", json!({}));
        let shown = &r["structuredContent"]["objects"][0]["functions_at_stitches"];
        assert_eq!(shown[0]["note"], "Foam", "{r}");
        for bad in [
            json!([{"at": [0, 0], "kind": "dance"}]),
            json!([{"kind": "trim"}]),
            json!([3]),
        ] {
            let r = call("set_functions", json!({"id": id, "functions": bad}));
            assert_eq!(r["isError"], true, "{r}");
        }
        assert_eq!(
            call("set_functions", json!({"id": 99, "functions": []}))["isError"],
            true
        );
    }

    /// ADR 0297: an agent reads and sets the threads of letters, with the
    /// checks of the window.
    #[test]
    fn threads_of_letters() {
        let mut s = Session::new();
        let mut call = |name: &str, args: Value| {
            let m = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": args}});
            s.handle(&m).unwrap()["result"].clone()
        };
        let id = call("add_lettering", json!({"text": "AB CD"}))["structuredContent"]["added"].clone();
        let shown = |r: Value| r["structuredContent"]["objects"][0]["letter_threads"].clone();
        assert_eq!(shown(call("list_objects", json!({}))), Value::Null);
        let red = json!([{"index": 0, "color": "#cc0000"}, {"index": 4, "color": "#cc0000"}]);
        let r = call("set_letter_threads", json!({"id": id, "letters": red}));
        assert_eq!(
            (&r["isError"], &r["structuredContent"]["colors"]),
            (&json!(false), &json!(2)),
            "{r}"
        );
        let t = shown(call("list_objects", json!({})));
        assert_eq!(
            t["letters"][1],
            json!({"index": 4, "letter": "D", "color": "#cc0000"}),
            "{t}"
        );
        // They stay with their letters.
        let r = call("set_settings", json!({"ids": [id], "settings": {"text": "ABE CD"}}));
        assert_eq!(r["isError"], false, "{r}");
        let t = shown(call("list_objects", json!({})));
        assert_eq!(t["letters"][1]["index"], 5, "{t}");
        // Wrong places, parts and colors change nothing.
        for bad in [
            json!({"letters": [{"index": 3, "color": "#cc0000"}]}),
            json!({"letters": [{"index": 99, "color": "#cc0000"}]}),
            json!({"letters": [{"index": 0}]}),
            json!({"letters": [{"index": 0, "color": "red"}]}),
            json!({"parts": [{"part": "flourish", "color": "#cc0000"}]}),
            json!({"parts": [{"part": 1, "color": "#cc0000"}]}),
            json!({}),
        ] {
            let mut args = bad.clone();
            args["id"] = id.clone();
            let r = call("set_letter_threads", args);
            assert_eq!(r["isError"], true, "{bad}: {r}");
        }
        assert_eq!(shown(call("list_objects", json!({}))), t);
        // An ornament, and back to one thread.
        let flourish = json!({"flourish": {"shape": "swash"}});
        let r = call("set_settings", json!({"ids": [id], "settings": flourish}));
        assert_eq!(r["isError"], false, "{r}");
        let blue = json!([{"part": "flourish", "color": "#0000cc"}]);
        let r = call("set_letter_threads", json!({"id": id, "parts": blue}));
        assert_eq!(r["structuredContent"]["colors"], 3, "{r}");
        let r = call("set_letter_threads", json!({"id": id, "letters": [], "parts": []}));
        assert_eq!(r["structuredContent"]["colors"], 1, "{r}");
        assert_eq!(shown(call("list_objects", json!({}))), Value::Null);
    }

    #[test]
    fn a_very_long_text_of_lettering_is_refused() {
        let mut s = Session::new();
        let mut call = |name: &str, args: Value| {
            let m = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": args}});
            s.handle(&m).unwrap()["result"].clone()
        };
        let long = "A".repeat(MAX_TEXT_CHARS + 1);
        assert_eq!(call("add_lettering", json!({"text": long}))["isError"], true);
        let r = call("add_lettering", json!({"text": "AB"}));
        assert_eq!(r["isError"], false, "{r}");
        let id = r["structuredContent"]["added"].clone();
        let r = call("set_settings", json!({"ids": [id], "settings": {"text": long}}));
        assert_eq!(r["isError"], true, "{r}");
    }

    /// The review of P27: a number that no design has is refused, and the
    /// layout comes to an end.
    #[test]
    fn huge_numbers_of_lettering_are_refused() {
        let mut s = Session::new();
        let mut call = |name: &str, args: Value| {
            let m = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": args}});
            s.handle(&m).unwrap()["result"].clone()
        };
        let r = call("add_lettering", json!({"text": "Up", "height_mm": 1e300}));
        assert_eq!(r["isError"], true, "{r}");
        let r = call("add_lettering", json!({"text": "Up and"}));
        let id = r["structuredContent"]["added"].clone();
        let oval = json!({"oval": {"rx_mm": 40.0, "ry_mm": 30.0, "clockwise": true}});
        for settings in [
            json!({"letter_spacing_mm": 1e300}),
            json!({"upright": true, "baseline": oval, "letter_spacing_mm": 1e300}),
            json!({"height_mm": 1e300, "flourish": {}}),
        ] {
            let r = call("set_settings", json!({"ids": [id], "settings": settings}));
            assert_eq!(r["isError"], true, "{r}");
        }
        assert_eq!(call("list_objects", json!({}))["isError"], false);
    }

    /// Lettering from shapes takes its settings (the audit of 2026-12-07:
    /// each change was refused, as the tools looked for its font), but not
    /// a text or a font, and its shapes are not settings.
    #[test]
    fn lettering_from_shapes_takes_settings() {
        let mut s = Session::new();
        s.doc = Document::new(crate::corpus::build("lettering-from-shapes").unwrap());
        let id = s.doc.design().objects()[0].id.0;
        let height = |s: &Session| match &s.doc.design().objects()[0].kind {
            ObjectKind::Lettering(l) => (l.height_mm, l.letters.len(), l.from_shapes()),
            _ => unreachable!(),
        };
        let (h, n, shapes) = height(&s);
        assert!(shapes && n > 0);
        let shown = shown_settings(&s.doc.design().objects()[0].kind);
        assert!(
            shown.get("text").is_none() && shown.get("shapes").is_none() && shown.get("height_mm").is_some(),
            "{shown}"
        );
        let call = |s: &mut Session, settings: Value| {
            let m = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "set_settings", "arguments": {"ids": [id], "settings": settings}}});
            s.handle(&m).unwrap()["result"].clone()
        };
        let r = call(&mut s, json!({"height_mm": 2.0 * h, "italic": true}));
        assert_eq!(r["isError"], false, "{r}");
        assert_eq!(height(&s), (2.0 * h, n, true));
        for bad in [json!({"text": "AB"}), json!({"font": "Lato"}), json!({"shapes": null})] {
            let r = call(&mut s, bad.clone());
            assert_eq!(r["isError"], true, "{bad}: {r}");
        }
        assert_eq!(height(&s), (2.0 * h, n, true));
    }

    /// Wrong calls that the audit of 2026-11-26 found: a color with a
    /// letter that is not ASCII (a panic), an id two times (a move of two
    /// times the distance), a move of 0 (an undo step), a picture over a
    /// file that is not a PNG file, a request with no method (no reply).
    #[test]
    fn a_machine_file_fits_with_its_middle_at_the_middle_of_the_hoop() {
        let h = HoopCatalog::builtin().get("medium_130x180").cloned().unwrap();
        // 120 x 170 mm with the origin at a corner (the first stitch).
        let corner = [
            Point::new(0.0, 0.0),
            Point::new(120.0, 0.0),
            Point::new(120.0, 170.0),
            Point::new(0.0, 170.0),
        ];
        assert!(fits_centered(corner.into_iter(), &h));
        let shifted = corner.map(|p| p + Point::new(-500.0, 300.0));
        assert!(fits_centered(shifted.into_iter(), &h));
        // One mm too wide is not in the field.
        let wide = [Point::new(0.0, 0.0), Point::new(131.0, 10.0)];
        assert!(!fits_centered(wide.into_iter(), &h));
        assert!(!fits_centered(std::iter::empty(), &h), "no stitch fits no hoop");
    }

    #[test]
    fn a_program_that_does_not_start_is_an_error() {
        let dir = std::env::temp_dir();
        let missing = dir.join("no such program 7f3a.exe");
        assert!(start_program(&missing, &dir.join("x.embproj")).is_err());
    }

    #[test]
    fn wrong_calls_found_by_the_audit() {
        let mut s = Session::new();
        let mut call = |name: &str, args: Value| {
            let m = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": args}});
            s.handle(&m).unwrap()["result"].clone()
        };
        for color in ["€abc", "#ab€c", "#12345", "ff00zz"] {
            let r = call(
                "add_shape",
                json!({"svg_path": "M 0 0 L 10 0", "stitch": "run", "color": color}),
            );
            assert_eq!(r["isError"], true, "{color}: {r}");
        }
        let r = call(
            "add_shape",
            json!({"svg_path": "M 0 0 L 10 0", "stitch": "run", "color": "FF0000"}),
        );
        assert_eq!(r["isError"], false, "{r}");
        let id = r["structuredContent"]["added"].clone();
        let x = |r: &Value| r["structuredContent"]["box_mm"]["x"].as_f64().unwrap();
        let moved = call("move_objects", json!({"ids": [id, id], "dx": 10}));
        assert_eq!(x(&moved), 10.0, "{moved}");
        let r = call("move_objects", json!({"ids": [id]}));
        assert_eq!(r["isError"], false, "{r}");
        assert_eq!(call("undo", json!({}))["structuredContent"]["undone"], "Move");
        let r = call("undo", json!({}));
        assert_eq!(r["structuredContent"]["undone"], "Add shape", "{r}");
        let r = call("picture", json!({"path": "design.embproj"}));
        assert_eq!(r["isError"], true, "{r}");
        assert!(!std::path::Path::new("design.embproj").exists());
        for m in [
            json!({"jsonrpc": "2.0", "id": 4}),
            json!({"jsonrpc": "2.0", "id": 5, "method": 7}),
        ] {
            let r = s.handle(&m).unwrap();
            assert_eq!(r["error"]["code"], -32600, "{r}");
        }
        // A reply of the client gets no reply.
        assert!(s.handle(&json!({"jsonrpc": "2.0", "id": 6, "result": {}})).is_none());
        assert_eq!(file_name_of("a/b\\..\\c"), "a_b____c");
        assert_eq!(file_name_of("../"), "___");
        assert_eq!(file_name_of(" "), "design");
    }

    #[test]
    fn a_hoop_that_the_server_does_not_know_gives_a_warning() {
        let mut s = Session::new();
        s.change("hoop", |d| {
            d.hoop.selection = HoopSelection::Preset { id: "my_hoop".into() }
        })
        .unwrap();
        let r = check_design(&mut s, &Args(&Map::new())).unwrap().value;
        assert_ne!(r["warnings"], json!([]));
    }

    #[test]
    fn a_fault_in_a_change_leaves_the_design_as_it_was() {
        fn run(s: &mut Session, _: &Args) -> Result<Out, String> {
            s.change("x", |d| {
                d.name = "half".into();
                assert!(d.name.is_empty(), "a fault");
            })?;
            out(json!({}))
        }
        let tool = Tool {
            name: "t",
            title: "t",
            about: "t",
            params: &[],
            reads: false,
            destroys: false,
            run,
        };
        let mut s = Session::new();
        assert_eq!(s.call(&tool, &Map::new())["isError"], true);
        assert_eq!(s.design().name, "Design");
    }

    /// The settings of P31: a value out of its range, and a setting that the
    /// type does not use, give an error that says what is allowed.
    #[test]
    fn wrong_decorative_settings_give_an_error() {
        let mut s = Session::new();
        let mut call = |name: &str, args: Value| {
            let m = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": args}});
            s.handle(&m).unwrap()["result"].clone()
        };
        let mut add = |path: &str, stitch: &str| {
            let r = call("add_shape", json!({"svg_path": path, "stitch": stitch}));
            r["structuredContent"]["added"].clone()
        };
        let line = add("M 0 0 L 40 0", "run");
        let fill = add("M 0 10 H 40 V 40 H 0 Z", "fill");
        let contour = json!({"type": "contour"});
        for (id, settings, word) in [
            (&line, json!({"cording": true, "cord": {"width_mm": 1e300}}), "0.4 to 8"),
            (&line, json!({"cord": {"width_mm": -3.0}}), "0.4 to 8"),
            (&line, json!({"cord": {"hold_spacing_mm": 0.0}}), "0.8 to 10"),
            (&fill, json!({"even_density": true}), "contour"),
            (&fill, json!({"layout": {"size_percent": 1e9}}), "5 to 400"),
            (&fill, json!({"jagged_b_mm": -1.0}), "0 to 5"),
            (&fill, json!({"hand_look": {"along_mm": 90.0}}), "0 to 1.5"),
        ] {
            let r = call("set_settings", json!({"ids": [id], "settings": settings}));
            assert_eq!(r["isError"], true, "{settings}: {r}");
            assert!(r["content"][0]["text"].as_str().unwrap().contains(word), "{word}: {r}");
        }
        for (id, settings) in [
            (&line, json!({"cording": true, "cord": {"width_mm": 3.0}})),
            (&fill, json!({"pattern": contour, "even_density": true})),
            (&fill, json!({"jagged_b_mm": 1.0, "layout": {"size_percent": 50.0}})),
        ] {
            let r = call("set_settings", json!({"ids": [id], "settings": settings}));
            assert_eq!(r["isError"], false, "{settings}: {r}");
        }
    }
}
