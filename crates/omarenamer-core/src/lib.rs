//! OMA-Renamer core: batch rename rules, preview with conflict detection,
//! two-phase apply (swap-safe) and undo of the last batch.
//! No auto execution anywhere: preview is pure, apply runs only when called.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    pub prefix: String,
    pub suffix: String,
    pub find: String,
    pub replace: String,
    pub numbering: bool,
    pub number_digits: u32,
    pub number_start: i64,
    pub number_step: i64,
    /// "prefix" | "suffix" (suffix = before extension)
    pub number_position: String,
    pub number_separator: String,
    pub date: bool,
    /// e.g. "%Y-%m-%d" — tokens %Y %m %d %H %M %S, based on file modified time
    pub date_format: String,
    /// "prefix" | "suffix"
    pub date_position: String,
    pub date_separator: String,
    /// "none" | "lower" | "upper" | "title"
    pub case_mode: String,
    /// new extension without dot; empty = keep original
    pub extension: String,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            prefix: String::new(),
            suffix: String::new(),
            find: String::new(),
            replace: String::new(),
            numbering: false,
            number_digits: 3,
            number_start: 1,
            number_step: 1,
            number_position: "suffix".into(),
            number_separator: "_".into(),
            date: false,
            date_format: "%Y-%m-%d".into(),
            date_position: "prefix".into(),
            date_separator: "_".into(),
            case_mode: "none".into(),
            extension: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewRow {
    pub old_path: String,
    pub new_path: String,
    pub old_name: String,
    pub new_name: String,
    pub folder: String,
    pub is_dir: bool,
    pub changed: bool,
    pub conflict: bool,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ApplyResult {
    pub done: usize,
    pub failed: usize,
    pub errors: Vec<String>,
    /// (old_path, new_path) pairs actually renamed — feed to undo()
    pub pairs: Vec<(String, String)>,
}

/// Expand added paths into entries. Folders themselves are included;
/// with include_subfolders their contents (files and subfolders) are added too.
/// Duplicates are dropped, order is kept (folder contents sorted by name).
pub fn collect(paths: &[String], include_subfolders: bool) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for p in paths {
        let path = PathBuf::from(p.trim());
        if path.as_os_str().is_empty() || !path.exists() {
            continue;
        }
        push_entry(&mut out, &mut seen, &path);
        if include_subfolders && path.is_dir() {
            collect_dir(&path, &mut out, &mut seen);
        }
    }
    out
}

fn push_entry(out: &mut Vec<Entry>, seen: &mut HashSet<String>, path: &Path) {
    let key = path.to_string_lossy().to_string();
    if !seen.insert(key.clone()) {
        return;
    }
    out.push(Entry {
        name: path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| key.clone()),
        folder: path
            .parent()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default(),
        is_dir: path.is_dir(),
        path: key,
    });
}

fn collect_dir(dir: &Path, out: &mut Vec<Entry>, seen: &mut HashSet<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut items: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    items.sort();
    for item in items {
        // never follow symlinked dirs (loop safety); the link itself is listed
        let is_link = item
            .symlink_metadata()
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);
        push_entry(out, seen, &item);
        if item.is_dir() && !is_link {
            collect_dir(&item, out, seen);
        }
    }
}

fn split_name(name: &str, is_dir: bool) -> (String, String) {
    if is_dir {
        return (name.to_string(), String::new());
    }
    match name.rfind('.') {
        Some(i) if i > 0 => (name[..i].to_string(), name[i + 1..].to_string()),
        _ => (name.to_string(), String::new()),
    }
}

fn apply_case(stem: &str, mode: &str) -> String {
    match mode {
        "lower" => stem.to_lowercase(),
        "upper" => stem.to_uppercase(),
        "title" => stem
            .split(|c: char| c == ' ' || c == '_' || c == '-')
            .map(|w| {
                let mut cs = w.chars();
                match cs.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + &cs.as_str().to_lowercase(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
        _ => stem.to_string(),
    }
}

/// Format a unix timestamp (UTC) with %Y %m %d %H %M %S tokens.
pub fn format_date(unix_secs: i64, fmt: &str) -> String {
    let days = unix_secs.div_euclid(86_400);
    let secs = unix_secs.rem_euclid(86_400);
    // civil-from-days (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    let (hh, mm, ss) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    fmt.replace("%Y", &format!("{y:04}"))
        .replace("%m", &format!("{m:02}"))
        .replace("%d", &format!("{d:02}"))
        .replace("%H", &format!("{hh:02}"))
        .replace("%M", &format!("{mm:02}"))
        .replace("%S", &format!("{ss:02}"))
}

fn modified_unix(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Compute the new file name for one entry. index is the row position (0-based).
pub fn new_name(entry: &Entry, rules: &Rules, index: usize) -> String {
    let (mut stem, ext) = split_name(&entry.name, entry.is_dir);
    if !rules.find.is_empty() {
        stem = stem.replace(&rules.find, &rules.replace);
    }
    stem = apply_case(&stem, &rules.case_mode);
    let mut name = format!("{}{}{}", rules.prefix, stem, rules.suffix);
    if rules.date {
        let ds = format_date(modified_unix(Path::new(&entry.path)), &rules.date_format);
        name = if rules.date_position == "suffix" {
            format!("{name}{}{ds}", rules.date_separator)
        } else {
            format!("{ds}{}{name}", rules.date_separator)
        };
    }
    if rules.numbering {
        let n = rules.number_start + rules.number_step * index as i64;
        let num = format!("{:0width$}", n, width = rules.number_digits.max(1) as usize);
        name = if rules.number_position == "prefix" {
            format!("{num}{}{name}", rules.number_separator)
        } else {
            format!("{name}{}{num}", rules.number_separator)
        };
    }
    let new_ext = if entry.is_dir {
        String::new()
    } else if rules.extension.trim().is_empty() {
        ext
    } else {
        rules.extension.trim().trim_start_matches('.').to_string()
    };
    if new_ext.is_empty() {
        name
    } else {
        format!("{name}.{new_ext}")
    }
}

fn invalid_name(name: &str) -> Option<&'static str> {
    if name.trim().is_empty() {
        return Some("empty name");
    }
    if name.contains('/') || name.contains('\0') {
        return Some("invalid character");
    }
    if name == "." || name == ".." {
        return Some("invalid name");
    }
    None
}

/// Preview every row. Conflicts: duplicate target inside the batch, or the
/// target already exists on disk and is not itself being renamed away.
pub fn preview(entries: &[Entry], rules: &Rules) -> Vec<PreviewRow> {
    let old_paths: HashSet<String> = entries.iter().map(|e| e.path.clone()).collect();
    let mut rows: Vec<PreviewRow> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let nn = new_name(e, rules, i);
            let new_path = Path::new(&e.folder).join(&nn).to_string_lossy().to_string();
            let changed = nn != e.name;
            let error = invalid_name(&nn).unwrap_or("").to_string();
            PreviewRow {
                old_path: e.path.clone(),
                new_path,
                old_name: e.name.clone(),
                new_name: nn,
                folder: e.folder.clone(),
                is_dir: e.is_dir,
                changed,
                conflict: false,
                error,
            }
        })
        .collect();
    let mut target_count: HashMap<String, usize> = HashMap::new();
    for r in &rows {
        if r.changed {
            *target_count.entry(r.new_path.clone()).or_default() += 1;
        }
    }
    for r in &mut rows {
        if !r.changed {
            continue;
        }
        if target_count.get(&r.new_path).copied().unwrap_or(0) > 1 {
            r.conflict = true;
            if r.error.is_empty() {
                r.error = "duplicate target".into();
            }
        } else if Path::new(&r.new_path).exists() && !old_paths.contains(&r.new_path) {
            r.conflict = true;
            if r.error.is_empty() {
                r.error = "target exists".into();
            }
        }
    }
    rows
}

/// Apply preview rows that are changed, conflict-free and error-free.
/// Two-phase rename via temp names so swaps/chains inside the batch work.
/// progress(done, total, current_name) is called as each file finishes.
pub fn apply<F: FnMut(usize, usize, &str)>(rows: &[PreviewRow], mut progress: F) -> ApplyResult {
    let todo: Vec<&PreviewRow> = rows
        .iter()
        .filter(|r| r.changed && !r.conflict && r.error.is_empty())
        .collect();
    let total = todo.len();
    let mut result = ApplyResult::default();
    // phase 1: old -> temp (same folder)
    let mut staged: Vec<(&PreviewRow, PathBuf)> = Vec::new();
    for (i, r) in todo.iter().enumerate() {
        let tmp = Path::new(&r.folder).join(format!(".omarenamer-tmp-{}-{i}", std::process::id()));
        match std::fs::rename(&r.old_path, &tmp) {
            Ok(()) => staged.push((r, tmp)),
            Err(e) => {
                result.failed += 1;
                result.errors.push(format!("{}: {e}", r.old_name));
            }
        }
    }
    // phase 2: temp -> new
    for (i, (r, tmp)) in staged.iter().enumerate() {
        match std::fs::rename(tmp, &r.new_path) {
            Ok(()) => {
                result.done += 1;
                result.pairs.push((r.old_path.clone(), r.new_path.clone()));
            }
            Err(e) => {
                // roll back this one so nothing is left with a temp name
                let _ = std::fs::rename(tmp, &r.old_path);
                result.failed += 1;
                result.errors.push(format!("{}: {e}", r.new_name));
            }
        }
        progress(i + 1, total, &r.new_name);
    }
    result
}

/// Undo a previous apply: rename new_path back to old_path (two-phase too).
pub fn undo<F: FnMut(usize, usize, &str)>(
    pairs: &[(String, String)],
    mut progress: F,
) -> ApplyResult {
    let rows: Vec<PreviewRow> = pairs
        .iter()
        .map(|(old, new)| {
            let np = Path::new(new);
            PreviewRow {
                old_path: new.clone(),
                new_path: old.clone(),
                old_name: np
                    .file_name()
                    .map(|s| s.to_string_lossy().into())
                    .unwrap_or_default(),
                new_name: Path::new(old)
                    .file_name()
                    .map(|s| s.to_string_lossy().into())
                    .unwrap_or_default(),
                folder: np
                    .parent()
                    .map(|s| s.to_string_lossy().into())
                    .unwrap_or_default(),
                is_dir: np.is_dir(),
                changed: true,
                conflict: false,
                error: String::new(),
            }
        })
        .collect();
    let mut result = apply(&rows, &mut progress);
    result.pairs.clear();
    result
}
