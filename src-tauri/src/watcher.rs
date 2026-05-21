use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

use notify_debouncer_full::{new_debouncer, notify::RecursiveMode};
use serde::Serialize;
use tauri::{Emitter, Manager};

use crate::commands::sessions::AppState;

#[derive(Serialize, Clone)]
struct SessionChangedPayload {
    file_path: String,
}

pub fn spawn(app: tauri::AppHandle) {
    if let Err(error) = thread::Builder::new()
        .name("ccsm-fs-watcher".to_owned())
        .spawn(move || {
            if let Err(error) = run_watcher(app) {
                eprintln!("ccsm: filesystem watcher stopped: {error}");
            }
        })
    {
        eprintln!("ccsm: failed to spawn filesystem watcher: {error}");
    }
}

fn run_watcher(app: tauri::AppHandle) -> Result<(), String> {
    let root = app.state::<AppState>().root.clone();

    if !root.exists() {
        eprintln!(
            "ccsm: projects root does not exist, filesystem watcher disabled: {}",
            root.display()
        );
        return Ok(());
    }

    let (tx, rx) = mpsc::channel();
    let mut debouncer =
        new_debouncer(Duration::from_millis(400), None, tx).map_err(|e| format!("{e}"))?;
    debouncer
        .watch(&root, RecursiveMode::Recursive)
        .map_err(|e| format!("failed to watch {}: {e}", root.display()))?;

    for result in rx {
        match result {
            Ok(events) => handle_events(
                &app,
                events.into_iter().flat_map(|event| event.paths.to_vec()),
            ),
            Err(errors) => {
                for error in errors {
                    eprintln!("ccsm: filesystem watcher event error: {error}");
                }
            }
        }
    }

    Ok(())
}

fn handle_events(app: &tauri::AppHandle, paths: impl Iterator<Item = PathBuf>) {
    let mut affected = BTreeSet::new();

    for path in paths {
        collect_session_paths(&path, &mut affected);
    }

    if affected.is_empty() {
        return;
    }

    let state = app.state::<AppState>();
    let mut projects_changed = false;
    for path in &affected {
        if state.apply_file_change(path) {
            projects_changed = true;
        }
    }

    if projects_changed {
        let payload = state.snapshot_project_dtos();
        if let Err(error) = app.emit("ccsm://projects-changed", payload) {
            eprintln!("ccsm: failed to emit projects-changed: {error}");
        }
    }

    for path in affected.into_iter().filter(|path| path.exists()) {
        let payload = SessionChangedPayload {
            file_path: path.to_string_lossy().into_owned(),
        };
        if let Err(error) = app.emit("ccsm://session-changed", payload) {
            eprintln!("ccsm: failed to emit session-changed: {error}");
        }
    }
}

fn collect_session_paths(path: &Path, affected: &mut BTreeSet<PathBuf>) {
    if path
        .components()
        .any(|component| component.as_os_str() == "memory")
    {
        return;
    }

    if path.extension().and_then(|ext| ext.to_str()) == Some("jsonl") {
        affected.insert(path.to_path_buf());
        return;
    }

    if !path.is_dir() {
        return;
    }

    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) => {
            eprintln!(
                "ccsm: failed to inspect changed directory {}: {error}",
                path.display()
            );
            return;
        }
    };

    for entry in entries.flatten() {
        let child = entry.path();
        if child.extension().and_then(|ext| ext.to_str()) == Some("jsonl") {
            affected.insert(child);
        }
    }
}
