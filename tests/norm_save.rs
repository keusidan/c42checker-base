#![cfg(unix)]
//! 保存時の自動検査 (norminette + Norm (*) 規則) と、ソースごとの診断の色。
//! norminette はこの環境に無いことがあるため、偽の実行ファイル (決まった出力を返す) で、呼び出し方と結果の反映を確かめる
//! (実物の norminette は未検証)。

use c42checker_base::config::{build_context, parse_settings_value};
use c42checker_base::normsave::analyze_norm_file;
use c42checker_base::types::{Context, Diag, DiagLevel, Settings, Severity};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const OK_C: &str = "#include <unistd.h>\n\nint\tmain_a(void)\n{\n\treturn (write(1, \"a\", 1));\n}\n";

/// 渡されたファイルごとに 1 件ずつ指摘を出す偽 norminette。呼ばれた引数を .norminette-args に記録する。
const NORMINETTE_NG: &str = "for f; do\necho \"$f: Error!\"\necho \"Error: TOO_MANY_LINES       (line:   3, col:   1):\tFunction has more than 25 lines\"\ndone\nexit 1";

fn tmp_project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("c42_nsave_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.c"), OK_C).unwrap();
    fs::write(dir.join("b.c"), OK_C.replace("main_a", "main_b")).unwrap();
    fs::write(dir.join("main.c"), "int main(void) { return 0; }\n").unwrap();
    dir
}

fn fake_norminette(dir: &Path, root: &Path, body: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let p = dir.join("norminette");
    let args = root.join(".norminette-args");
    fs::write(&p, format!("#!/bin/sh\necho \"$@\" >> '{}'\n{body}\n", args.display())).unwrap();
    let mut perms = fs::metadata(&p).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&p, perms).unwrap();
    p
}

fn ctx_with(root: &Path, norminette: Option<&Path>, settings: Settings) -> Context {
    let mut ctx = build_context(root.to_path_buf(), settings, Arc::new(AtomicBool::new(false)), Vec::new());
    ctx.tools.norminette = norminette.map(|p| p.to_string_lossy().into_owned());
    ctx
}

#[test]
fn test_diag_level_per_source_and_settings_parse() {
    let s = Settings::default();
    assert_eq!(
        (s.norm_severity_norminette, s.norm_severity_norm_extra_error, s.norm_severity_norm_extra_review),
        (DiagLevel::Error, DiagLevel::Warning, DiagLevel::Information)
    );
    assert!(s.norm_on_save);
    let d = |source: &str, severity: Severity| Diag {
        file: "/p/a.c".into(),
        line: 1,
        col: 1,
        severity,
        message: String::new(),
        source: source.into(),
    };
    let custom = parse_settings_value(&json!({
        "norm": { "onSave": false, "severity": { "norminette": "hint", "normExtraError": "information" } },
        "normSeverityNormExtraReview": "error",
    }));
    assert!(!custom.norm_on_save);
    assert_eq!(d("norminette", Severity::Error).level(&custom), DiagLevel::Hint);
    assert_eq!(d("normExtra", Severity::Error).level(&custom), DiagLevel::Information);
    assert_eq!(d("normExtra", Severity::Warning).level(&custom), DiagLevel::Error);
    // コンパイラなどは、重大度のまま
    assert_eq!(d("clang", Severity::Error).level(&custom), DiagLevel::Error);
    assert_eq!(d("clang", Severity::Warning).level(&custom), DiagLevel::Warning);
    assert_eq!(d("clang", Severity::Info).level(&custom), DiagLevel::Information);
    // 想定外の値は既定のまま
    let bad = parse_settings_value(&json!({ "norm": { "severity": { "norminette": "purple" } } }));
    assert_eq!(bad.norm_severity_norminette, DiagLevel::Error);
    assert_eq!(DiagLevel::Hint.lsp_severity(), 4);
}

#[test]
fn test_analyze_only_the_saved_file() {
    let root = tmp_project("one");
    let nm = fake_norminette(&root.join(".fakebin"), &root, NORMINETTE_NG);
    let ctx = ctx_with(&root, Some(&nm), Settings::default());
    let r = analyze_norm_file(&ctx, &root.join("a.c"));
    assert_eq!(r.ran, vec!["norminette", "normExtra"]);
    assert_eq!(fs::read_to_string(root.join(".norminette-args")).unwrap().trim(), "a.c");
    let nor: Vec<&Diag> = r.diags.iter().filter(|d| d.source == "norminette").collect();
    assert_eq!(nor.len(), 1);
    assert_eq!((nor[0].line, nor[0].col), (3, 1));
    assert!(r.diags.iter().any(|d| d.source == "normExtra"), "42 ヘッダが無いので Norm (*) の指摘が出る");
    assert!(r.diags.iter().all(|d| d.file == root.join("a.c").to_string_lossy()));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn test_analyze_skips_excluded_missing_tool_and_disabled_checks() {
    let root = tmp_project("skip");
    let nm = fake_norminette(&root.join(".fakebin"), &root, NORMINETTE_NG);
    let ctx = ctx_with(&root, Some(&nm), Settings::default());
    // 除外 (既定: main.c): norminette を起動しない
    let r = analyze_norm_file(&ctx, &root.join("main.c"));
    assert!(r.diags.is_empty() && r.ran.is_empty());
    assert!(r.notes[0].contains("対象外"));
    assert!(!root.join(".norminette-args").exists());
    // norminette が無い
    let r = analyze_norm_file(&ctx_with(&root, None, Settings::default()), &root.join("a.c"));
    assert_eq!(r.ran, vec!["normExtra"]);
    assert!(r.notes.iter().any(|n| n.starts_with("norminette: 見つからない")));
    // ビューでチェックを外している
    let mut s = Settings::default();
    s.checks.insert(c42checker_base::types::StepId::Norminette, false);
    s.checks.insert(c42checker_base::types::StepId::NormExtra, false);
    let r = analyze_norm_file(&ctx_with(&root, Some(&nm), s), &root.join("a.c"));
    assert!(r.ran.is_empty() && r.diags.is_empty() && r.notes.len() == 2);
    assert!(!root.join(".norminette-args").exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn test_analyze_never_rewrites_files() {
    let root = tmp_project("norewrite");
    let text = "#include <stdio.h>\n#include <unistd.h>\n\nint\tmain_a(void)\n{\n\treturn (write(1, \"a\", 1));\n}\n";
    fs::write(root.join("a.c"), text).unwrap();
    let nm = fake_norminette(&root.join(".fakebin"), &root, "exit 0");
    let mut s = Settings::default();
    s.norm_extra_remove_unused_includes = true;
    let r = analyze_norm_file(&ctx_with(&root, Some(&nm), s), &root.join("a.c"));
    assert_eq!(fs::read_to_string(root.join("a.c")).unwrap(), text);
    assert!(r.diags.iter().any(|d| d.message.contains("unused-include")), "未使用の include は指摘する (消さない)");
    let _ = fs::remove_dir_all(&root);
}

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

/// `$/c42checker/normSaved` が来るまでに受け取った publishDiagnostics (a.c の分) を返す
fn wait_norm_saved(reader: &mut BufReader<impl Read>, file: &str) -> (Option<Value>, Value) {
    let mut published = None;
    loop {
        let m = read_lsp(reader);
        match m["method"].as_str() {
            Some("textDocument/publishDiagnostics") if m["params"]["uri"] == format!("file://{file}") => {
                published = Some(m["params"]["diagnostics"].clone());
            }
            Some("$/c42checker/normSaved") => return (published, m["params"].clone()),
            _ => {}
        }
    }
}

#[test]
fn test_lsp_did_save_publishes_per_source_severity_and_clears_on_fix() {
    let root = tmp_project("lsp");
    let bin_dir = root.join(".fakebin");
    // ファイルに BAD があれば指摘する偽 norminette (保存のたびに内容で出力が変わる)
    fake_norminette(
        &bin_dir,
        &root,
        "for f; do\nif grep -q BAD \"$f\"; then echo \"$f: Error!\"; echo \"Error: TOO_MANY_LINES       (line:   2, col:   1):\tx\"; exit 1; fi\necho \"$f: OK!\"\ndone\nexit 0",
    );
    let path = format!("{}:{}", bin_dir.display(), std::env::var("PATH").unwrap_or_default());
    let mut child = Command::new(env!("CARGO_BIN_EXE_c42checker-lsp"))
        .env("PATH", path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id();
    // 応答が返らない不具合でテストが固まらないための見張り
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(90));
        let _ = Command::new("kill").arg("-9").arg(pid.to_string()).status();
    });
    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let root_uri = format!("file://{}", root.display());
    send_lsp(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "rootUri": root_uri,
            "capabilities": {},
            "initializationOptions": { "norm": { "severity": { "norminette": "information" } } }
        } }),
    );
    let init = read_lsp(&mut reader);
    assert_eq!(init["result"]["capabilities"]["textDocumentSync"]["save"]["includeText"], false);
    send_lsp(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));

    let a = root.join("a.c");
    let a_str = a.to_string_lossy().into_owned();
    let a_uri = format!("file://{a_str}");
    fs::write(&a, format!("{OK_C}/* BAD */\n")).unwrap();
    send_lsp(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "textDocument/didSave", "params": { "textDocument": { "uri": a_uri } } }));
    let (published, saved) = wait_norm_saved(&mut reader, &a_str);
    let diags = published.expect("保存したファイルの診断が publish される");
    let nor: Vec<&Value> = diags.as_array().unwrap().iter().filter(|d| d["source"] == "c42checker (norminette)").collect();
    assert_eq!(nor.len(), 1);
    assert_eq!(nor[0]["severity"], 3, "設定 norm.severity.norminette = information が反映される");
    let extra: Vec<&Value> = diags.as_array().unwrap().iter().filter(|d| d["source"] == "c42checker (normExtra)").collect();
    assert!(!extra.is_empty());
    assert!(extra.iter().all(|d| d["severity"] == 2 || d["severity"] == 3), "Norm (*) の error = warning / review = information (既定)");
    assert_eq!(saved["count"].as_u64().unwrap() as usize, diags.as_array().unwrap().len());

    // 直して保存し直しても、Norm (*) の 42 ヘッダの指摘は残る。norminette の波線だけが消える
    fs::write(&a, OK_C).unwrap();
    send_lsp(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "textDocument/didSave", "params": { "textDocument": { "uri": a_uri } } }));
    let (published, _) = wait_norm_saved(&mut reader, &a_str);
    let diags = published.unwrap();
    assert!(diags.as_array().unwrap().iter().all(|d| d["source"] != "c42checker (norminette)"));

    // 対象外 (main.c) の保存は、何も publish せず normSaved だけが来る
    let main_uri = format!("file://{}", root.join("main.c").display());
    send_lsp(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "textDocument/didSave", "params": { "textDocument": { "uri": main_uri } } }));
    let (_, saved) = wait_norm_saved(&mut reader, &root.join("main.c").to_string_lossy());
    assert_eq!(saved["count"], 0);
    assert!(saved["notes"][0].as_str().unwrap().contains("対象外"));

    send_lsp(&mut stdin, &json!({ "jsonrpc": "2.0", "id": 9, "method": "shutdown", "params": null }));
    let _ = read_lsp(&mut reader);
    send_lsp(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "exit", "params": null }));
    assert!(child.wait().unwrap().success());
    let _ = fs::remove_dir_all(&root);
}
