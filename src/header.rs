//! 42 ヘッダ (stdheader) の自動追加。形式は公式の stdheader.vim と同じ (80 桁・11 行)。
//! login / メールが未設定・不正なときは、追加せずに理由を返す (何も書かない)。

use crate::steps::norm_targets;
use crate::types::Context;
use chrono::{DateTime, Local};
use std::fs;
use std::path::Path;

const ASCII_ART: [&str; 7] = [
    "        :::      ::::::::",
    "      :+:      :+:    :+:",
    "    +:+ +:+         +:+  ",
    "  +#+  +:+       +#+     ",
    "+#+#+#+#+#+   +#+        ",
    "     #+#    #+#          ",
    "    ###   ########.fr    ",
];
const LENGTH: usize = 80;
const MARGIN: usize = 5;
/// 左の文章に使える文字数 (stdheader.vim と同じ)
const LEFT_MAX: usize = LENGTH - MARGIN * 3 - 25 + 1;

fn text_line(left: &str, right: &str) -> String {
    let l: String = left.chars().take(LEFT_MAX).collect();
    format!(
        "/*{}{}{}{}{}*/",
        " ".repeat(MARGIN - 2),
        l,
        " ".repeat(LENGTH - MARGIN * 2 - l.chars().count() - right.len()),
        right,
        " ".repeat(MARGIN - 2)
    )
}

/// 11 行の 42 ヘッダ (各行の末尾は改行)。
pub fn build_header(filename: &str, user: &str, mail: &str, now: DateTime<Local>) -> String {
    let rule = format!("/* {} */", "*".repeat(LENGTH - 6));
    let date = now.format("%Y/%m/%d %H:%M:%S").to_string();
    let lines = [
        rule.clone(),
        text_line("", ""),
        text_line("", ASCII_ART[0]),
        text_line(filename, ASCII_ART[1]),
        text_line("", ASCII_ART[2]),
        text_line(&format!("By: {user} <{mail}>"), ASCII_ART[3]),
        text_line("", ASCII_ART[4]),
        text_line(&format!("Created: {date} by {user}"), ASCII_ART[5]),
        text_line(&format!("Updated: {date} by {user}"), ASCII_ART[6]),
        text_line("", ""),
        rule,
    ];
    lines.join("\n") + "\n"
}

/// 先頭に 42 ヘッダ (11 行のコメント) があるか。形式の細かい不備は、norminette と Norm (*) の規則が検査する。
pub fn has_header(text: &str) -> bool {
    let Some(first) = text.lines().next() else {
        return false;
    };
    let t = first.trim();
    t.starts_with("/*")
        && t.ends_with("*/")
        && t[2..t.len() - 2].trim().len() >= 20
        && t[2..t.len() - 2].trim().chars().all(|c| c == '*')
}

/// 設定した login とメールの形式を検査する。問題があれば、その理由を返す。
pub fn validate_identity(user: &str, mail: &str) -> Option<String> {
    if user.trim().is_empty() || mail.trim().is_empty() {
        let mut missing = Vec::new();
        if user.trim().is_empty() {
            missing.push("c42checker.header.user");
        }
        if mail.trim().is_empty() {
            missing.push("c42checker.header.mail");
        }
        return Some(format!("{} が設定されていません", missing.join(" / ")));
    }
    let ok_login = {
        let mut cs = user.chars();
        cs.next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            && user.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    };
    if !ok_login {
        return Some(format!("login \"{user}\" の形式が不正です (小文字の英数字・ハイフン・アンダースコアだけ)"));
    }
    if user.eq_ignore_ascii_case("marvin") || mail.to_ascii_lowercase().starts_with("marvin@") {
        return Some("login / メールが既定の値 (marvin) のままです".to_string());
    }
    if !is_student_mail(mail) {
        return Some(format!("メール \"{mail}\" が、学生メール (login@student.<キャンパス>) の形ではありません"));
    }
    if format!("By: {user} <{mail}>").chars().count() > LEFT_MAX {
        return Some(format!("\"By: {user} <{mail}>\" が、ヘッダに収まる長さ ({LEFT_MAX} 文字) を超えています"));
    }
    None
}

fn is_student_mail(mail: &str) -> bool {
    let Some((local, host)) = mail.split_once('@') else {
        return false;
    };
    let bad = |c: char| c.is_whitespace() || c == '@' || c == '<' || c == '>';
    !local.is_empty()
        && !local.contains(bad)
        && host.strip_prefix("student.").is_some_and(|rest| {
            !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
        })
}

#[derive(Debug, PartialEq, Eq)]
pub enum HeaderPlan {
    /// ヘッダがある (何もしない)
    Present,
    /// 追加する内容
    Add(String),
    /// 追加できない理由 (何も書かない)
    Error(String),
    /// 対象外
    Skip(String),
}

/// 保存したファイルに対する、ヘッダ追加の計画。header.autoAdd が OFF、または検査の対象外
/// (targetDir の外 / normExclude で除外。既定の main.c など) のファイルは Skip。
pub fn plan_file_header(ctx: &Context, file: &Path, now: DateTime<Local>) -> HeaderPlan {
    let abs = if file.is_absolute() { file.to_path_buf() } else { ctx.root.join(file) };
    if !ctx.settings.header_auto_add {
        return HeaderPlan::Skip("設定 c42checker.header.autoAdd が OFF です".to_string());
    }
    if !norm_targets(ctx).iter().any(|f| f == &abs) {
        return HeaderPlan::Skip("対象外です (targetDir の外、または c42checker.normExclude で除外)".to_string());
    }
    let text = match fs::read_to_string(&abs) {
        Ok(t) => t,
        Err(e) => {
            return HeaderPlan::Error(format!("42 ヘッダの追加のため、{} を読めませんでした: {e}", abs.display()));
        }
    };
    if has_header(&text) {
        return HeaderPlan::Present;
    }
    if let Some(problem) = validate_identity(&ctx.settings.header_user, &ctx.settings.header_mail) {
        return HeaderPlan::Error(format!("42 ヘッダを追加できません: {problem}"));
    }
    let name = abs.file_name().and_then(|n| n.to_str()).unwrap_or("");
    HeaderPlan::Add(build_header(name, &ctx.settings.header_user, &ctx.settings.header_mail, now))
}

/// ヘッダをファイルの先頭に書き込む。
pub fn write_header(file: &Path, header: &str) -> std::io::Result<()> {
    let text = fs::read_to_string(file)?;
    fs::write(file, format!("{header}{text}"))
}
