use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StepId {
    CFormatter,
    Autotyping,
    Norminette,
    NormExtra,
    Makefile,
    Warnings,
    ClangTidy,
    ScanBuild,
    GccAnalyzer,
    AsanUbsan,
    Tsan,
    Msan,
    Valgrind,
    Leaks,
    Cbmc,
    FramaC,
    Flake8,
    Mypy,
}

impl StepId {
    pub const ALL: [StepId; 18] = [
        StepId::CFormatter,
        StepId::Autotyping,
        StepId::Norminette,
        StepId::NormExtra,
        StepId::Makefile,
        StepId::Warnings,
        StepId::ClangTidy,
        StepId::ScanBuild,
        StepId::GccAnalyzer,
        StepId::Flake8,
        StepId::Mypy,
        StepId::AsanUbsan,
        StepId::Tsan,
        StepId::Msan,
        StepId::Valgrind,
        StepId::Leaks,
        StepId::Cbmc,
        StepId::FramaC,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            StepId::CFormatter => "cFormatter",
            StepId::Autotyping => "autotyping",
            StepId::Norminette => "norminette",
            StepId::NormExtra => "normExtra",
            StepId::Makefile => "makefile",
            StepId::Warnings => "warnings",
            StepId::ClangTidy => "clangTidy",
            StepId::ScanBuild => "scanBuild",
            StepId::GccAnalyzer => "gccAnalyzer",
            StepId::AsanUbsan => "asanUbsan",
            StepId::Tsan => "tsan",
            StepId::Msan => "msan",
            StepId::Valgrind => "valgrind",
            StepId::Leaks => "leaks",
            StepId::Cbmc => "cbmc",
            StepId::FramaC => "framaC",
            StepId::Flake8 => "flake8",
            StepId::Mypy => "mypy",
        }
    }

    pub fn from_str_id(s: &str) -> Option<StepId> {
        Self::ALL.iter().copied().find(|id| id.as_str() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            StepId::CFormatter => "c_formatter_42 (整形)",
            StepId::Autotyping => "autotyping (型注釈の自動挿入)",
            StepId::Norminette => "norminette",
            StepId::NormExtra => "Norm (*) 規則",
            StepId::Makefile => "Makefile (Norm III.11)",
            StepId::Warnings => "警告強化ビルド (clang)",
            StepId::ClangTidy => "clang-tidy",
            StepId::ScanBuild => "scan-build",
            StepId::GccAnalyzer => "gcc -fanalyzer",
            StepId::AsanUbsan => "ASan + UBSan",
            StepId::Tsan => "ThreadSanitizer",
            StepId::Msan => "MemorySanitizer",
            StepId::Valgrind => "valgrind",
            StepId::Leaks => "leaks (macOS)",
            StepId::Cbmc => "cbmc",
            StepId::FramaC => "frama-c",
            StepId::Flake8 => "flake8 (Python)",
            StepId::Mypy => "mypy (Python 型検査)",
        }
    }

    /// Python 向けのステップか。C / C++ 向けのステップは false。
    pub fn is_python(self) -> bool {
        matches!(self, StepId::Autotyping | StepId::Flake8 | StepId::Mypy)
    }

    pub fn stage(self) -> u8 {
        match self {
            StepId::CFormatter
            | StepId::Norminette
            | StepId::NormExtra
            | StepId::Makefile
            | StepId::Warnings
            | StepId::ClangTidy
            | StepId::ScanBuild
            | StepId::GccAnalyzer
            | StepId::Autotyping
            | StepId::Flake8
            | StepId::Mypy => 1,
            StepId::AsanUbsan
            | StepId::Tsan
            | StepId::Msan
            | StepId::Valgrind
            | StepId::Leaks
            | StepId::Cbmc
            | StepId::FramaC => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepStatus {
    Pass,
    Fail,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// 波線の色の段階。LSP の DiagnosticSeverity (1..4) に対応し、エディタのテーマの色になる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiagLevel {
    Error,
    Warning,
    Information,
    Hint,
}

impl DiagLevel {
    pub fn lsp_severity(self) -> u8 {
        match self {
            DiagLevel::Error => 1,
            DiagLevel::Warning => 2,
            DiagLevel::Information => 3,
            DiagLevel::Hint => 4,
        }
    }

    pub fn from_str_id(s: &str) -> Option<Self> {
        match s {
            "error" => Some(DiagLevel::Error),
            "warning" => Some(DiagLevel::Warning),
            "information" => Some(DiagLevel::Information),
            "hint" => Some(DiagLevel::Hint),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FailFast {
    Stage,
    Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompdbSource {
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "files")]
    Files,
    #[serde(rename = "make-n")]
    MakeN,
    #[serde(rename = "clang-MJ")]
    ClangMj,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diag {
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub severity: Severity,
    pub message: String,
    pub source: String,
}

impl Diag {
    /// norm 系 (norminette / Norm (*)) の診断か
    pub fn is_norm(&self) -> bool {
        self.source == "norminette" || self.source == "normExtra" || self.source == "header"
    }

    /// 波線の色の段階。norm 系はソースごとに設定の色 (norminette / Norm (*) の error / review)、
    /// それ以外 (コンパイラなど) は重大度のまま。
    pub fn level(&self, s: &Settings) -> DiagLevel {
        match self.source.as_str() {
            "norminette" => s.norm_severity_norminette,
            "normExtra" => {
                if self.severity == Severity::Error {
                    s.norm_severity_norm_extra_error
                } else {
                    s.norm_severity_norm_extra_review
                }
            }
            _ => match self.severity {
                Severity::Error => DiagLevel::Error,
                Severity::Warning => DiagLevel::Warning,
                Severity::Info => DiagLevel::Information,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepOutcome {
    pub status: StepStatus,
    pub diags: Vec<Diag>,
    pub log: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// 未インストールのために skip したツール (導入手順の案内に使う。Tools のキー名)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing_tool: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepResult {
    pub id: String,
    pub label: String,
    pub stage: u8,
    pub ms: u64,
    pub status: StepStatus,
    pub diags: Vec<Diag>,
    pub log: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing_tool: Option<String>,
}

impl StepResult {
    pub fn from_outcome(id: impl Into<String>, label: impl Into<String>, stage: u8, ms: u64, out: StepOutcome) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            stage,
            ms,
            status: out.status,
            diags: out.diags,
            log: out.log,
            reason: out.reason,
            hint: out.hint,
            missing_tool: out.missing_tool,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub target_dir: String,
    pub include_paths: Vec<String>,
    pub run_args: Vec<String>,
    pub use_make_check_target: bool,
    pub ignore_makefile: bool,
    pub fail_fast: FailFast,
    #[serde(rename = "minFreeSpaceMB")]
    pub min_free_space_mb: u64,
    #[serde(rename = "workDirMaxMB")]
    pub work_dir_max_mb: u64,
    pub run_timeout_sec: u64,
    pub static_timeout_sec: u64,
    pub main_file: String,
    pub compdb_include_main: bool,
    pub compdb_source: CompdbSource,
    pub debug_sanitizer: bool,
    pub proto_header: String,
    pub proto_source_dir: String,
    pub proto_sync_on_run: bool,
    pub proto_sync_on_save: bool,
    pub proto_skip_existing: bool,
    pub proto_update_existing: bool,
    pub norminette_ignore_parameter_errors: bool,
    pub norm_exclude: Vec<String>,
    pub norm_extra_disable: Vec<String>,
    pub norm_extra_review_as_fail: bool,
    pub norm_extra_remove_unused_includes: bool,
    pub norm_extra_detect_duplicate_includes: bool,
    pub norm_extra_check_parameter_names: bool,
    pub norm_extra_short_names: Vec<String>,
    /// .c / .h の保存時に 42 ヘッダが無ければ、先頭に自動で追加する (login / メールは header_user / header_mail。未設定・不正ならエラーにして何も書かない)
    pub header_auto_add: bool,
    pub header_user: String,
    pub header_mail: String,
    /// .c / .h の保存時に、そのファイルだけを norminette と Norm (*) 規則で検査して診断を更新する
    pub norm_on_save: bool,
    /// 診断の色 (ソースごと)。norminette / Norm (*) の error / Norm (*) の review
    pub norm_severity_norminette: DiagLevel,
    pub norm_severity_norm_extra_error: DiagLevel,
    pub norm_severity_norm_extra_review: DiagLevel,
    pub python_strict: bool,
    pub python_exclude: Vec<String>,
    pub python_autotyping_profile: String,
    pub python_autotyping_guess_names: bool,
    pub compile_cflags: Vec<String>,
    pub compile_ldflags: Vec<String>,
    pub compile_libs: Vec<String>,
    pub compile_warning_flags: Vec<String>,
    pub compile_per_step: HashMap<StepId, Vec<String>>,
    pub clang_tidy_checks: String,
    pub valgrind_args: Vec<String>,
    pub checks: HashMap<StepId, bool>,
}

pub fn default_checks() -> HashMap<StepId, bool> {
    let mut m = HashMap::new();
    m.insert(StepId::CFormatter, false);
    m.insert(StepId::Autotyping, false);
    m.insert(StepId::Flake8, true);
    m.insert(StepId::Mypy, true);
    m.insert(StepId::Norminette, true);
    m.insert(StepId::NormExtra, true);
    m.insert(StepId::Makefile, true);
    m.insert(StepId::Warnings, true);
    m.insert(StepId::ClangTidy, true);
    m.insert(StepId::ScanBuild, true);
    m.insert(StepId::GccAnalyzer, true);
    m.insert(StepId::AsanUbsan, true);
    m.insert(StepId::Tsan, false);
    m.insert(StepId::Msan, false);
    m.insert(StepId::Valgrind, true);
    m.insert(StepId::Leaks, false);
    m.insert(StepId::Cbmc, false);
    m.insert(StepId::FramaC, false);
    m
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            target_dir: ".".to_string(),
            include_paths: Vec::new(),
            run_args: Vec::new(),
            use_make_check_target: false,
            ignore_makefile: false,
            fail_fast: FailFast::Stage,
            min_free_space_mb: 200,
            work_dir_max_mb: 100,
            run_timeout_sec: 10,
            static_timeout_sec: 120,
            main_file: String::new(),
            compdb_include_main: true,
            compdb_source: CompdbSource::Auto,
            debug_sanitizer: false,
            proto_header: String::new(),
            proto_source_dir: String::new(),
            proto_sync_on_run: false,
            proto_sync_on_save: false,
            proto_skip_existing: true,
            proto_update_existing: true,
            norminette_ignore_parameter_errors: false,
            norm_exclude: vec!["main.c".to_string()],
            norm_extra_disable: Vec::new(),
            norm_extra_review_as_fail: false,
            norm_extra_remove_unused_includes: false,
            norm_extra_detect_duplicate_includes: false,
            norm_extra_check_parameter_names: true,
            norm_extra_short_names: vec!["i", "j", "k", "c", "n", "s"]
                .into_iter()
                .map(String::from)
                .collect(),
            header_auto_add: true,
            header_user: String::new(),
            header_mail: String::new(),
            norm_on_save: true,
            norm_severity_norminette: DiagLevel::Error,
            norm_severity_norm_extra_error: DiagLevel::Warning,
            norm_severity_norm_extra_review: DiagLevel::Information,
            python_strict: true,
            python_exclude: Vec::new(),
            python_autotyping_profile: "safe".to_string(),
            python_autotyping_guess_names: false,
            compile_cflags: Vec::new(),
            compile_ldflags: Vec::new(),
            compile_libs: Vec::new(),
            compile_warning_flags: vec!["-Wall", "-Wextra", "-Werror", "-Wshadow", "-Wconversion"]
                .into_iter()
                .map(String::from)
                .collect(),
            compile_per_step: HashMap::new(),
            clang_tidy_checks: "clang-analyzer-*,bugprone-*,-bugprone-easily-swappable-parameters".to_string(),
            valgrind_args: vec!["--leak-check=full", "--show-leak-kinds=all", "--track-fds=yes"]
                .into_iter()
                .map(String::from)
                .collect(),
            checks: default_checks(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tools {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tidy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scan_build: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gcc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valgrind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leaks: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub norminette: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub make: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cbmc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frama_c: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ctags: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub c_formatter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setarch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flake8: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mypy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autotyping: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Context {
    pub root: PathBuf,
    pub target_root: PathBuf,
    pub work_dir: PathBuf,
    pub settings: Settings,
    pub tools: Tools,
    pub sources: Vec<PathBuf>,
    pub headers: Vec<PathBuf>,
    pub py_sources: Vec<PathBuf>,
    pub include_dirs: Vec<PathBuf>,
    pub has_main: bool,
    pub main_file: Option<PathBuf>,
    pub has_makefile: bool,
    pub cancelled: Arc<AtomicBool>,
    pub dirty_files: Vec<PathBuf>,
}

impl Context {
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn is_file_dirty(&self, abs: &std::path::Path) -> bool {
        self.dirty_files.iter().any(|p| p == abs)
    }
}
