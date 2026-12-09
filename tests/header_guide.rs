#![cfg(unix)]
//! 42 ヘッダの自動追加 (保存時)、必要なツールの導入手順、.gitignore への自動追記。
//! norminette / 他のツールは偽の実行ファイルか、PATH から外して確かめる (実物は未検証)。

use c42checker_base::config::{build_context, parse_settings_value};
use c42checker_base::guide::{install_guide, missing_for_checks};
use c42checker_base::header::{build_header, has_header, plan_file_header, validate_identity, write_header, HeaderPlan};
use c42checker_base::types::{Settings, StepId, Tools};
use chrono::{Local, TimeZone};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const OK_C: &str = "#include <unistd.h>\n\nint\tmain_a(void)\n{\n\treturn (write(1, \"a\", 1));\n}\n";

fn tmp_project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("c42_hdr_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.c"), OK_C).unwrap();
    fs::write(dir.join("main.c"), "int main(void) { return 0; }\n").unwrap();
    dir
}

fn settings_with(user: &str, mail: &str) -> Settings {
    parse_settings_value(&json!({ "header": { "user": user, "mail": mail } }))
}

fn now() -> chrono::DateTime<Local> {
    Local.with_ymd_and_hms(2026, 12, 9, 10, 20, 30).unwrap()
}

#[test]
fn test_build_header_is_11_lines_of_80_columns() {
    let h = build_header("a.c", "alice", "alice@student.42tokyo.jp", now());
    let lines: Vec<&str> = h.lines().collect();
    assert_eq!(lines.len(), 11);
    assert!(lines.iter().all(|l| l.chars().count() == 80), "{lines:?}");
    assert!(lines[3].contains("a.c"));
    assert!(lines[5].contains("By: alice <alice@student.42tokyo.jp>"));
    assert!(lines[7].contains("Created: 2026/12/09 10:20:30 by alice"));
    assert!(lines[8].contains("Updated: 2026/12/09 10:20:30 by alice"));
    assert!(has_header(&h));
    assert!(!has_header(OK_C));
    assert!(!has_header(""));
}

#[test]
fn test_validate_identity() {
    assert!(validate_identity("alice", "alice@student.42tokyo.jp").is_none());
    assert!(validate_identity("", "").unwrap().contains("設定されていません"));
    assert!(validate_identity("alice", "").unwrap().contains("header.mail"));
    assert!(validate_identity("Alice!", "alice@student.42tokyo.jp").unwrap().contains("login"));
    assert!(validate_identity("marvin", "marvin@42.fr").unwrap().contains("marvin"));
    assert!(validate_identity("alice", "alice@gmail.com").unwrap().contains("学生メール"));
    assert!(validate_identity("alice", "not-a-mail").unwrap().contains("学生メール"));
    let long = "a".repeat(40);
    assert!(validate_identity(&long, &format!("{long}@student.42tokyo.jp")).unwrap().contains("超えて"));
}

#[test]
fn test_plan_header_add_present_error_and_skip() {
    let root = tmp_project("plan");
    let ctx = |s: Settings| build_context(root.clone(), s, Arc::new(AtomicBool::new(false)), Vec::new());
    let good = settings_with("alice", "alice@student.42tokyo.jp");
    // 追加する
    match plan_file_header(&ctx(good.clone()), &root.join("a.c"), now()) {
        HeaderPlan::Add(h) => {
            write_header(&root.join("a.c"), &h).unwrap();
        }
        other => panic!("Add のはず: {other:?}"),
    }
    let text = fs::read_to_string(root.join("a.c")).unwrap();
    assert!(text.starts_with("/* ****"));
    assert!(text.ends_with(OK_C), "元の内容は、そのまま後ろに残る");
    // 2 回目は何もしない
    assert_eq!(plan_file_header(&ctx(good.clone()), &root.join("a.c"), now()), HeaderPlan::Present);
    // 未設定: エラーにして、何も書かない
    fs::write(root.join("b.c"), OK_C).unwrap();
    match plan_file_header(&ctx(Settings::default()), &root.join("b.c"), now()) {
        HeaderPlan::Error(m) => assert!(m.contains("設定されていません"), "{m}"),
        other => panic!("Error のはず: {other:?}"),
    }
    // 形式が不正
    match plan_file_header(&ctx(settings_with("alice", "alice@gmail.com")), &root.join("b.c"), now()) {
        HeaderPlan::Error(m) => assert!(m.contains("学生メール"), "{m}"),
        other => panic!("Error のはず: {other:?}"),
    }
    assert_eq!(fs::read_to_string(root.join("b.c")).unwrap(), OK_C, "エラーのときは何も書かない");
    // 対象外 (main.c) と、設定 OFF
    assert!(matches!(plan_file_header(&ctx(good.clone()), &root.join("main.c"), now()), HeaderPlan::Skip(_)));
    let off = parse_settings_value(&json!({ "header": { "autoAdd": false, "user": "alice", "mail": "alice@student.42tokyo.jp" } }));
    assert!(matches!(plan_file_header(&ctx(off), &root.join("b.c"), now()), HeaderPlan::Skip(_)));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn test_install_guide_text() {
    let keys = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(install_guide(&[], false).contains("ありません"));
    let g = install_guide(&keys(&["norminette", "flake8", "norminette", "unknown"]), false);
    assert!(g.contains("Linux"));
    assert!(g.contains("pipx install norminette") && g.contains("pipx install flake8"));
    assert_eq!(g.matches("pipx install norminette").count(), 1, "重複は 1 つにまとめる");
    assert!(g.contains("sudo apt install pipx"), "pipx の導入手順を添える");
    let m = install_guide(&keys(&["tidy"]), true);
    assert!(m.contains("macOS") && m.contains("brew install llvm"));
    assert!(!m.contains("pipx"), "pipx のツールが無ければ、pipx の案内は添えない");
}

#[test]
fn test_missing_for_checks_lists_only_enabled_missing_tools() {
    let mut s = Settings::default();
    for id in StepId::ALL {
        s.checks.insert(id, false);
    }
    s.checks.insert(StepId::Norminette, true);
    let none = Tools::default();
    assert_eq!(missing_for_checks(&s, &none), vec!["norminette".to_string()]);
    let mut have = Tools::default();
    have.norminette = Some("/bin/true".to_string());
    assert!(missing_for_checks(&s, &have).is_empty());
}

// ---- LSP e2e ----

fn send_lsp(stdin: &mut impl Write, msg: &Value) {
    let body = serde_json::to_string(msg).unwrap();
    stdin.write_all(format!("Content-Length: {}\r\n\r\n{}", body.len(), body).as_bytes()).unwrap();
    stdin.flush().unwrap();
}

fn read_lsp(reader: &mut BufReader<impl Read>) -> Value {
    let mut len = 0usize;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let t = line.trim();
        if t.is_empty() {
            break;
        }
        if let Some((k, v)) = t.split_once(':') {
            if k.eq_ignore_ascii_case("Content-Length") {
                len = v.trim().parse().unwrap();
            }
        }
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).unwrap();
    serde_json::from_slice(&buf).unwrap()
}

/// normSaved が来るまでの通知と a.c の publishDiagnostics を集める
fn collect_until_saved(reader: &mut BufReader<impl Read>, file: &str) -> (Vec<Value>, Option<Value>, Value) {
    let mut notes = Vec::new();
    let mut published = None;
    loop {
        let m = read_lsp(reader);
        match m["method"].as_str() {
            Some("textDocument/publishDiagnostics") if m["params"]["uri"] == format!("file://{file}") => {
                published = Some(m["params"]["diagnostics"].clone());
            }
            Some("$/c42checker/normSaved") => return (notes, published, m["params"].clone()),
            Some(n) if n.starts_with("$/c42checker/") => notes.push(m),
            _ => {}
        }
    }
}

fn start_lsp(root: &Path, path_env: &str, options: Value) -> (std::process::Child, std::process::ChildStdin, BufReader<std::process::ChildStdout>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_c42checker-lsp"))
        .env("PATH", path_env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(90));
        let _ = Command::new("kill").arg("-9").arg(pid.to_string()).status();
    });
    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    send_lsp(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "rootUri": format!("file://{}", root.display()), "capabilities": {}, "initializationOptions": options } }),
    );
    let _ = read_lsp(&mut reader);
    send_lsp(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));
    (child, stdin, reader)
}

fn shutdown(mut child: std::process::Child, stdin: &mut impl Write, reader: &mut BufReader<impl Read>) {
    send_lsp(stdin, &json!({ "jsonrpc": "2.0", "id": 9, "method": "shutdown", "params": null }));
    let _ = read_lsp(reader);
    send_lsp(stdin, &json!({ "jsonrpc": "2.0", "method": "exit", "params": null }));
    assert!(child.wait().unwrap().success());
}

fn fake_norminette_ok(bin_dir: &Path) {
    fs::create_dir_all(bin_dir).unwrap();
    let p = bin_dir.join("norminette");
    fs::write(&p, "#!/bin/sh\nfor f; do echo \"$f: OK!\"; done\nexit 0\n").unwrap();
    let mut perms = fs::metadata(&p).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&p, perms).unwrap();
}

fn save(stdin: &mut impl Write, file: &Path) {
    let uri = format!("file://{}", file.display());
    send_lsp(stdin, &json!({ "jsonrpc": "2.0", "method": "textDocument/didSave", "params": { "textDocument": { "uri": uri } } }));
}

#[test]
fn test_lsp_save_adds_header_and_gitignore() {
    let root = tmp_project("lspadd");
    let bin_dir = root.join(".fakebin");
    fake_norminette_ok(&bin_dir);
    let path = format!("{}:{}", bin_dir.display(), std::env::var("PATH").unwrap_or_default());
    let (child, mut stdin, mut reader) = start_lsp(
        &root,
        &path,
        json!({ "header": { "user": "alice", "mail": "alice@student.42tokyo.jp" } }),
    );
    let a = root.join("a.c");
    let a_str = a.to_string_lossy().into_owned();
    save(&mut stdin, &a);
    let (notes, published, saved) = collect_until_saved(&mut reader, &a_str);
    assert!(notes.iter().any(|n| n["method"] == "$/c42checker/headerAdded" && n["params"]["lines"] == 11), "{notes:?}");
    assert!(notes.iter().any(|n| n["method"] == "$/c42checker/gitignoreUpdated"), "{notes:?}");
    let text = fs::read_to_string(&a).unwrap();
    assert!(text.starts_with("/* ****") && text.ends_with(OK_C));
    assert!(fs::read_to_string(root.join(".gitignore")).unwrap().contains(".c42checker"));
    assert!(published.is_some());
    assert!(saved["missingTools"].as_array().unwrap().is_empty());

    // もう一度保存しても、ヘッダは増えない / .gitignore の通知は 1 セッションに 1 回
    save(&mut stdin, &a);
    let (notes, _, _) = collect_until_saved(&mut reader, &a_str);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(fs::read_to_string(&a).unwrap(), text);
    shutdown(child, &mut stdin, &mut reader);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn test_lsp_save_header_error_writes_nothing() {
    let root = tmp_project("lsperr");
    let bin_dir = root.join(".fakebin");
    fake_norminette_ok(&bin_dir);
    let path = format!("{}:{}", bin_dir.display(), std::env::var("PATH").unwrap_or_default());
    // login / メールが未設定
    let (child, mut stdin, mut reader) = start_lsp(&root, &path, json!({}));
    let a = root.join("a.c");
    let a_str = a.to_string_lossy().into_owned();
    save(&mut stdin, &a);
    let (notes, published, saved) = collect_until_saved(&mut reader, &a_str);
    let err = notes.iter().find(|n| n["method"] == "$/c42checker/headerError").expect("headerError が来る");
    assert!(err["params"]["message"].as_str().unwrap().contains("設定されていません"));
    assert_eq!(fs::read_to_string(&a).unwrap(), OK_C, "何も書かない");
    let diags = published.unwrap();
    let h: Vec<&Value> = diags.as_array().unwrap().iter().filter(|d| d["source"] == "c42checker (header)").collect();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0]["severity"], 1, "エラーの波線");
    assert_eq!(h[0]["range"]["start"]["line"], 0);
    assert!(saved["count"].as_u64().unwrap() >= 1);
    shutdown(child, &mut stdin, &mut reader);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn test_lsp_missing_norminette_reports_install_guide() {
    let root = tmp_project("lspmiss");
    // norminette の無い PATH
    let (child, mut stdin, mut reader) = start_lsp(&root, "/nonexistent", json!({ "header": { "autoAdd": false } }));
    let a = root.join("a.c");
    let a_str = a.to_string_lossy().into_owned();
    save(&mut stdin, &a);
    let (_, _, saved) = collect_until_saved(&mut reader, &a_str);
    assert_eq!(saved["missingTools"], json!(["norminette"]));
    // 導入手順のコマンド
    send_lsp(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 5, "method": "workspace/executeCommand", "params": { "command": "c42checker.installGuide", "arguments": [{ "tools": ["norminette"] }] } }),
    );
    let res = loop {
        let m = read_lsp(&mut reader);
        if m["id"] == 5 {
            break m;
        }
    };
    assert_eq!(res["result"]["tools"], json!(["norminette"]));
    assert!(res["result"]["text"].as_str().unwrap().contains("pipx install norminette"));
    shutdown(child, &mut stdin, &mut reader);
    let _ = fs::remove_dir_all(&root);
}
