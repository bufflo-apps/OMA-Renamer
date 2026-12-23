use omarenamer_core::{apply, collect, preview, undo, ApplyResult, Entry, PreviewRow, Rules};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::Emitter;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    theme: String,
    lang: String,
    include_subfolders: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "caramel".into(),
            lang: "en".into(),
            include_subfolders: false,
        }
    }
}

fn data_dir() -> PathBuf {
    let base = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("omarenamer")
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(name: &str) -> T {
    std::fs::read_to_string(data_dir().join(name))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_json<T: Serialize>(name: &str, value: &T) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_string_pretty(value) {
        let tmp = dir.join(format!("{name}.tmp"));
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join(name));
        }
    }
}

#[tauri::command]
fn get_settings() -> Settings {
    read_json("settings.json")
}

#[tauri::command]
fn save_settings(settings: Settings) {
    write_json("settings.json", &settings);
}

#[tauri::command]
fn add_paths(paths: Vec<String>, include_subfolders: bool) -> Vec<Entry> {
    collect(&paths, include_subfolders)
}

#[tauri::command]
fn preview_cmd(entries: Vec<Entry>, rules: Rules) -> Vec<PreviewRow> {
    preview(&entries, &rules)
}

#[derive(Serialize, Clone)]
struct Progress {
    done: usize,
    total: usize,
    name: String,
}

#[tauri::command]
fn apply_cmd(app: tauri::AppHandle, rows: Vec<PreviewRow>) -> ApplyResult {
    let result = apply(&rows, |done, total, name| {
        let _ = app.emit(
            "rename-progress",
            Progress {
                done,
                total,
                name: name.to_string(),
            },
        );
    });
    if result.done > 0 {
        // keep only the last batch for undo
        write_json("undo.json", &result.pairs);
    }
    result
}

#[tauri::command]
fn undo_status() -> usize {
    let pairs: Vec<(String, String)> = read_json("undo.json");
    pairs.len()
}

#[tauri::command]
fn undo_cmd(app: tauri::AppHandle) -> ApplyResult {
    let pairs: Vec<(String, String)> = read_json("undo.json");
    if pairs.is_empty() {
        return ApplyResult::default();
    }
    let result = undo(&pairs, |done, total, name| {
        let _ = app.emit(
            "rename-progress",
            Progress {
                done,
                total,
                name: name.to_string(),
            },
        );
    });
    if result.failed == 0 {
        write_json("undo.json", &Vec::<(String, String)>::new());
    }
    result
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            add_paths,
            preview_cmd,
            apply_cmd,
            undo_status,
            undo_cmd
        ])
        .run(tauri::generate_context!())
        .expect("error while running OMA-Renamer");
}
