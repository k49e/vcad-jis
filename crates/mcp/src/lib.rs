//! Local stdio server. Each request stays below the explicitly selected project directory.
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use std::path::Path;
use std::path::{Component, PathBuf};
use vcad_jis_core::{edit, pipeline};
use vcad_jis_model::Res;
const VERSION: &str = "2025-06-18";
const MAX_REQUEST: u64 = 1024 * 1024;
fn tools() -> Value {
    let file = json!({"type":"string","minLength":1,"description":"Project-relative path (no ..)"});
    let settings = json!({"type":"object","description":"Settings including optional axis=x|y|z, exclude=[C1,...], standard, title, number, author, scale and annotations."});
    let tool = |name: &str, doc: &str, properties: Value, required: &[&str], read: bool| json!({"name":name,"description":doc,"inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false},"annotations":{"readOnlyHint":read,"destructiveHint":false,"openWorldHint":false}});
    json!({"tools":[
    tool("inspect_part","Recognize cylinder surfaces and keyway candidates in a single binary STL in mm. Review before drafting.",json!({"input":file,"settings":settings}),&["input"],true),
    tool("draw_part","Write an A3 PDF, editable DXF, sheet and review report into a NEW directory from STL.",json!({"input":file,"output":file,"settings":settings}),&["input","output"],false),
    tool("edit_dimensions","Save an edited drawing to a NEW directory. Zero-based operations: move(index,offset,shift) in paper mm, remove(index), add(dimension), set(index,dimension). Dimension fields: a,b [x,y], at, scale, vertical, prefix, notation.",json!({"drawing":file,"output":file,"changes":{"type":"array","items":{"type":"object"}}}),&["drawing","output","changes"],false),
    tool("check_drawing","Read the export report and current dimension endpoints. This is not a compliance certificate.",json!({"drawing":file}),&["drawing"],true),
    tool("get_standard","Return built-in rules or validate a supplied complete standard object.",json!({"standard":{"type":"object"}}),&[],true)
    ]})
}
fn path(root: &Path, s: &str, new: bool) -> Res<PathBuf> {
    let rel = Path::new(s);
    if s.is_empty() || rel.components().any(|x| !matches!(x, Component::Normal(_))) {
        return Err("relative local project path required".into());
    }
    let mut p = root.to_path_buf();
    for x in rel.components() {
        p.push(x);
        if p.is_symlink() {
            return Err("symlink not allowed".into());
        }
    }
    if new {
        if p.exists() || !p.parent().is_some_and(Path::is_dir) {
            return Err("use a new folder under an existing directory".into());
        }
    } else if !p.canonicalize()?.starts_with(root) {
        return Err("outside project".into());
    }
    Ok(p)
}
fn call(root: &Path, params: &Value) -> Res<Value> {
    let name = params["name"].as_str().ok_or("missing name")?;
    let args = &params["arguments"];
    let read = |key: &str| args[key].as_str().ok_or("missing path");
    let output = || path(root, read("output")?, true);
    let drawing = || -> Res<PathBuf> {
        let dir = path(root, read("drawing")?, false)?;
        for f in ["settings.json", "drawing.sheet.json", "check.json"] {
            if dir.join(f).is_symlink() || !dir.join(f).is_file() {
                return Err("invalid drawing folder".into());
            }
        }
        Ok(dir)
    };
    match name {
        "get_standard" => {
            let s = pipeline::settings(
                args.get("standard")
                    .map(|v| json!({"standard":v}))
                    .unwrap_or(json!({})),
                None,
            )?;
            Ok(json!(s.standard))
        }
        "inspect_part" | "draw_part" => {
            let src = path(root, read("input")?, false)?;
            if !src.is_file()
                || !src
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("stl"))
            {
                return Err("single .stl file required".into());
            }
            let c = pipeline::settings(args.get("settings").cloned().unwrap_or(json!({})), None)?;
            if name == "inspect_part" {
                pipeline::inspect(&src, &c)
            } else {
                pipeline::generate(&src, c, &output()?)
            }
        }
        "edit_dimensions" => edit::apply(&drawing()?, &output()?, args["changes"].clone()),
        "check_drawing" => {
            let dir = drawing()?;
            let mut v = pipeline::load(&dir.join("check.json"))?;
            let doc = edit::Document::open(&dir)?;
            v["paper_dims"] = json!(doc.cfg.paper_dims);
            Ok(v)
        }
        _ => Err("unknown drawing tool".into()),
    }
}
fn error(id: &Value, code: i32, msg: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg}})
}
fn handle(root: &Path, session: &mut bool, msg: Value) -> Option<Value> {
    let id = &msg["id"];
    if msg["jsonrpc"] != "2.0" || !msg["method"].is_string() {
        return Some(error(id, -32600, "Invalid Request"));
    }
    let name = msg["method"].as_str()?;
    msg.get("id")?;
    let params = &msg["params"];
    let result = match name {
        "initialize" => {
            *session = true;
            json!({"protocolVersion":VERSION,"capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"vcad-jis","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        _ if !*session => return Some(error(id, -32002, "Initialize first")),
        "tools/list" => tools(),
        "tools/call" => {
            let catalog = tools();
            let Some(t) = catalog["tools"]
                .as_array()?
                .iter()
                .find(|v| v["name"] == params["name"])
            else {
                return Some(error(id, -32602, "Unknown tool"));
            };
            let schema = &t["inputSchema"];
            let args = &params["arguments"];
            if (!args.is_null() && !args.is_object())
                || schema["required"]
                    .as_array()?
                    .iter()
                    .any(|k| args.get(k.as_str().unwrap()).is_none())
                || args
                    .as_object()
                    .is_some_and(|m| m.keys().any(|k| schema["properties"].get(k).is_none()))
            {
                return Some(error(id, -32602, "Invalid tool arguments"));
            }
            match call(root, params) {
                Ok(v) => json!({"content":[{"type":"text","text":v.to_string()}],"isError":false}),
                Err(e) => json!({"content":[{"type":"text","text":e.to_string()}],"isError":true}),
            }
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub fn serve(root: &Path) -> Res<()> {
    let root = root.canonicalize()?;
    if !root.is_dir() {
        return Err("select a project directory".into());
    }
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut ready = false;
    loop {
        let mut line = vec![];
        let n = input
            .by_ref()
            .take(MAX_REQUEST + 1)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            break;
        }
        if n as u64 > MAX_REQUEST {
            if line.last() != Some(&b'\n') {
                input.skip_until(b'\n')?;
            }
            writeln!(
                output,
                "{}",
                error(&Value::Null, -32600, "request too large")
            )?;
            output.flush()?;
            continue;
        }
        let result = match serde_json::from_slice(&line) {
            Ok(m) => handle(&root, &mut ready, m),
            Err(_) => Some(error(&Value::Null, -32700, "Parse error")),
        };
        if let Some(v) = result {
            writeln!(output, "{v}")?;
            output.flush()?
        }
    }
    Ok(())
}
