//! `cargo xtask drift`: the REST half of the contract drift guard (task T17).
//!
//! * no arguments: checks the table of routes below (what the Rust client and the stub use) against
//!   `contract/swagger.snapshot.json`. Needs no .NET.
//! * `--fresh <file>`: compares a just exported swagger file (`contract/export-swagger.sh <file>`) with the snapshot.
//!
//! Exit codes: 0 no drift, 1 drift found, 2 usage or file problem.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// One route of the API as the Rust client (`plodo-api`) and the stub (`plodo-mock`) use it.
/// Field names are the wire names; nested ones are written `parent.child`.
struct Route {
    method: &'static str,
    /// Path as swagger writes it (`{sessionId}`; the stub calls the segment `{id}`, which does not matter on the wire).
    path: &'static str,
    request: &'static [&'static str],
    response: &'static [&'static str],
}

/// Source: `plodo-api/src/rest.rs` (create, end) and `plodo-mock/src/handlers.rs` (all five routes).
/// `/health` and `/session-stream` are not in swagger; the stream is pinned by `contract/SseContract.Tests`.
const ROUTES: &[Route] = &[
    Route {
        method: "post",
        path: "/v1/sessions",
        request: &["votingOptions"],
        response: &[
            "sessionId",
            "userId",
            "accessToken.token",
            "accessToken.type",
            "accessToken.expires",
        ],
    },
    Route {
        method: "delete",
        path: "/v1/sessions/{sessionId}",
        request: &[],
        response: &[],
    },
    Route {
        method: "post",
        path: "/v1/sessions/{sessionId}/audience",
        request: &[],
        response: &[
            "votingOptions",
            "userId",
            "accessToken.token",
            "accessToken.type",
            "accessToken.expires",
        ],
    },
    Route {
        method: "post",
        path: "/v1/sessions/{sessionId}/votes",
        request: &["vote"],
        response: &[],
    },
    Route {
        method: "get",
        path: "/v1/app/{appVersion}",
        request: &[],
        response: &[
            "version",
            "windows.path",
            "windows.releaseDate",
            "macOS.path",
            "macOS.releaseDate",
        ],
    },
];

pub fn run(args: &[String]) -> i32 {
    let snapshot = match load(&snapshot_path()) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("drift: {e}");
            return 2;
        }
    };
    match args {
        [] => report(
            "the client/stub table differs from the snapshot",
            check_table(&snapshot, ROUTES),
        ),
        [flag, file] if flag == "--fresh" => {
            let fresh = match load(Path::new(file)) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("drift: {e}");
                    return 2;
                }
            };
            report(
                "the fresh swagger export differs from the snapshot (snapshot -> fresh)",
                diff_values(&snapshot, &fresh),
            )
        }
        _ => {
            eprintln!("usage: cargo xtask drift [--fresh <swagger-file>]");
            2
        }
    }
}

fn report(what: &str, problems: Vec<String>) -> i32 {
    if problems.is_empty() {
        println!("drift: ok");
        return 0;
    }
    eprintln!("drift: {what}:");
    for p in &problems {
        eprintln!("  {p}");
    }
    eprintln!("See presenter/contract/README.md for what to do.");
    1
}

fn snapshot_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../contract/swagger.snapshot.json")
}

fn load(path: &Path) -> Result<Value, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{} is not JSON: {e}", path.display()))
}

/// Follows `$ref` (only `#/...` pointers) until a schema without one.
fn resolve<'a>(doc: &'a Value, mut schema: &'a Value) -> &'a Value {
    for _ in 0..16 {
        let Some(r) = schema.get("$ref").and_then(Value::as_str) else {
            break;
        };
        match r.strip_prefix('#').and_then(|p| doc.pointer(p)) {
            Some(next) => schema = next,
            None => break,
        }
    }
    schema
}

/// Field names of an object schema, nested objects as `parent.child`. Arrays and scalars are leaves.
fn fields(doc: &Value, schema: &Value, prefix: &str, out: &mut BTreeSet<String>) {
    let schema = resolve(doc, schema);
    let Some(props) = schema.get("properties").and_then(Value::as_object) else {
        return;
    };
    for (name, sub) in props {
        let full = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}.{name}")
        };
        out.insert(full.clone());
        fields(doc, sub, &full, out);
    }
}

fn json_schema(content: Option<&Value>) -> Option<&Value> {
    content?.get("application/json")?.get("schema")
}

fn check_table(doc: &Value, table: &[Route]) -> Vec<String> {
    let mut problems = Vec::new();
    for r in table {
        let label = format!("{} {}", r.method.to_uppercase(), r.path);
        let item = format!("/paths/{}", escape(r.path));
        let Some(op) = doc.pointer(&format!("{item}/{}", r.method)) else {
            problems.push(if doc.pointer(&item).is_some() {
                format!("{label}: the path exists but not with this method")
            } else {
                format!("{label}: route not in the snapshot")
            });
            continue;
        };
        let mut req = BTreeSet::new();
        if let Some(s) = json_schema(op.pointer("/requestBody/content")) {
            fields(doc, s, "", &mut req);
        }
        let mut resp = BTreeSet::new();
        if let Some(s) = json_schema(op.pointer("/responses/200/content")) {
            fields(doc, s, "", &mut resp);
        }
        for f in r.request.iter().filter(|f| !req.contains(**f)) {
            problems.push(format!("{label}: request field `{f}` not in the snapshot"));
        }
        for f in r.response.iter().filter(|f| !resp.contains(**f)) {
            problems.push(format!("{label}: response field `{f}` not in the snapshot"));
        }
    }
    problems
}

/// JSON pointer escaping for one path key.
fn escape(path: &str) -> String {
    path.replace('~', "~0").replace('/', "~1")
}

/// Readable list of the places where two documents differ (objects compared key by key; sorting is irrelevant).
fn diff_values(old: &Value, new: &Value) -> Vec<String> {
    const MAX: usize = 60;
    let mut out = Vec::new();
    walk("", old, new, &mut out);
    if out.len() > MAX {
        let more = out.len() - MAX;
        out.truncate(MAX);
        out.push(format!("... and {more} more"));
    }
    out
}

fn walk(path: &str, old: &Value, new: &Value, out: &mut Vec<String>) {
    match (old, new) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, va) in a {
                let p = format!("{path}/{k}");
                match b.get(k) {
                    Some(vb) => walk(&p, va, vb, out),
                    None => out.push(format!("removed: {p}")),
                }
            }
            for k in b.keys().filter(|k| !a.contains_key(*k)) {
                out.push(format!("added:   {path}/{k}"));
            }
        }
        _ if old != new => out.push(format!("changed: {path}")),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> Value {
        load(&snapshot_path()).expect("snapshot is checked in")
    }

    #[test]
    fn real_snapshot_passes_the_offline_check() {
        assert_eq!(check_table(&snapshot(), ROUTES), Vec::<String>::new());
    }

    #[test]
    fn renamed_response_field_is_named() {
        let mut doc = snapshot();
        let props = doc
            .pointer_mut("/components/schemas/CreateSessionResponse/properties")
            .and_then(Value::as_object_mut)
            .expect("schema");
        let v = props.remove("sessionId").expect("field");
        props.insert("sessionCode".into(), v);
        let p = check_table(&doc, ROUTES);
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(
            p[0].contains("POST /v1/sessions") && p[0].contains("`sessionId`"),
            "{p:?}"
        );
    }

    #[test]
    fn renamed_request_field_is_named() {
        let mut doc = snapshot();
        let props = doc
            .pointer_mut("/components/schemas/CastVoteRequest/properties")
            .and_then(Value::as_object_mut)
            .expect("schema");
        let v = props.remove("vote").expect("field");
        props.insert("emoji".into(), v);
        let p = check_table(&doc, ROUTES);
        assert!(
            p.iter()
                .any(|m| m.contains("/votes") && m.contains("request field `vote`")),
            "{p:?}"
        );
    }

    #[test]
    fn removed_route_is_named() {
        let mut doc = snapshot();
        doc.pointer_mut("/paths")
            .and_then(Value::as_object_mut)
            .expect("paths")
            .remove("/v1/sessions/{sessionId}/audience");
        let p = check_table(&doc, ROUTES);
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(
            p[0].contains("POST /v1/sessions/{sessionId}/audience")
                && p[0].contains("not in the snapshot")
        );
    }

    #[test]
    fn changed_method_is_named() {
        let mut doc = snapshot();
        let item = doc
            .pointer_mut("/paths/~1v1~1sessions~1{sessionId}")
            .and_then(Value::as_object_mut)
            .expect("path");
        let op = item.remove("delete").expect("op");
        item.insert("put".into(), op);
        let p = check_table(&doc, ROUTES);
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(
            p[0].contains("DELETE /v1/sessions/{sessionId}")
                && p[0].contains("not with this method")
        );
    }

    #[test]
    fn fresh_identical_has_no_difference() {
        assert!(diff_values(&snapshot(), &snapshot()).is_empty());
    }

    #[test]
    fn fresh_changed_lists_the_path() {
        let mut fresh = snapshot();
        fresh["components"]["schemas"]["AccessToken"]["properties"]["expires"]["format"] =
            Value::String("int64".into());
        fresh["paths"]
            .as_object_mut()
            .expect("paths")
            .remove("/v1/app/{appVersion}");
        let d = diff_values(&snapshot(), &fresh);
        assert!(
            d.iter()
                .any(|l| l == "changed: /components/schemas/AccessToken/properties/expires/format"),
            "{d:?}"
        );
        assert!(
            d.iter()
                .any(|l| l == "removed: /paths//v1/app/{appVersion}"),
            "{d:?}"
        );
    }

    #[test]
    fn run_rejects_unknown_arguments() {
        assert_eq!(run(&["--bogus".to_string()]), 2);
    }
}
