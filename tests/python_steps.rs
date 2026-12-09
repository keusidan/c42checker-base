use c42checker_base::config::build_context;
use c42checker_base::parse::{parse_flake8, parse_mypy};
use c42checker_base::pipeline::{run_pipeline, NoopHooks, PipelineRequest};
use c42checker_base::steps::run_step_by_id;
use c42checker_base::types::{Context, Settings, Severity, StepId, StepStatus};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn tmp_project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("c42_py_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ctx_for(root: &Path) -> Context {
    build_context(
        root.to_path_buf(),
        Settings::default(),
        Arc::new(AtomicBool::new(false)),
        Vec::new(),
    )
}

fn have(tool: &str) -> bool {
    c42checker_base::tools::find_on_path(tool, &c42checker_base::tools::effective_env_path()).is_some()
}

#[test]
fn test_parse_flake8() {
    let d = parse_flake8(
        "/p/a.py:3:1: F401 'os' imported but unused\n/p/a.py:9:80: E501 line too long (92 > 79 characters)\nnoise\n",
        Path::new("/p"),
    );
    assert_eq!(d.len(), 2);
    assert_eq!(d[0].file, "/p/a.py");
    assert_eq!((d[0].line, d[0].col), (3, 1));
    assert_eq!(d[0].severity, Severity::Error);
    assert!(d[0].message.starts_with("F401"));
    // 相対パスは base_dir で解決される
    let r = parse_flake8("a.py:1:1: W391 blank line at end of file\n", Path::new("/p"));
    assert_eq!(r[0].file, "/p/a.py");
}

#[test]
fn test_parse_mypy() {
    let out = "a.py:3:5: error: Function is missing a return type annotation  [no-untyped-def]\n\
               a.py:3:5: note: Use \"-> None\" if function does not return a value\n\
               b.py:7: error: Incompatible types  [assignment]\n\
               Found 2 errors\n";
    let d = parse_mypy(out, Path::new("/p"));
    assert_eq!(d.len(), 3);
    assert_eq!(d[0].file, "/p/a.py");
    assert_eq!((d[0].line, d[0].col), (3, 5));
    assert_eq!(d[0].severity, Severity::Error);
    assert_eq!(d[1].severity, Severity::Info);
    // 桁が無い行は 1 桁目にする
    assert_eq!((d[2].line, d[2].col), (7, 1));
}

#[test]
fn test_python_only_project_skips_c_steps_and_python_steps_skip_without_py() {
    let root = tmp_project("skip");
    fs::write(root.join("a.py"), "x: int = 1\n").unwrap();
    let ctx = ctx_for(&root);
    assert_eq!(ctx.py_sources.len(), 1);
    assert_eq!(run_step_by_id(&ctx, StepId::Valgrind).status, StepStatus::Skip);
    assert_eq!(run_step_by_id(&ctx, StepId::Norminette).status, StepStatus::Skip);

    let empty = tmp_project("skip_empty");
    let ctx2 = ctx_for(&empty);
    for id in [StepId::Autotyping, StepId::Flake8, StepId::Mypy] {
        assert_eq!(run_step_by_id(&ctx2, id).status, StepStatus::Skip, "{id:?}");
    }
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&empty);
}

#[test]
fn test_flake8_and_mypy_real_tools() {
    assert!(have("flake8") && have("mypy"), "flake8 / mypy が PATH にありません");
    let root = tmp_project("real");
    fs::write(
        root.join("bad.py"),
        "import os\n\n\ndef add(a, b):\n    return a + b\n",
    )
    .unwrap();
    let ctx = ctx_for(&root);

    let fl = run_step_by_id(&ctx, StepId::Flake8);
    assert_eq!(fl.status, StepStatus::Fail);
    assert!(fl.diags.iter().any(|d| d.message.starts_with("F401") && d.line == 1));

    let my = run_step_by_id(&ctx, StepId::Mypy);
    assert_eq!(my.status, StepStatus::Fail, "strict では注釈が無い関数は error");
    assert!(my
        .diags
        .iter()
        .any(|d| d.severity == Severity::Error && d.message.contains("no-untyped-def")));

    // 注釈を付けて import を消せば両方 pass
    fs::write(
        root.join("bad.py"),
        "def add(a: int, b: int) -> int:\n    return a + b\n",
    )
    .unwrap();
    let ctx = ctx_for(&root);
    assert_eq!(run_step_by_id(&ctx, StepId::Flake8).status, StepStatus::Pass);
    assert_eq!(run_step_by_id(&ctx, StepId::Mypy).status, StepStatus::Pass);

    // python.strict を OFF にすると注釈無しでも通る
    fs::write(root.join("bad.py"), "def add(a, b):\n    return a + b\n").unwrap();
    let mut s = Settings::default();
    s.python_strict = false;
    let ctx = build_context(root.clone(), s, Arc::new(AtomicBool::new(false)), Vec::new());
    assert_eq!(run_step_by_id(&ctx, StepId::Mypy).status, StepStatus::Pass);

    // python.exclude で対象から外す
    let mut s = Settings::default();
    s.python_exclude = vec!["bad.py".to_string()];
    let ctx = build_context(root.clone(), s, Arc::new(AtomicBool::new(false)), Vec::new());
    assert_eq!(run_step_by_id(&ctx, StepId::Flake8).status, StepStatus::Skip);
    let _ = fs::remove_dir_all(&root);
}

fn fake_tool(dir: &Path, name: &str, body: &str) -> String {
    let p = dir.join(name);
    fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    let mut perms = fs::metadata(&p).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&p, perms).unwrap();
    p.to_string_lossy().into_owned()
}

#[test]
fn test_autotyping_backup_restore_and_dirty_skip() {
    let root = tmp_project("auto");
    let bindir = tmp_project("auto_bin");
    let src = "def f():\n    pass\n";
    fs::write(root.join("a.py"), src).unwrap();

    // 成功する偽 autotyping: 最後の引数 (ファイル) に `-> None` を挿入する
    let ok = fake_tool(&bindir, "autotyping_ok", r#"for last; do :; done; sed 's/def f():/def f() -> None:/' "$last" > "$last.tmp" && mv "$last.tmp" "$last"; echo "Finished codemodding 1 files!" >&2"#);
    let mut ctx = ctx_for(&root);
    ctx.tools.autotyping = Some(ok);
    let r = run_step_by_id(&ctx, StepId::Autotyping);
    assert_eq!(r.status, StepStatus::Pass);
    assert!(fs::read_to_string(root.join("a.py")).unwrap().contains("-> None"));
    let bak = fs::read_to_string(root.join(".c42checker/autotyping-backup/a.py")).unwrap();
    assert_eq!(bak, src);

    // 書き換えた後に失敗する偽 autotyping: 元に戻る
    fs::write(root.join("a.py"), src).unwrap();
    let ng = fake_tool(&bindir, "autotyping_ng", r#"for last; do :; done; sed 's/def f():/def f() -> BROKEN:/' "$last" > "$last.tmp" && mv "$last.tmp" "$last"; exit 1"#);
    let mut ctx = ctx_for(&root);
    ctx.tools.autotyping = Some(ng);
    let r = run_step_by_id(&ctx, StepId::Autotyping);
    assert_eq!(r.status, StepStatus::Fail);
    assert_eq!(fs::read_to_string(root.join("a.py")).unwrap(), src);

    // 未保存の変更があるファイルは触らず skip
    let mut ctx = build_context(
        root.clone(),
        Settings::default(),
        Arc::new(AtomicBool::new(false)),
        vec![root.join("a.py")],
    );
    ctx.tools.autotyping = ctx.tools.autotyping.clone().or(Some("/bin/false".to_string()));
    assert_eq!(run_step_by_id(&ctx, StepId::Autotyping).status, StepStatus::Skip);
    assert_eq!(fs::read_to_string(root.join("a.py")).unwrap(), src);
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&bindir);
}

#[test]
fn test_pipeline_runs_autotyping_before_checkers() {
    assert!(have("flake8") && have("mypy"));
    let root = tmp_project("pipe");
    let bindir = tmp_project("pipe_bin");
    fs::write(root.join("a.py"), "def f():\n    pass\n").unwrap();
    let ok = fake_tool(&bindir, "autotyping_ok", r#"for last; do :; done; sed 's/def f():/def f() -> None:/' "$last" > "$last.tmp" && mv "$last.tmp" "$last""#);
    let mut ctx = ctx_for(&root);
    ctx.tools.autotyping = Some(ok);
    let report = run_pipeline(
        &ctx,
        &PipelineRequest {
            selected: vec![StepId::Mypy, StepId::Flake8, StepId::Autotyping],
            debug_build: false,
            debug_build_only: false,
        },
        &mut NoopHooks,
    );
    let ids: Vec<&str> = report.results.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, vec!["prepare", "autotyping", "flake8", "mypy"]);
    // 注釈を挿入した後なので strict の mypy も通る
    assert!(report.ok, "{:#?}", report.stopped_at);
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&bindir);
}
