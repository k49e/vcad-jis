//! Snapshot a single live model through the desktop app's local MCP endpoint.
//! Same instance records and requests as vcad-app-mcp, without a Node process.
use super::*;
use std::{path::PathBuf, time::Duration};
#[derive(Deserialize)]
struct Instance {
    pid: u32,
    port: u16,
}
fn instance(dir: &Path, pid: Option<u32>) -> Res<Instance> {
    let mut selected = None;
    for item in fs::read_dir(dir).map_err(|_| "vcad.app を起動して部品を開いてください")?
    {
        let f = item?.path();
        if f.is_symlink() || f.extension().is_none_or(|s| s != "json") {
            continue;
        }
        let Some(id) = f
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        if pid.is_some_and(|p| p != id) {
            continue;
        }
        let entry: Instance = serde_json::from_slice(&fs::read(f)?)?;
        if entry.pid != id || entry.port == 0 {
            return Err("vcad の登録情報が不正です".into());
        }
        if selected.replace(entry).is_some() {
            return Err("vcad の登録が複数あります。VCAD_APP_PID で指定してください".into());
        }
    }
    selected.ok_or_else(|| "vcad.app で部品を開いてください".into())
}
pub fn current(path: &Path) -> Res<String> {
    let dir = PathBuf::from(env::var("HOME")?).join(".vcad/instances");
    let pin = env::var("VCAD_APP_PID")
        .ok()
        .map(|v| v.parse())
        .transpose()?;
    let app = instance(&dir, pin)?;
    let url = format!("http://127.0.0.1:{}/mcp", app.port);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(45)))
        .build()
        .into();
    let call = |id: u32, name: &str, args: Value| -> Res<Value> {
        let req = json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":args}});
        let mut res = agent
            .post(&url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream")
            .send(serde_json::to_vec(&req)?)?;
        let v: Value = serde_json::from_slice(
            &res.body_mut()
                .with_config()
                .limit(134_217_728)
                .read_to_vec()?,
        )?;
        let r = &v["result"];
        if v["id"] != id || v.get("error").is_some() || r["isError"] == true {
            return Err(format!("vcad {name} failed").into());
        }
        if let Some(obj) = r.get("structuredContent").filter(|s| !s.is_null()) {
            return Ok(obj.clone());
        }
        for block in r["content"].as_array().into_iter().flatten() {
            if let Some(t) = block["text"].as_str() {
                if let Ok(data) = serde_json::from_str(t) {
                    return Ok(data);
                }
            }
        }
        if name == "export_cad" && path.is_file() {
            return Ok(Value::Null);
        }
        Err(format!("invalid vcad response for {name}").into())
    };
    let state = call(1, "app_state", json!({}))?;
    if state["document"]["solving"] == true {
        return Err("vcad is solving".into());
    }
    let doc = call(2, "get_document", json!({"full":true}))?;
    if doc["roots"].as_array().map(Vec::len) != Some(1) {
        return Err("単一部品を開いてください".into());
    }
    call(3, "export_cad", json!({"document":doc,"filename":path}))?;
    if !path.is_file() {
        return Err("no STL returned".into());
    }
    Ok(state["document"]["name"]
        .as_str()
        .unwrap_or("部品図")
        .chars()
        .take(20)
        .collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_pick_ambiguous_instance() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        for pid in [111, 222] {
            fs::write(
                d.join(format!("{pid}.json")),
                json!({"pid":pid,"port":pid+1000}).to_string(),
            )
            .unwrap();
        }
        assert!(instance(d, None).is_err());
        assert!(instance(d, Some(1)).is_err());
        assert_eq!(instance(d, Some(111)).unwrap().port, 1111);
    }
}
