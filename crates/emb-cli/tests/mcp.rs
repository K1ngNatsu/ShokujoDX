//! The exit test of P22 Milestone 9 (ADR 0176): a session with `emb-cli
//! mcp` through pipes, as an MCP client has it. The handshake, the list of
//! tools and a call of each tool; it makes a badge (a round fill,
//! lettering, a satin border), checks it, and writes a picture and a PES
//! file that reads back. An argument that a tool does not take is refused,
//! and each change is one undo step.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
    called: BTreeSet<String>,
}

impl Client {
    fn start() -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_emb-cli"))
            .arg("mcp")
            // `show` starts this program in place of ShokujoDX: it stops at
            // once (an unknown command), and no window opens in the test.
            .env("SHOKUJODX_PROGRAM", env!("CARGO_BIN_EXE_emb-cli"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("emb-cli mcp starts");
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Client {
            child,
            input,
            output,
            next: 1,
            called: BTreeSet::new(),
        }
    }

    fn send(&mut self, message: &Value) {
        let line = serde_json::to_string(message).unwrap();
        assert!(!line.contains('\n'));
        writeln!(self.input, "{line}").unwrap();
        self.input.flush().unwrap();
    }

    /// A request, and its reply (one line).
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        assert_eq!(reply["jsonrpc"], "2.0");
        assert_eq!(reply["id"], id, "{reply}");
        reply
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        self.called.insert(name.to_string());
        let reply = self.request("tools/call", json!({"name": name, "arguments": args}));
        reply["result"].clone()
    }

    /// A call that works: its value.
    fn ok(&mut self, name: &str, args: Value) -> Value {
        let r = self.call(name, args);
        assert_eq!(r["isError"], false, "{name}: {r}");
        r["structuredContent"].clone()
    }

    /// A call that the tool refuses: its text.
    fn refused(&mut self, name: &str, args: Value) -> String {
        let r = self.call(name, args);
        assert_eq!(r["isError"], true, "{name}: {r}");
        r["content"][0]["text"].as_str().unwrap().to_string()
    }

    fn undo_steps(&mut self) -> u64 {
        self.ok("design_info", json!({}))["undo_steps"].as_u64().unwrap()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.child.kill().ok();
    }
}

fn folder() -> PathBuf {
    // Its own folder for each test: the tests run at the same time, and each
    // one deletes its folder.
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("emb-mcp-{}-{n}", std::process::id()));
    std::fs::remove_dir_all(&d).ok();
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn s(p: &Path) -> String {
    p.display().to_string()
}

#[test]
fn an_agent_makes_a_badge_through_the_mcp_server() {
    let dir = folder();
    let mut c = Client::start();

    // The handshake.
    let init = c.request(
        "initialize",
        json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}),
    );
    assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(init["result"]["serverInfo"]["name"], "shokujodx");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    c.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    // An older client gets its version; a newer one gets the newest.
    let old = c.request(
        "initialize",
        json!({"protocolVersion": "2024-11-05", "capabilities": {}}),
    );
    assert_eq!(old["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(c.request("ping", json!({}))["result"], json!({}));
    let discover = c.request("server/discover", json!({}));
    assert!(
        discover["result"]["supportedVersions"]
            .as_array()
            .unwrap()
            .contains(&json!("2026-07-28"))
    );
    assert_eq!(c.request("no/such/method", json!({}))["error"]["code"], -32601);
    assert_eq!(
        c.request("tools/call", json!({"name": "no_such_tool"}))["error"]["code"],
        -32602
    );

    // The tools: each with a schema that takes no other argument, and the
    // tools that only read say so.
    let list = c.request("tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().unwrap().clone();
    let names: BTreeSet<String> = tools.iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(names.len(), 30);
    for t in &tools {
        assert_eq!(t["inputSchema"]["type"], "object", "{t}");
        assert_eq!(t["inputSchema"]["additionalProperties"], false, "{t}");
        let reads = t["annotations"]["readOnlyHint"].as_bool().unwrap();
        let name = t["name"].as_str().unwrap();
        let reading = [
            "design_info",
            "list_objects",
            "check_design",
            "check_machine_file",
            "list_catalog",
        ];
        assert_eq!(reads, reading.contains(&name), "{name}");
        assert_eq!(t["description"].as_str().unwrap().ends_with("It only reads."), reads);
        // The tools that can take away work: a design, objects, a file
        // that they write over (the audit of 2026-11-26).
        let destroying = [
            "new_design",
            "open_design",
            "save_design",
            "delete_objects",
            "picture",
            "export",
            "test_swatches",
            "quicker_to_sew",
            "lettering_from_shapes",
            "fix_machine_file",
        ];
        let destroys = t["annotations"]["destructiveHint"].as_bool().unwrap();
        assert_eq!(destroys, destroying.contains(&name), "{name}");
    }

    // The names to use.
    let fonts = c.ok("list_catalog", json!({"what": "fonts"}));
    let block = fonts["fonts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "Block Sans")
        .expect("Block Sans")
        .clone();
    assert_eq!(block["kind"], "satin columns", "{block}");
    assert!(block["sizes_mm"][0].as_f64().unwrap() > 0.0, "{block}");
    let hoops = c.ok("list_catalog", json!({"what": "hoops"}));
    let hoop = hoops["hoops"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["width"].as_f64().unwrap() >= 100.0 && h["height"].as_f64().unwrap() >= 100.0)
        .unwrap()["id"]
        .clone();
    let machines = c.ok("list_catalog", json!({"what": "machines"}));
    assert!(machines["machines"][0]["formats"].is_array(), "{machines}");
    let fabrics = c.ok("list_catalog", json!({"what": "fabrics"}));
    let fabric = fabrics["fabrics"][0]["id"].clone();

    // The badge: one undo step for each change.
    c.ok(
        "new_design",
        json!({"name": "Badge", "machine": "husqvarna_topaz20", "hoop": hoop}),
    );
    assert_eq!(c.undo_steps(), 0);
    let circle = |r: f64| format!("M {} 0 A {r} {r} 0 1 0 {r} 0 A {r} {r} 0 1 0 {} 0 Z", -r, -r);
    let added = c.ok(
        "add_shape",
        json!({"svg_path": circle(30.0), "stitch": "fill", "color": "#d8e4f0"}),
    );
    assert_eq!(added["object"]["fits_hoop"], true, "{added}");
    let fill = added["added"].as_u64().unwrap();
    let text = c.ok(
        "add_lettering",
        json!({"text": "STAR", "height_mm": 12, "x": 0, "y": 0, "color": "#c01818"}),
    )["added"]
        .as_u64()
        .unwrap();
    let border = c.ok(
        "add_shape",
        json!({"svg_path": circle(31.5), "stitch": "satin", "width_mm": 4, "color": "#1f4e9e"}),
    )["added"]
        .as_u64()
        .unwrap();
    assert_eq!(c.undo_steps(), 3);
    let objects = c.ok("list_objects", json!({}))["objects"].clone();
    let kinds: Vec<&str> = objects
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["Fill", "Lettering", "Satin"]);
    let b = &objects[0]["box_mm"];
    assert!((b["width"].as_f64().unwrap() - 60.0).abs() < 0.1, "{b}");
    assert!((b["x"].as_f64().unwrap() + 30.0).abs() < 0.1, "{b}");

    // An argument that a tool does not take is refused, with the names.
    let e = c.refused(
        "add_shape",
        json!({"svg_path": circle(5.0), "stitch": "run", "colour": "#000000"}),
    );
    assert!(
        e.contains("takes no argument `colour`") && e.contains("It takes: svg_path, stitch"),
        "{e}"
    );
    let e = c.refused("set_settings", json!({"ids": [fill], "settings": {"nonsense": 1}}));
    assert!(
        e.contains("`nonsense` is not a setting") && e.contains("spacing_mm"),
        "{e}"
    );
    assert_eq!(c.undo_steps(), 3, "a refused call changes nothing");

    // Changes.
    c.ok(
        "set_settings",
        json!({"ids": [fill], "settings": {"spacing_mm": 0.45, "angle_deg": 30}}),
    );
    let settings = &c.ok("list_objects", json!({"ids": [fill]}))["objects"][0]["settings"];
    assert_eq!(settings["spacing_mm"], 0.45);
    // Lettering that is laid out again keeps the middle of its box.
    let middle = |c: &mut Client, id: u64| {
        let b = c.ok("list_objects", json!({"ids": [id]}))["objects"][0]["box_mm"].clone();
        let v = |k: &str| b[k].as_f64().unwrap();
        (v("x") + v("width") / 2.0, v("y") + v("height") / 2.0)
    };
    let was = middle(&mut c, text);
    c.ok(
        "set_settings",
        json!({"ids": [text], "settings": {"text": "STARS", "height_mm": 10, "font": "Block Sans"}}),
    );
    let now = middle(&mut c, text);
    assert!(
        (was.0 - now.0).abs() < 0.01 && (was.1 - now.1).abs() < 0.01,
        "{was:?} {now:?}"
    );
    // Move to a place: the middle of the box goes there.
    c.ok("move_objects", json!({"ids": [text], "x": 0, "y": -2}));
    let now = middle(&mut c, text);
    assert!(now.0.abs() < 0.01 && (now.1 + 2.0).abs() < 0.01, "{now:?}");
    c.ok("rotate_objects", json!({"ids": [text], "degrees": 5}));
    c.ok("scale_objects", json!({"ids": [text], "factor": 1.1}));
    c.ok(
        "set_thread",
        json!({"ids": [border], "color": "#204080", "name": "Navy"}),
    );
    let trim = json!([{"at": [0, 0], "kind": "trim"}]);
    let set = c.ok("set_functions", json!({"id": fill, "functions": trim}));
    assert_eq!(set["functions_that_sew"], 1, "{set}");
    let set = c.ok("set_design", json!({"fabric": fabric}));
    assert_eq!(set["fabric"], fabric);
    assert!(set["objects_changed_for_the_fabric"].as_u64().unwrap() >= 2, "{set}");
    assert_eq!(c.undo_steps(), 11);
    // A change out of the range of a project is refused, with the reason.
    let e = c.refused("move_objects", json!({"ids": [fill], "dx": 2_000_000}));
    assert!(e.contains("refused"), "{e}");
    assert_eq!(c.undo_steps(), 11);
    assert_eq!(c.ok("undo", json!({}))["undone"], "Design settings");
    assert_eq!(c.ok("redo", json!({}))["redone"], "Design settings");

    // Stitches outside the field of the hoop: a warning.
    assert_eq!(c.ok("design_info", json!({}))["fits_hoop"], true);
    c.ok("move_objects", json!({"ids": [fill], "dx": 200}));
    let check = c.ok("check_design", json!({}));
    assert!(
        check["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["object"] == fill && w["text"].as_str().unwrap().contains("outside the field of the hoop")),
        "{check}"
    );
    assert_eq!(c.ok("design_info", json!({}))["fits_hoop"], false);
    c.ok("undo", json!({}));

    // The checks, the picture, the machine file.
    let check = c.ok("check_design", json!({}));
    assert!(check["warnings"].is_array());
    assert!(check["stitches"]["stitches"].as_u64().unwrap() > 1000, "{check}");
    let png = dir.join("badge.png");
    let pic = c.call("picture", json!({"path": s(&png)}));
    assert_eq!(pic["content"][1]["type"], "image");
    assert_eq!(pic["content"][1]["mimeType"], "image/png");
    assert!(std::fs::read(&png).unwrap().starts_with(b"\x89PNG"));
    let out = dir.join("out");
    let files = c.ok(
        "export",
        json!({"folder": s(&out), "formats": ["pes"], "worksheet": true}),
    )["files"]
        .clone();
    let pes = files
        .as_array()
        .unwrap()
        .iter()
        .map(|f| PathBuf::from(f.as_str().unwrap()))
        .find(|f| f.extension().is_some_and(|e| e == "pes"))
        .expect("a PES file");
    let back = emb_formats::read_machine("pes", &std::fs::read(&pes).unwrap()).expect("the PES file reads back");
    assert!(back.stitch_count() > 1000);
    assert_eq!(back.color_count(), 3);
    // The project of the export is the file of the design now.
    assert_eq!(c.ok("design_info", json!({}))["saved"], true);

    // Save, swatches, Quicker to Sew, a script.
    let project = dir.join("badge.embproj");
    c.ok("save_design", json!({"path": s(&project)}));
    assert!(project.is_file());
    assert_eq!(c.ok("design_info", json!({}))["saved"], true);
    let sw = c.ok(
        "test_swatches",
        json!({"ids": [fill], "setting": "spacing", "from": 0.3, "to": 0.5, "copies": 3, "path": s(&dir.join("swatches.embproj"))}),
    );
    assert_eq!(sw["values"], json!([0.3, 0.4, 0.5]));
    let steps = c.undo_steps();
    let q = c.ok("quicker_to_sew", json!({"dry_run": true}));
    assert!(q["before"]["stitches"].is_u64() && q["after"]["stitches"].is_u64());
    assert_eq!(q["changed"], false);
    assert!(q["would_change"].is_boolean(), "{q}");
    assert!(
        q["merged_threads"].is_array() && q["trim_distance_mm"].is_object(),
        "{q}"
    );
    assert_eq!(c.undo_steps(), steps, "a dry run changes nothing");
    let script = c.ok("run_script", json!({"source": "set_design_name(\"Badge 2\");"}));
    assert_eq!(script["changed"], true);
    assert_eq!(c.undo_steps(), steps + 1);

    // A machine file: check it, fix it.
    let checked = c.ok("check_machine_file", json!({"path": s(&pes), "hoop": hoop}));
    assert!(checked["faults"].is_object());
    assert!(checked["stitches"].as_u64().unwrap() > 1000, "{checked}");
    assert_eq!(checked["fits_hoop"], true, "{checked}");
    assert_eq!(checked["threads"].as_array().unwrap().len(), 3, "{checked}");
    let fixed = dir.join("fixed.dst");
    c.ok("fix_machine_file", json!({"path": s(&pes), "out": s(&fixed)}));
    assert!(fixed.is_file());

    // Delete and undo; show; a new design does not take unsaved work.
    c.ok("delete_objects", json!({"ids": [border]}));
    assert_eq!(c.ok("design_info", json!({}))["objects"], 2);
    c.ok("undo", json!({}));
    assert_eq!(c.ok("design_info", json!({}))["objects"], 3);
    let shown = c.ok("show", json!({}));
    assert_eq!(shown["shown"], s(&project));
    c.ok("move_objects", json!({"ids": [fill], "dx": 1}));
    let e = c.refused("new_design", json!({}));
    assert!(e.contains("not saved"), "{e}");
    c.ok("open_design", json!({"path": s(&project), "discard_changes": true}));
    assert_eq!(c.ok("design_info", json!({}))["objects"], 3);

    // Lettering from shapes: the text of a logo as shapes (ADR 0182, 0216).
    // The lettering of a font that is given too stays as it is.
    let mut shape = |path: &str| {
        c.ok(
            "add_shape",
            json!({"svg_path": path, "stitch": "fill", "color": "#202020"}),
        )["added"]
            .as_u64()
            .unwrap()
    };
    let l = shape("M -14 36 L -10 36 L -10 46 L -4 46 L -4 50 L -14 50 Z");
    let t = shape("M -2 36 L 10 36 L 10 40 L 6 40 L 6 50 L 2 50 L 2 40 L -2 40 Z");
    let steps = c.undo_steps();
    let e = c.refused("make_letters_again", json!({"ids": [l]}));
    assert!(e.contains("not lettering from shapes"), "{e}");
    let made = c.ok("lettering_from_shapes", json!({"ids": [l, t, text]}));
    assert_eq!(made["letters"], 2, "{made}");
    assert_eq!(made["made"].as_array().unwrap().len(), 1, "{made}");
    assert_eq!(made["objects"][0]["kind"], "Lettering", "{made}");
    let lettering = made["made"][0].as_u64().unwrap();
    assert_eq!(c.undo_steps(), steps + 1);
    assert_eq!(c.ok("design_info", json!({}))["objects"], 4);
    // Made again with this version: no change, no undo step.
    let again = c.ok("make_letters_again", json!({"ids": [lettering]}));
    assert_eq!(again["letters"], 2, "{again}");
    assert_eq!(again["changed_letters"], 0, "{again}");
    assert_eq!(again["changed"], false, "{again}");
    assert_eq!(c.undo_steps(), steps + 1);

    // A thread for one letter of it (ADR 0297): one undo step, and a letter
    // that is not there is refused.
    let list = c.ok("list_objects", json!({"ids": [lettering]}));
    assert!(list["objects"][0]["letter_threads"].is_null(), "{list}");
    let red = json!([{"index": 1, "color": "#cc0000"}]);
    let set = c.ok("set_letter_threads", json!({"id": lettering, "letters": red}));
    assert_eq!(set["letter_threads"]["letters"][0]["color"], "#cc0000", "{set}");
    assert_eq!(c.undo_steps(), steps + 2);
    let far = json!([{"index": 9, "color": "#cc0000"}]);
    let e = c.refused("set_letter_threads", json!({"id": lettering, "letters": far}));
    assert!(e.contains("no letter has the index 9"), "{e}");
    assert_eq!(c.undo_steps(), steps + 2);

    // Each tool was called.
    assert_eq!(c.called, names, "each tool once at least");
    drop(c);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_new_design_is_shown_in_its_own_file() {
    let mut c = Client::start();
    c.ok("new_design", json!({"name": "Rose"}));
    let a = c.ok("show", json!({}));
    c.ok("new_design", json!({"name": "Tulip", "discard_changes": true}));
    let b = c.ok("show", json!({}));
    assert_ne!(a["shown"], b["shown"]);
}

/// The work that the user saved in the program stays (ADR 0176).
#[test]
fn a_file_that_the_user_saved_is_not_written_over() {
    let dir = std::env::temp_dir().join(format!("emb-mcp-theirs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Rose.embproj");
    let path = file.display().to_string();
    let mut c = Client::start();
    c.ok("new_design", json!({"name": "Rose"}));
    c.ok("save_design", json!({"path": path}));
    c.ok("save_design", json!({}));
    let mut theirs = std::fs::read_to_string(&file).unwrap();
    theirs.push('\n');
    std::fs::write(&file, &theirs).unwrap();
    let e = c.call("save_design", json!({}));
    assert_eq!(e["isError"], true, "{e}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), theirs);
    c.ok("save_design", json!({"overwrite": true}));
    assert_ne!(std::fs::read_to_string(&file).unwrap(), theirs);
    std::fs::remove_dir_all(&dir).ok();
}

/// Each way to write a project keeps a file that is not of this session,
/// or that the user saved since (the audit of 2026-12-23).
#[test]
fn a_session_writes_over_its_own_files_only() {
    let dir = std::env::temp_dir().join(format!("emb-mcp-own-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let user_saves = |file: &Path| {
        let mut text = std::fs::read_to_string(file).unwrap();
        text.push('\n');
        std::fs::write(file, &text).unwrap();
        text
    };
    let refused = |c: &mut Client, tool: &str, args: Value, file: &Path, text: &str| {
        let e = c.call(tool, args);
        assert_eq!(e["isError"], true, "{tool}: {e}");
        assert_eq!(std::fs::read_to_string(file).unwrap(), text, "{tool}");
    };
    let (a, b) = (dir.join("A.embproj"), dir.join("B.embproj"));
    let (pa, pb) = (a.display().to_string(), b.display().to_string());

    let mut c = Client::start();
    c.ok("new_design", json!({"name": "Rose"}));
    let shape = json!({"svg_path": "M0 0 H20 V20 H0 Z", "stitch": "fill"});
    let made = c.call("add_shape", shape);
    assert_eq!(made["isError"], false, "{made}");

    // `show` of a design with no file: the user saves the file of it.
    let shown = c.ok("show", json!({}));
    let temp = PathBuf::from(shown["shown"].as_str().unwrap());
    c.ok("show", json!({}));
    let theirs = user_saves(&temp);
    refused(&mut c, "show", json!({}), &temp, &theirs);
    std::fs::remove_file(&temp).ok();

    // A file that was there before the session.
    std::fs::write(&a, "the work of the user").unwrap();
    refused(&mut c, "save_design", json!({"path": pa}), &a, "the work of the user");
    c.ok("save_design", json!({"path": pa, "overwrite": true}));

    // Save to A, to B, and to A again, where the user saved it since.
    c.ok("save_design", json!({"path": pb}));
    c.ok("save_design", json!({"path": pa}));
    c.ok("save_design", json!({"path": pb}));
    let theirs = user_saves(&a);
    refused(&mut c, "save_design", json!({"path": pa}), &a, &theirs);

    // The same file with another way to write its path.
    let theirs = user_saves(&b);
    let other = dir.join(".").join("B.embproj").display().to_string();
    refused(&mut c, "save_design", json!({"path": other}), &b, &theirs);
    c.ok("save_design", json!({"overwrite": true}));

    // Swatches write over no design.
    let ids = c.ok("list_objects", json!({}));
    let id = ids["objects"][0]["id"].clone();
    let swatch = |path: &str| json!({"ids": [id], "setting": "spacing", "from": 0.3, "to": 0.5, "path": path});
    let mine = std::fs::read_to_string(&b).unwrap();
    refused(&mut c, "test_swatches", swatch(&pb), &b, &mine);
    let theirs = std::fs::read_to_string(&a).unwrap();
    refused(&mut c, "test_swatches", swatch(&pa), &a, &theirs);
    let new = dir.join("S.embproj").display().to_string();
    c.ok("test_swatches", swatch(&new));
    c.ok("test_swatches", swatch(&new));
    std::fs::remove_dir_all(&dir).ok();
}

/// An agent sees and changes the stones and the gradients of P34, and an
/// export says that the stones are not in the machine file.
#[test]
fn an_agent_changes_stones_and_a_gradient() {
    use emb_geom::{BBox, Path as Shape, Point};
    use emb_model::{Bling, BlingLayout, Design, ObjectKind, Rgb, RunningParams, Stone, VectorStyle, project};
    let dir = folder();
    let mut d = Design::new("stones");
    let t = d.add_thread("Red", Rgb(200, 0, 0));
    let line = |y: f64| Shape::new().move_to(Point::new(-30.0, y)).line_to(Point::new(30.0, y));
    let run = Bling::new(Stone::default(), BlingLayout::Run { path: line(0.0) });
    let stones = d.add_object(t, ObjectKind::Bling(Box::new(run))).0;
    let vector = ObjectKind::Vector {
        path: Shape::rect(BBox::from_center_size(Point::new(0.0, 20.0), 40.0, 10.0)),
        style: VectorStyle::filled(Rgb(1, 2, 3)),
    };
    let vector = d.add_object(t, vector).0;
    let params = RunningParams::default();
    d.add_object(
        t,
        ObjectKind::Running {
            path: line(9.0),
            params,
        },
    );
    let from = dir.join("stones.embproj");
    project::save(&d, &from).unwrap();

    let mut c = Client::start();
    c.request(
        "initialize",
        json!({"protocolVersion": "2025-11-25", "capabilities": {}}),
    );
    c.ok("open_design", json!({"path": s(&from)}));
    // Stones have no settings for the tools: a script changes them.
    let e = c.refused("set_settings", json!({"ids": [stones], "settings": {"turn_deg": 45.0}}));
    assert!(e.contains("no settings"), "{e}");
    let steps = c.undo_steps();
    let script = |body: &str| format!("let o = objects()[0]; let p = settings(o); {body}; set_settings(o, p);");
    let body = r##"p.stone = #{ ss: 10, color: "#ffffff", name: "Mine", shape: "drop", width_mm: 3, length_mm: 5 };
        p.turn_deg = 45; p.edits = [#{ at: [-30, 0], removed: true }]"##;
    c.ok("run_script", json!({"source": script(body)}));
    c.ok(
        "set_settings",
        json!({"ids": [vector], "settings": {"gradient": {
            "shape": "linear", "from": [-20.0, 0.0], "to": [20.0, 0.0],
            "stops": [{"at": 0.0, "color": "#ff0000"}, {"at": 1.0, "color": "#0000ff"}]
        }}}),
    );
    assert_eq!(c.undo_steps(), steps + 2);
    for wrong in [
        "p.turn_deg = 1e300",
        r#"p.turn_deg = "x""#,
        r#"p.stone.shape = "moon""#,
        "p.edits = [#{ at: [1e300, 0] }]",
    ] {
        assert!(!c.refused("run_script", json!({"source": script(wrong)})).is_empty());
    }
    for wrong in [
        json!({"gradient": {"shape": "spiral"}}),
        json!({"gradient": {"stops": 5}}),
        json!({"no_such": 1}),
    ] {
        assert!(
            !c.refused("set_settings", json!({"ids": [vector], "settings": wrong}))
                .is_empty()
        );
    }
    assert_eq!(c.undo_steps(), steps + 2, "a refused change is no step");
    let to = dir.join("out.embproj");
    c.ok("save_design", json!({"path": s(&to)}));
    let back = project::load(&to).unwrap();
    let placed = back.stones();
    assert!(placed.len() > 5 && placed.iter().all(|s| s.stone.name == "Mine" && s.at.x > -29.0));
    c.ok("picture", json!({"path": s(&dir.join("p.png"))}));
    let out = c
        .ok("export", json!({"folder": s(&dir.join("out")), "formats": ["dst"]}))
        .to_string();
    assert!(out.contains("rhinestones") && out.contains("DST"), "{out}");
    c.ok("undo", json!({}));
    std::fs::remove_dir_all(dir).ok();
}
