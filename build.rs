//! 构建期检查：单文件代码规模（`55-ADR` D-24 / `59-工程标准` §3）。
//!
//! 双阈值：超过告警线输出 `cargo:warning`；超过硬上限直接让编译失败。
//! 阈值来源：`scripts/file-size.policy`，与 `scripts/check-file-size.sh` 共用同一份。
//!
//! 豁免：
//! * 文件前 3 行内写 `// filesize:allow <理由>`（并登记到 `59-工程标准` §10）
//! * 环境变量 `YUNGE_SKIP_SIZE_CHECK=1`（应急绕过）
//! * `generated/` 下的生成代码不参与检查
//!
//! 输出约定：日志里必须直接带出规范文档路径，使读日志的 AI 能顺着路径找到规则。
#![allow(clippy::print_stdout)] // cargo 指令必须走 stdout

use std::path::Path;

const POLICY: &str = "scripts/file-size.policy";
/// 规则文档（仓库根目录相对路径）——告警/错误信息都会直接引用
const DOC: &str = "blueprints/00-总览/59-工程标准.md";

#[derive(Clone, Copy)]
struct Limits {
    warn_source: usize,
    max_source: usize,
    warn_test: usize,
    max_test: usize,
}

const DEFAULT_LIMITS: Limits = Limits {
    warn_source: 400,
    max_source: 800,
    warn_test: 600,
    max_test: 1200,
};

fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=web/src");
    println!("cargo:rerun-if-changed={POLICY}");
    // 必须声明：否则一次应急绕过会被 cargo 缓存成「检查已通过」
    println!("cargo:rerun-if-env-changed=YUNGE_SKIP_SIZE_CHECK");

    if skip_requested() {
        eprintln!("warning: 已跳过单文件行数检查（YUNGE_SKIP_SIZE_CHECK）；规则见 {DOC} §3");
        return;
    }

    let limits = load_limits();

    let mut files: Vec<String> = Vec::new();
    collect(Path::new("src"), "rs", &mut files);
    collect(Path::new("web/src"), "ts", &mut files);
    collect(Path::new("web/src"), "tsx", &mut files);
    if Path::new("build.rs").exists() {
        files.push("build.rs".to_string());
    }
    files.sort();

    let mut warnings: Vec<(usize, usize, &str)> = Vec::new();
    let mut offenders: Vec<(usize, usize, &str)> = Vec::new();

    for path in &files {
        if is_generated(path) || is_allowed(path) {
            continue;
        }
        let (warn, max) = if path.starts_with("src/tests/") {
            (limits.warn_test, limits.max_test)
        } else {
            (limits.warn_source, limits.max_source)
        };
        let Some(lines) = count_lines(path) else {
            continue;
        };
        if lines > max {
            offenders.push((lines, max, path.as_str()));
        } else if lines > warn {
            warnings.push((lines, warn, path.as_str()));
        }
    }

    warnings.sort_by_key(|w| std::cmp::Reverse(w.0));
    for (lines, warn, path) in &warnings {
        println!(
            "cargo:warning=[文件规模] {path} 已 {lines} 行（告警 {warn} / 硬上限见 policy）—— 读 {DOC} §3「文件规模」，阈值来自 {POLICY}"
        );
    }

    if offenders.is_empty() {
        return;
    }

    offenders.sort_by_key(|o| std::cmp::Reverse(o.0));
    eprintln!();
    eprintln!("error: 以下文件超过单文件硬上限（规则：{DOC} §3「文件规模」）");
    for (lines, max, path) in &offenders {
        eprintln!("  {lines:>6} 行 > {max:<5}  {path}");
    }
    eprintln!();
    eprintln!("改代码前先读这两份（不要凭记忆改）：");
    eprintln!("  1. {DOC} §3   —— 阈值与理由、§3.5 拆分维度、§3.3 与 §10 例外登记");
    eprintln!("  2. {POLICY}   —— 当前生效的具体数字（改阈值只改这里）");
    eprintln!();
    eprintln!("拆分维度速查：handler 按资源×关注点；repository 按聚合根；service 按用例；");
    eprintln!("前端按页面+子组件；解析器按解析阶段。");
    eprintln!("确需豁免：文件前 3 行写 `// filesize:allow <理由>` 并登记 {DOC} §10；");
    eprintln!("临时绕过：YUNGE_SKIP_SIZE_CHECK=1");
    std::process::exit(1);
}

/// 读取阈值；文件缺失或格式异常时回落到默认值
fn load_limits() -> Limits {
    let mut limits = DEFAULT_LIMITS;

    if let Ok(content) = std::fs::read_to_string(POLICY) {
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let Ok(n) = value.trim().parse::<usize>() else {
                continue;
            };
            match key.trim() {
                "warn_source_lines" => limits.warn_source = n,
                "max_source_lines" => limits.max_source = n,
                "warn_test_lines" => limits.warn_test = n,
                "max_test_lines" => limits.max_test = n,
                _ => {}
            }
        }
    }

    limits
}

fn skip_requested() -> bool {
    std::env::var("YUNGE_SKIP_SIZE_CHECK").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}

fn collect(dir: &Path, ext: &str, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, ext, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some(ext) {
            // 统一成 `/` 分隔，保证前缀判断在 Windows 上也成立
            if let Some(p) = path.to_str() {
                out.push(p.replace('\\', "/"));
            }
        }
    }
}

/// 生成代码不检查（`59-工程标准` O-5）
fn is_generated(path: &str) -> bool {
    path.starts_with("generated/") || path.contains("/generated/")
}

/// 与 `wc -l` 一致：只数换行符
fn count_lines(path: &str) -> Option<usize> {
    let content = std::fs::read_to_string(path).ok()?;
    Some(content.bytes().filter(|b| *b == b'\n').count())
}

/// 文件前 3 行内的 `filesize:allow` 标记
fn is_allowed(path: &str) -> bool {
    let Ok(content) = std::fs::read_to_string(path) else {
        return false;
    };
    content
        .lines()
        .take(3)
        .any(|l| l.contains("filesize:allow"))
}
