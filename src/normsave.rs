//! .c / .h を保存したときの自動検査。保存したファイル 1 つだけを、norminette と Norm (*) 規則で検査する
//! (静的解析のみ。コンパイル・実行はしない)。通常の実行と同じ対象 (`normExclude` を除いた .c / .h) と同じ検査を使う。
//! ファイルは書き換えない (`normExtra.removeUnusedIncludes` が ON でも、保存のたびに include を消さない)。
//! ビューで OFF にしている検査 (`checks`) は実行しない。

use crate::normextra::run_norm_extra;
use crate::steps::{norm_targets, run_norminette_on};
use crate::types::{Context, Diag, StepId};
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct NormSaveResult {
    pub file: String,
    /// そのファイルについての指摘。空なら、そのファイルの norm 系の診断を消す
    pub diags: Vec<Diag>,
    /// 実行した検査 ("norminette" / "normExtra")
    pub ran: Vec<&'static str>,
    /// 検査できなかった理由 (対象外・ツール無し・タイムアウトなど)
    pub notes: Vec<String>,
    /// 未インストールのために実行できなかったツール (導入手順の案内に使う)
    pub missing_tools: Vec<String>,
}

fn same_file(a: &str, b: &Path) -> bool {
    Path::new(a) == b
}

pub fn analyze_norm_file(ctx: &Context, file: &Path) -> NormSaveResult {
    let abs: PathBuf = if file.is_absolute() { file.to_path_buf() } else { ctx.root.join(file) };
    let mut result = NormSaveResult {
        file: abs.to_string_lossy().into_owned(),
        ..Default::default()
    };
    if !norm_targets(ctx).iter().any(|f| f == &abs) {
        result
            .notes
            .push("検査の対象外です (targetDir の外、または c42checker.normExclude で除外)".to_string());
        return result;
    }
    let enabled = |id: StepId| ctx.settings.checks.get(&id).copied().unwrap_or(false);

    if !enabled(StepId::Norminette) {
        result.notes.push("norminette: ビューでチェックが外れているため、実行しません".to_string());
    } else if ctx.tools.norminette.is_none() {
        result.notes.push("norminette: 見つからないため、実行しません".to_string());
        result.missing_tools.push("norminette".to_string());
    } else {
        let out = run_norminette_on(ctx, std::slice::from_ref(&abs));
        result.ran.push("norminette");
        let none = out.diags.is_empty();
        result.diags.extend(out.diags.into_iter().filter(|d| same_file(&d.file, &abs)));
        if none && out.status == crate::types::StepStatus::Fail {
            result
                .notes
                .push(format!("norminette: {}", out.reason.unwrap_or_else(|| "失敗しました".to_string())));
        }
    }

    if !enabled(StepId::NormExtra) {
        result.notes.push("Norm (*): ビューでチェックが外れているため、実行しません".to_string());
    } else if !ctx.is_cancelled() {
        // ファイルを書き換えない。review を error に格上げもしない (波線の色は、ソースごとの error / review で決める)
        let mut c = ctx.clone();
        c.settings.norm_extra_remove_unused_includes = false;
        c.settings.norm_extra_review_as_fail = false;
        let out = run_norm_extra(&c, std::slice::from_ref(&abs));
        result.ran.push("normExtra");
        result.diags.extend(out.diags.into_iter().filter(|d| same_file(&d.file, &abs)));
    }
    result
}
