//! `check:size`: production `.rs` files stay within `limit` SLOC (non-blank,
//! non-comment lines outside inline `#[cfg(test)]` blocks) with an absolute
//! ceiling of `hard_cap`; test files stay within `test_limit` raw lines.
//! Exceptions in `budgets/file-size-budgets.json` need a `reason` and only
//! shrink.

use std::collections::BTreeMap;
use std::path::Path;

use crate::files;

const BUDGETS: &str = "budgets/file-size-budgets.json";

/// Parsed `budgets/file-size-budgets.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub limit: u64,
    pub hard_cap: u64,
    pub test_limit: u64,
    pub budgets: BTreeMap<String, Budget>,
}

/// One reviewed exception in `budgets`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budget {
    pub limit: u64,
    pub reason: String,
}

/// One measured file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measured {
    pub path: String,
    pub is_test: bool,
    pub count: u64,
}

pub fn check(root: &Path) -> Result<String, Vec<String>> {
    let raw = files::read_json(root, BUDGETS)?;
    let config = parse_config(&raw)?;
    let files: Vec<Measured> = files::under(root, &["crates", "xtask"], &["rs"])
        .into_iter()
        .map(|path| {
            let is_test = is_test_file(&path);
            let src = files::read(root, &path).unwrap_or_default();
            let count = if is_test { raw_lines(&src) } else { prod_sloc(&src) };
            Measured { path, is_test, count }
        })
        .collect();
    let errors = evaluate(&files, &config);
    if errors.is_empty() {
        Ok(format!("check:size: {} files within budget", files.len()))
    } else {
        Err(errors)
    }
}

pub fn parse_config(raw: &serde_json::Value) -> Result<Config, Vec<String>> {
    let mut errors = Vec::new();
    let num = |key: &str, errs: &mut Vec<String>| -> u64 {
        if let Some(n) = raw[key].as_u64().filter(|&n| n > 0) {
            n
        } else {
            errs.push(format!("{BUDGETS}: `{key}` must be a positive integer"));
            0
        }
    };
    let limit = num("limit", &mut errors);
    let hard_cap = num("hard_cap", &mut errors);
    let test_limit = num("test_limit", &mut errors);
    if limit > 0 && hard_cap > 0 && hard_cap < limit {
        errors.push(format!("{BUDGETS}: `hard_cap` ({hard_cap}) must be >= `limit` ({limit})"));
    }
    let budgets = parse_budgets(&raw["budgets"], &mut errors);
    if errors.is_empty() {
        Ok(Config { limit, hard_cap, test_limit, budgets })
    } else {
        Err(errors)
    }
}

fn parse_budgets(raw: &serde_json::Value, errors: &mut Vec<String>) -> BTreeMap<String, Budget> {
    let mut out = BTreeMap::new();
    let Some(map) = raw.as_object() else {
        errors.push(format!("{BUDGETS}: `budgets` must be an object"));
        return out;
    };
    for (file, entry) in map {
        let Some(limit) = entry["limit"].as_u64().filter(|&n| n > 0) else {
            errors.push(format!("{BUDGETS}: `{file}` needs a positive integer `limit`"));
            continue;
        };
        let Some(reason) = entry["reason"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
            errors.push(format!("{BUDGETS}: `{file}` needs a non-empty `reason`"));
            continue;
        };
        out.insert(file.clone(), Budget { limit, reason: reason.to_owned() });
    }
    out
}

pub fn evaluate(files: &[Measured], config: &Config) -> Vec<String> {
    let mut errors = Vec::new();
    for f in files {
        let (default, unit) =
            if f.is_test { (config.test_limit, "lines") } else { (config.limit, "SLOC") };
        match config.budgets.get(&f.path) {
            Some(b) => {
                if !f.is_test && b.limit > config.hard_cap {
                    errors.push(format!(
                        "{BUDGETS}: {} budget {} exceeds hard_cap of {} SLOC",
                        f.path, b.limit, config.hard_cap
                    ));
                }
                if f.count > b.limit {
                    errors.push(format!(
                        "{} has {} {unit}, over its budget of {}; extract a cohesive module",
                        f.path, f.count, b.limit
                    ));
                }
            }
            None if f.count > default => {
                errors.push(format!(
                    "{} has {} {unit}, over the {default}-{unit} limit; extract a cohesive module",
                    f.path, f.count
                ));
            }
            None => {}
        }
    }
    for (file, b) in &config.budgets {
        let found = files.iter().find(|f| f.path == *file);
        let default = if is_test_file(file) { config.test_limit } else { config.limit };
        if found.is_none_or(|f| f.count <= default) {
            errors.push(format!(
                "stale entry {file} in {BUDGETS} (gone or within the {default}-line default); delete it"
            ));
        } else if !is_test_file(file) && b.limit <= default {
            errors.push(format!(
                "{BUDGETS}: {file} budget {} is not above the {default} limit; delete it",
                b.limit
            ));
        }
    }
    errors
}

/// True for dedicated test files (`**/tests/**`, `tests.rs`, `*_tests.rs`).
#[must_use]
pub fn is_test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    path.split('/').any(|seg| seg == "tests") || name == "tests.rs" || name.ends_with("_tests.rs")
}

/// Raw logical line count.
#[must_use]
pub fn raw_lines(src: &str) -> u64 {
    src.lines().count() as u64
}

/// Non-blank, non-comment Rust source lines outside inline `#[cfg(test)]` items.
#[must_use]
pub fn prod_sloc(src: &str) -> u64 {
    Scanner::new(src.as_bytes()).count()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Code,
    BlockComment(usize),
    String,
    RawString(usize),
}

struct Scanner<'a> {
    bytes: &'a [u8],
    i: usize,
    mode: Mode,
    brace_depth: usize,
    pending_cfg_test: bool,
    skip_test_depth: Option<usize>,
    line_has_code: bool,
    sloc: u64,
}

impl<'a> Scanner<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            i: 0,
            mode: Mode::Code,
            brace_depth: 0,
            pending_cfg_test: false,
            skip_test_depth: None,
            line_has_code: false,
            sloc: 0,
        }
    }

    fn count(mut self) -> u64 {
        while self.i < self.bytes.len() {
            match self.mode {
                Mode::Code => self.step_code(),
                Mode::BlockComment(d) => self.step_block_comment(d),
                Mode::String => self.step_string(),
                Mode::RawString(h) => self.step_raw_string(h),
            }
        }
        self.flush_line();
        self.sloc
    }

    fn in_test(&self) -> bool {
        self.pending_cfg_test || self.skip_test_depth.is_some()
    }

    fn mark_code(&mut self) {
        if !self.in_test() {
            self.line_has_code = true;
        }
    }

    fn flush_line(&mut self) {
        if self.line_has_code {
            self.sloc += 1;
            self.line_has_code = false;
        }
    }

    fn starts_with(&self, needle: &[u8]) -> bool {
        self.bytes[self.i..].starts_with(needle)
    }

    fn step_code(&mut self) {
        if self.starts_with(b"//") {
            while self.i < self.bytes.len() && self.bytes[self.i] != b'\n' {
                self.i += 1;
            }
            return;
        }
        if self.starts_with(b"/*") {
            self.mode = Mode::BlockComment(1);
            self.i += 2;
            return;
        }
        if self.try_raw_string() || self.try_attribute() || self.try_char_literal() {
            return;
        }
        let b = self.bytes[self.i];
        self.i += 1;
        match b {
            b'\n' => self.flush_line(),
            b' ' | b'\t' | b'\r' => {}
            b'"' => {
                self.mark_code();
                self.mode = Mode::String;
            }
            b'{' => self.on_open_brace(),
            b'}' => self.on_close_brace(),
            b';' if self.pending_cfg_test => self.pending_cfg_test = false,
            _ => self.mark_code(),
        }
    }

    fn on_open_brace(&mut self) {
        if self.pending_cfg_test {
            self.skip_test_depth = Some(self.brace_depth);
            self.pending_cfg_test = false;
        }
        self.brace_depth += 1;
        self.mark_code();
    }

    fn on_close_brace(&mut self) {
        self.brace_depth = self.brace_depth.saturating_sub(1);
        if self.skip_test_depth == Some(self.brace_depth) {
            self.skip_test_depth = None;
        } else {
            self.mark_code();
        }
    }

    fn step_block_comment(&mut self, depth: usize) {
        if self.starts_with(b"/*") {
            self.mode = Mode::BlockComment(depth + 1);
            self.i += 2;
        } else if self.starts_with(b"*/") {
            self.mode = if depth == 1 { Mode::Code } else { Mode::BlockComment(depth - 1) };
            self.i += 2;
        } else {
            let nl = self.bytes[self.i] == b'\n';
            self.i += 1;
            if nl {
                self.flush_line();
            }
        }
    }

    fn step_string(&mut self) {
        let b = self.bytes[self.i];
        if b == b'\\' && self.i + 1 < self.bytes.len() {
            let nl = self.bytes[self.i + 1] == b'\n';
            self.mark_code();
            self.i += 2;
            if nl {
                self.flush_line();
            }
            return;
        }
        self.i += 1;
        match b {
            b'\n' => self.flush_line(),
            b'"' => {
                self.mark_code();
                self.mode = Mode::Code;
            }
            b' ' | b'\t' | b'\r' => {}
            _ => self.mark_code(),
        }
    }

    fn step_raw_string(&mut self, hashes: usize) {
        let b = self.bytes[self.i];
        if b == b'"'
            && self.bytes[self.i + 1..].iter().take(hashes).filter(|&&c| c == b'#').count()
                == hashes
        {
            self.mark_code();
            self.i += 1 + hashes;
            self.mode = Mode::Code;
            return;
        }
        self.i += 1;
        if b == b'\n' {
            self.flush_line();
        } else if !matches!(b, b' ' | b'\t' | b'\r') {
            self.mark_code();
        }
    }

    fn try_raw_string(&mut self) -> bool {
        if self.bytes[self.i] != b'r' {
            return false;
        }
        let mut j = self.i + 1;
        while j < self.bytes.len() && self.bytes[j] == b'#' {
            j += 1;
        }
        if j < self.bytes.len() && self.bytes[j] == b'"' {
            self.mark_code();
            self.mode = Mode::RawString(j - self.i - 1);
            self.i = j + 1;
            return true;
        }
        false
    }

    fn try_char_literal(&mut self) -> bool {
        if self.bytes[self.i] != b'\'' {
            return false;
        }
        let rest = &self.bytes[self.i + 1..];
        let len = if rest.starts_with(b"\\") {
            rest[1..].iter().take_while(|&&c| c != b'\n').position(|&c| c == b'\'').map(|p| p + 3)
        } else if rest.len() >= 2 && rest[0] != b'\n' && rest[0] != b'\'' && rest[1] == b'\'' {
            Some(3)
        } else {
            None
        };
        if let Some(n) = len {
            self.mark_code();
            self.i += n;
            return true;
        }
        false
    }

    fn try_attribute(&mut self) -> bool {
        let (inner_attr, open) = if self.starts_with(b"#[") {
            (false, self.i + 1)
        } else if self.starts_with(b"#![") {
            (true, self.i + 2)
        } else {
            return false;
        };
        let Some(end) = find_bracket_end(self.bytes, open) else { return false };
        let body = std::str::from_utf8(&self.bytes[open + 1..end]).unwrap_or("");
        if is_cfg_test(body) {
            if inner_attr {
                self.skip_test_depth = Some(usize::MAX);
            } else if self.skip_test_depth.is_none() {
                self.pending_cfg_test = true;
            }
            self.i = end + 1;
            return true;
        }
        if !inner_attr && self.pending_cfg_test {
            self.i = end + 1;
            return true;
        }
        false
    }
}

fn find_bracket_end(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_str = false;
    let mut j = open;
    while j < bytes.len() {
        let b = bytes[j];
        if in_str {
            if b == b'\\' {
                j += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b'[' {
            depth += 1;
        } else if b == b']' {
            depth -= 1;
            if depth == 0 {
                return Some(j);
            }
        }
        j += 1;
    }
    None
}

fn is_cfg_test(attr: &str) -> bool {
    let compact: String = attr.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    if compact == "cfg(test)" {
        return true;
    }
    compact
        .strip_prefix("cfg(all(")
        .and_then(|s| s.strip_suffix("))"))
        .is_some_and(|args| args.split(',').any(|p| p == "test"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: [String; 0] = [];

    fn cfg(budgets: &[(&str, u64, &str)]) -> Config {
        Config {
            limit: 450,
            hard_cap: 750,
            test_limit: 1000,
            budgets: budgets
                .iter()
                .map(|&(p, l, r)| (p.to_owned(), Budget { limit: l, reason: r.to_owned() }))
                .collect(),
        }
    }

    fn prod(path: &str, count: u64) -> Measured {
        Measured { path: path.to_owned(), is_test: false, count }
    }

    fn test_file(path: &str, count: u64) -> Measured {
        Measured { path: path.to_owned(), is_test: true, count }
    }

    #[test]
    fn identifies_test_files_by_segment_or_suffix() {
        for p in ["crates/core/src/tests.rs", "crates/core/src/a_tests.rs", "crates/a/tests/x.rs"] {
            assert!(is_test_file(p), "{p}");
        }
        for p in ["crates/core/src/testing.rs", "crates/core/src/lib.rs"] {
            assert!(!is_test_file(p), "{p}");
        }
    }

    #[test]
    fn prod_sloc_ignores_comments_blanks_and_inline_cfg_test_blocks() {
        let src = r##"
//! Module doc
// line comment
/* block /* nested */ comment */

pub fn answer() -> u64 {
    let s = "/* not a comment */ // still code";
    let r = r#"raw " /* not comment */ "#;
    let c = '"';
    let _life: &'static str = "ok";
    42
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "test")]
mod tests {
    #[test]
    fn t() {
        let x = "{";
        assert_eq!(super::answer(), 42);
    }
}

#[cfg(test)]
mod external_tests;
"##;
        assert_eq!(prod_sloc(src), 7);
    }

    #[test]
    fn prod_sloc_skips_cfg_all_test_and_inner_cfg_test() {
        let src = "#[cfg(all(unix, test))]\nfn helper() {\n    let a = 1;\n}\npub fn real() {}\n";
        assert_eq!(prod_sloc(src), 1);
        let all_test = "#![cfg(test)]\nfn a() {}\nfn b() {}\n";
        assert_eq!(prod_sloc(all_test), 0);
    }

    #[test]
    fn prod_sloc_handles_multiline_strings_escapes_and_block_comments() {
        let src =
            "/* a\n   b */\npub const S: &str = \"x\\\"\\\ny\";\nconst R: &str = r\"a\nb\";\n";
        assert_eq!(prod_sloc(src), 4);
    }

    #[test]
    fn evaluates_prod_test_budgets_hard_cap_and_stale() {
        assert_eq!(evaluate(&[prod("a.rs", 450), test_file("t.rs", 1000)], &cfg(&[])), NONE);
        let over = evaluate(&[prod("a.rs", 451), test_file("t.rs", 1001)], &cfg(&[]));
        assert_eq!(over.len(), 2);
        let ok = evaluate(&[prod("a.rs", 600)], &cfg(&[("a.rs", 600, "state machine")]));
        assert_eq!(ok, NONE);
        let over_budget = evaluate(&[prod("a.rs", 601)], &cfg(&[("a.rs", 600, "state machine")]));
        assert!(over_budget[0].contains("budget of 600"));
        let too_high = evaluate(&[prod("a.rs", 700)], &cfg(&[("a.rs", 800, "too big")]));
        assert!(too_high.iter().any(|e| e.contains("hard_cap")));
        let low_budget = evaluate(&[prod("a.rs", 500)], &cfg(&[("a.rs", 400, "too low")]));
        assert!(low_budget.iter().any(|e| e.contains("not above")));
        let stale =
            evaluate(&[prod("a.rs", 100)], &cfg(&[("a.rs", 600, "old"), ("g.rs", 600, "x")]));
        assert_eq!(stale.len(), 2);
        assert!(stale.iter().all(|e| e.contains("stale")));
    }

    #[test]
    fn parses_valid_and_rejects_invalid_configs() {
        let good = serde_json::json!({
            "limit": 450,
            "hard_cap": 750,
            "test_limit": 1000,
            "budgets": { "a.rs": { "limit": 500, "reason": "cohesive" } }
        });
        let parsed = parse_config(&good).unwrap();
        assert_eq!(parsed.limit, 450);
        assert_eq!(parsed.budgets["a.rs"].reason, "cohesive");

        let bad = serde_json::json!({
            "limit": 500,
            "hard_cap": 400,
            "test_limit": 0,
            "budgets": {
                "a.rs": { "limit": 550, "reason": "  " },
                "b.rs": { "limit": 0, "reason": "x" }
            }
        });
        let errs = parse_config(&bad).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("hard_cap")));
        assert!(errs.iter().any(|e| e.contains("test_limit")));
        assert!(errs.iter().any(|e| e.contains("reason")));
        assert!(errs.iter().any(|e| e.contains("`b.rs`")));

        let non_obj = serde_json::json!({
            "limit": 450,
            "hard_cap": 750,
            "test_limit": 1000,
            "budgets": []
        });
        assert!(parse_config(&non_obj).unwrap_err()[0].contains("must be an object"));
    }
}
