//! 未インストールのツールの導入手順 (案内用の文章)。コマンドは、この環境では実行して確かめていない
//! (パッケージ名やコマンドは各ツールの公式の案内に沿っているが、OS やバージョンで変わりうる)。

use crate::tools::step_tool_name;
use crate::types::{Settings, StepId, Tools};

pub struct ToolGuide {
    pub key: &'static str,
    pub name: &'static str,
    pub purpose: &'static str,
    pub linux: &'static [&'static str],
    pub macos: &'static [&'static str],
    pub note: Option<&'static str>,
    /// pipx で入れるツールか (pipx 自体の導入手順を添える)
    pub pipx: bool,
}

const PIPX_LINUX: [&str; 3] = [
    "sudo apt install pipx   (Arch: sudo pacman -S python-pipx)",
    "pipx ensurepath",
    "ターミナルとエディタを開き直す (PATH を反映するため)",
];
const PIPX_MACOS: [&str; 3] = ["brew install pipx", "pipx ensurepath", "ターミナルとエディタを開き直す (PATH を反映するため)"];

pub const TOOL_GUIDES: &[ToolGuide] = &[
    ToolGuide { key: "cc", name: "clang", purpose: "警告強化ビルド・sanitizer・構文チェックのコンパイラ", linux: &["Debian / Ubuntu: sudo apt install clang", "Arch: sudo pacman -S clang"], macos: &["xcode-select --install   (Apple clang。または brew install llvm)"], note: None, pipx: false },
    ToolGuide { key: "tidy", name: "clang-tidy", purpose: "静的解析 (clang-tidy)", linux: &["Debian / Ubuntu: sudo apt install clang-tidy", "Arch: sudo pacman -S clang"], macos: &["brew install llvm"], note: Some("Homebrew の llvm は PATH に入らないことがあります。c42checker は /opt/homebrew/opt/llvm/bin などを自動で探します"), pipx: false },
    ToolGuide { key: "scanBuild", name: "scan-build", purpose: "静的解析 (clang static analyzer)", linux: &["Debian / Ubuntu: sudo apt install clang-tools", "Arch: sudo pacman -S clang-analyzer"], macos: &["brew install llvm"], note: None, pipx: false },
    ToolGuide { key: "gcc", name: "GNU gcc", purpose: "gcc -fanalyzer (GCC 10 以降が必要)", linux: &["Debian / Ubuntu: sudo apt install gcc", "Arch: sudo pacman -S gcc"], macos: &["brew install gcc"], note: Some("macOS の /usr/bin/gcc は Apple clang のため使えません (Homebrew の gcc-NN が必要)"), pipx: false },
    ToolGuide { key: "valgrind", name: "valgrind", purpose: "メモリ検査 (動的)", linux: &["Debian / Ubuntu: sudo apt install valgrind", "Arch: sudo pacman -S valgrind"], macos: &["valgrind は macOS (特に Apple Silicon) で動かないことが多いです。代わりに「leaks (macOS)」を有効にし、valgrind のチェックを外してください"], note: None, pipx: false },
    ToolGuide { key: "leaks", name: "leaks (macOS)", purpose: "macOS 標準のメモリリーク検査", linux: &["Linux には無いツールです。valgrind を使ってください"], macos: &["xcode-select --install"], note: None, pipx: false },
    ToolGuide { key: "norminette", name: "norminette", purpose: "Norm の検査 (.c / .h)", linux: &["pipx install norminette"], macos: &["pipx install norminette"], note: Some("校舎では標準で入っています。自分の機では pipx で入れます"), pipx: true },
    ToolGuide { key: "make", name: "make", purpose: "Makefile のビルドと検査", linux: &["Debian / Ubuntu: sudo apt install make", "Arch: sudo pacman -S make"], macos: &["xcode-select --install"], note: None, pipx: false },
    ToolGuide { key: "cbmc", name: "cbmc", purpose: "有界モデル検査 (既定 OFF)", linux: &["Debian / Ubuntu: sudo apt install cbmc"], macos: &["brew install cbmc"], note: Some("ネイティブ版のみ対応です (Docker image は使いません)"), pipx: false },
    ToolGuide { key: "framaC", name: "Frama-C", purpose: "形式検証 (既定 OFF)", linux: &["Debian / Ubuntu: sudo apt install frama-c", "または opam: opam install frama-c"], macos: &["brew install frama-c   (無ければ opam install frama-c)"], note: Some("公式: https://frama-c.com/html/get-frama-c.html。ネイティブ版のみ対応です"), pipx: false },
    ToolGuide { key: "ctags", name: "universal-ctags", purpose: "ヘッダへのプロトタイプ同期", linux: &["Debian / Ubuntu: sudo apt install universal-ctags", "Arch: sudo pacman -S ctags"], macos: &["brew install universal-ctags"], note: Some("Universal Ctags が必要です (BSD 版の ctags は使えません)"), pipx: false },
    ToolGuide { key: "setarch", name: "setarch", purpose: "TSan / MSan を ASLR 無効で起動する", linux: &["util-linux に含まれます: sudo apt install util-linux"], macos: &["macOS には無く、不要です"], note: None, pipx: false },
    ToolGuide { key: "cFormatter", name: "c_formatter_42", purpose: "norminette の前の自動整形", linux: &["pipx install c-formatter-42"], macos: &["pipx install c-formatter-42"], note: None, pipx: true },
    ToolGuide { key: "flake8", name: "flake8", purpose: "Python の静的検査", linux: &["pipx install flake8"], macos: &["pipx install flake8"], note: None, pipx: true },
    ToolGuide { key: "mypy", name: "mypy", purpose: "Python の型検査", linux: &["pipx install mypy"], macos: &["pipx install mypy"], note: None, pipx: true },
    ToolGuide { key: "autotyping", name: "autotyping", purpose: "Python の型注釈を静的に自動挿入 (LibCST ベース。コードは実行しない)", linux: &["pipx install autotyping"], macos: &["pipx install autotyping"], note: None, pipx: true },
];

/// 未インストールのツールの導入手順 (標準出力・ウィンドウに出す文章)。macOS 以外は Linux の手順を出す。
pub fn install_guide(keys: &[String], macos: bool) -> String {
    let mut uniq: Vec<&ToolGuide> = Vec::new();
    for k in keys {
        if let Some(g) = TOOL_GUIDES.iter().find(|g| g.key == k) {
            if !uniq.iter().any(|u| u.key == g.key) {
                uniq.push(g);
            }
        }
    }
    if uniq.is_empty() {
        return "未インストールのツールはありません。\n".to_string();
    }
    let os = if macos { "macOS" } else { "Linux" };
    let mut out = format!("── 必要なツールの導入手順 ({os}) ──\n");
    out.push_str(&format!(
        "次の {} 個のツールが見つかりませんでした。入れると、skip されていた項目が実行できるようになります。\n",
        uniq.len()
    ));
    for (i, g) in uniq.iter().enumerate() {
        out.push_str(&format!("\n{}. {} — {}\n", i + 1, g.name, g.purpose));
        for line in if macos { g.macos } else { g.linux } {
            out.push_str(&format!("     $ {line}\n"));
        }
        if let Some(n) = g.note {
            out.push_str(&format!("     ({n})\n"));
        }
    }
    if uniq.iter().any(|g| g.pipx) {
        out.push_str("\n[pipx が無い場合] pip 系のツールは pipx で入れます (https://pipx.pypa.io/stable/installation/):\n");
        for (i, l) in (if macos { PIPX_MACOS } else { PIPX_LINUX }).iter().enumerate() {
            out.push_str(&format!("     {}) {l}\n", i + 1));
        }
    }
    out.push_str("\n入れたあとは、もう一度 c42checker を実行してください (ツールは実行のたびに探し直します)。\n");
    out
}

/// チェックを入れている項目が使うツールのうち、見つかっていないもの。
pub fn missing_for_checks(settings: &Settings, tools: &Tools) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for id in StepId::ALL {
        if !settings.checks.get(&id).copied().unwrap_or(false) {
            continue;
        }
        if let Some(k) = step_tool_name(id) {
            if crate::tools::tool_path(tools, k).is_none() && !keys.iter().any(|x| x == k) {
                keys.push(k.to_string());
            }
        }
    }
    keys
}

pub fn is_macos() -> bool {
    cfg!(target_os = "macos")
}
