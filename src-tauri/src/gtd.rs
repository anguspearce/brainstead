// Copyright © 2026 Wayne Davies. Free software under the GNU General Public License, version 3 or later.
// See LICENSE for the full text.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The GTD screens' reads and edits: projects, the Inbox, and a task's contexts, effort and
//! project. Edits are refused while read-only, re-index what they wrote, and can be undone with ⌘Z
//! (`edits::undo`), as the task edits in `edits.rs` are.

use std::path::{Path, PathBuf};

use brainstead_core::inbox::{self, InboxItem};
use brainstead_core::projects::{self, ProjectRow};
use brainstead_core::write::{self, FileChange};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::edits::{edit, task_label, vault_path, writable, writing, written, EditError, Edited, FileUndo, Res, UndoEntry, UndoStack};
use crate::vault::VaultService;
use crate::AppState;

fn root(svc: &VaultService) -> Res<PathBuf> {
    Ok(svc.root().ok_or("No vault is open.".to_string())?)
}

fn invalid(message: String) -> EditError {
    write::WriteError::Invalid(message).into()
}

/// Records whole-file changes for ⌘Z and returns the toast's label.
fn push_files(app: &AppHandle, root: &Path, label: String, changes: &[FileChange]) -> String {
    let files = changes
        .iter()
        .map(|c| FileUndo {
            path: brainstead_core::vault::rel_of(root, &c.path).unwrap_or_default(),
            before: c.before.clone(),
            version: c.version.clone(),
        })
        .collect();
    app.state::<UndoStack>().push(UndoEntry::files(label.clone(), files));
    label
}

fn project_of(svc: &VaultService, rel: &str) -> Res<PathBuf> {
    if !projects::is_project_path(rel) {
        return Err(invalid(format!("Not a project note: {rel}")));
    }
    vault_path(svc, rel)
}

/// Every project note, with its counts.
#[tauri::command]
pub async fn projects_list(app: AppHandle) -> Result<Vec<ProjectRow>, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<VaultService>().with_index(|ix, _| ix.projects()))
        .await
        .map_err(|e| e.to_string())?
}

/// Captures from the Outlook and Teams extensions, newest first, then the Scratchpad's thoughts,
/// then the To Do list's `#### Other` tasks.
#[tauri::command]
pub async fn inbox_list(app: AppHandle) -> Res<Vec<InboxItem>> {
    crate::blocking(move || Ok(inbox_items(&app)?)).await
}

/// What `inbox_list` lists, waited on (the weekly review's preparation reads it too).
pub fn inbox_items(app: &AppHandle) -> Result<Vec<InboxItem>, String> {
    let svc = app.state::<VaultService>();
    let root = svc.root().ok_or("No vault is open.")?;
    // Initiatives' actions first: the signal the captures were ingested for (D-20261118-12).
    let today = chrono::Local::now().date_naive().to_string();
    let mut out = inbox::actions(&root, &today);
    out.extend(captures(&svc, &root));
    out.extend(inbox::items(&root));
    Ok(out)
}

/// The captures clarified (or ingested) from the Inbox, in the app data folder.
fn captures_done_file() -> PathBuf {
    crate::platform::data_dir().join("inbox-captures.json")
}

fn captures_done() -> Vec<String> {
    read_done(&captures_done_file())
}

fn read_done(file: &Path) -> Vec<String> {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Held while the clarified-captures file is read, changed and written, so a capture marked done
/// and one restored from the Trash at the same moment don't lose each other's edit. Its own lock,
/// not the vault writes' (`writing`): a restore already holds that one when it gets here.
static CAPTURES: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Changes the clarified-captures file under `CAPTURES`; written only when `f` says it changed.
fn edit_done(file: &Path, f: impl FnOnce(&mut Vec<String>) -> bool) -> Result<(), EditError> {
    let _one = crate::lock(&CAPTURES);
    let mut done = read_done(file);
    if !f(&mut done) {
        return Ok(());
    }
    let b = serde_json::to_vec_pretty(&done).map_err(|e| EditError::from(e.to_string()))?;
    write::write_atomic(file, &b, false)?;
    Ok(())
}

/// Marks `path` clarified, newest first.
fn mark_done(file: &Path, path: &str) -> Result<(), EditError> {
    edit_done(file, |done| {
        if !done.iter().any(|p| p == path) {
            done.insert(0, path.to_string());
            cap_done(done);
        }
        true
    })
}

/// Keeps every source and the newest 1000 of the rest. A source stays for good: this list is all
/// that keeps one read but cited by no page out of the Inbox, however long ago it was clarified.
fn cap_done(done: &mut Vec<String>) {
    let mut others = 0;
    done.retain(|p| {
        p.starts_with("sources/") || {
            others += 1;
            others <= 1000
        }
    });
}

/// A capture is in the Inbox while its file is there, no wiki page cites it, and it hasn't been
/// clarified here, however many captures came after it. One clarified, or whose file was deleted,
/// leaves the extensions' Inbox list for good (a file is only counted deleted while `sources/` is
/// there, so a vault that's offline for a moment doesn't empty it).
fn captures(svc: &VaultService, root: &Path) -> Vec<InboxItem> {
    let done = captures_done();
    let reachable = root.join("sources").is_dir();
    let pending = crate::nativehost::inbox(&crate::platform::data_dir(), |c| {
        c.path.as_ref().is_none_or(|p| done.contains(p) || (reachable && !root.join(p).is_file()))
    });
    let mut seen = std::collections::HashSet::new();
    let fresh: Vec<_> = pending
        .into_iter()
        .filter_map(|c| c.path.clone().map(|p| (p, c)))
        .filter(|(p, _)| seen.insert(p.clone()) && root.join(p).is_file())
        .collect();
    let paths: Vec<String> = fresh.iter().map(|(p, _)| p.clone()).collect();
    let ingested = svc.with_index(|ix, _| ix.ingested(&paths).map_err(|e| e.to_string())).unwrap_or_else(|_| vec![false; paths.len()]);
    let stem = |path: &str| path.rsplit('/').next().unwrap_or(path).trim_end_matches(".md").to_string();
    let mut out: Vec<InboxItem> = fresh
        .into_iter()
        .zip(ingested)
        .filter(|(_, ing)| !ing)
        .map(|((path, c), _)| {
            // Date a synced item by when it happened (its message/meeting time), else by capture time.
            let when = c.item_date.as_deref().unwrap_or(&c.at);
            let stamp = chrono::DateTime::parse_from_rfc3339(when)
                .ok()
                .map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string());
            InboxItem { kind: "capture", text: stem(&path), path, line: 0, line_text: c.what, stamp, block: None, action: None }
        })
        .collect();
    // Every other source no wiki page cites and not yet clarified here: a file dropped or imported
    // into Sources, or put in sources/ from outside the app, waits here too, newest first.
    let others = svc
        .with_index(|ix, _| {
            let files = ix.list(Some("source"))?;
            let paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
            Ok(files.into_iter().zip(ix.ingested(&paths)?).collect::<Vec<_>>())
        })
        .unwrap_or_default();
    let mut others: Vec<_> =
        others.into_iter().filter(|(f, ing)| !ing && !done.contains(&f.path) && seen.insert(f.path.clone())).map(|(f, _)| f).collect();
    others.sort_by_key(|f| std::cmp::Reverse(f.mtime));
    out.extend(others.into_iter().map(|f| {
        let stamp =
            chrono::DateTime::from_timestamp_millis(f.mtime).map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string());
        InboxItem {
            kind: "capture",
            text: stem(&f.path),
            line_text: what_file(&f.path).into(),
            path: f.path,
            line: 0,
            stamp,
            block: None,
            action: None,
        }
    }));
    out
}

/// What a source file is, for its Inbox row: "Word document", "PDF"…
fn what_file(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).as_deref() {
        Some("md") => "Note",
        Some("pdf") => "PDF",
        Some("doc" | "docx") => "Word document",
        Some("ppt" | "pptx") => "PowerPoint",
        Some("xls" | "xlsx" | "csv") => "Spreadsheet",
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "heic") => "Image",
        Some("txt") => "Text",
        Some("vtt") => "Transcript",
        _ => "File",
    }
}

/// A source restored from the Trash is in the Inbox again, whatever was done with it before.
pub fn forget_clarified(path: &str) {
    let _ = forget_done(&captures_done_file(), path);
}

fn forget_done(file: &Path, path: &str) -> Result<(), EditError> {
    edit_done(file, |done| {
        let n = done.len();
        done.retain(|p| p != path);
        done.len() != n
    })
}

/// The captures clarified (or ingested) from the Inbox: their paths.
pub fn clarified() -> Vec<String> {
    captures_done()
}

/// A source an ingest finished with: it leaves the Inbox whether or not a page cites it now, as its
/// actions are on its initiatives (D-20261118-09). Kept in Sources.
pub fn ingested(path: &str) {
    if let Err(e) = mark_done(&captures_done_file(), path) {
        crate::applog!("inbox: couldn't mark {path} ingested: {}", e.message());
    }
    if let Err(e) = edit_done(&sources_read_file(), |read| {
        if read.iter().any(|p| p == path) {
            return false;
        }
        read.push(path.to_string());
        true
    }) {
        crate::applog!("inbox: couldn't note {path} read: {}", e.message());
    }
}

/// The sources an ingest has read, whatever came of them, for Wiki health: one read with nothing
/// in it worth citing isn't "not yet ingested" (D-20261118-28). Every one, not capped like the
/// Inbox's list; started from that list the first time, as its ingested sources were read.
fn sources_read_file() -> PathBuf {
    crate::platform::data_dir().join("sources-read.json")
}

pub fn sources_read() -> std::collections::HashSet<String> {
    let f = sources_read_file();
    if !f.exists() {
        let seed: Vec<String> = captures_done().into_iter().filter(|p| p.starts_with("sources/")).collect();
        let _ = brainstead_core::write::write_atomic(&f, &serde_json::to_vec(&seed).unwrap_or_default(), false);
    }
    read_done(&f).into_iter().collect()
}

/// A capture clarified in the Inbox (made a task, ingested or kept): it leaves the Inbox.
#[tauri::command]
pub async fn inbox_capture_done(path: String) -> Res<()> {
    writing(move || mark_done(&captures_done_file(), &path)).await
}

/// Keep in Sources: the capture leaves the Inbox, kept; a transcript kept so is one the daily
/// check's catch-up never moves to the Trash.
#[tauri::command]
pub async fn inbox_capture_kept(path: String) -> Res<()> {
    writing(move || {
        mark_done(&captures_done_file(), &path)?;
        crate::changes::keep_transcripts(std::slice::from_ref(&path));
        Ok(())
    })
    .await
}

/// An initiative action's line after `edit` (its status, the task it became), without writing it:
/// the MCP's clarify_inbox sends it as a change, the Inbox writes it with `initiative_action_set`.
#[tauri::command]
pub fn initiative_action_line(line_text: String, edit: brainstead_core::initiatives::ActionEdit) -> Res<String> {
    brainstead_core::initiatives::with_action_line(&line_text, &edit).map_err(invalid)
}

/// Changes an initiative action's line in place, as the Inbox does when it's accepted, done or
/// dropped (D-20261118-12); ⌘Z undoes it.
#[tauri::command]
pub async fn initiative_action_set(
    app: AppHandle,
    path: String,
    line: usize,
    line_text: String,
    change: brainstead_core::initiatives::ActionEdit,
) -> Res<Edited> {
    writing(move || {
        if !brainstead_core::initiatives::is_initiative(&path) {
            return Err(invalid(format!("Not an initiative: {path}")));
        }
        let verb = match (change.status, change.task.as_deref()) {
            (Some(brainstead_core::initiatives::Status::Done), _) => "Marked done",
            (Some(brainstead_core::initiatives::Status::Dropped), _) => "Dropped",
            (_, Some(t)) if !t.is_empty() => "Made a task of",
            _ => "Changed",
        };
        // An action is a plain list item, not a task: edited as any line is.
        crate::edits::edit_any_line(&app, &path, line, &line_text, verb, |l| {
            brainstead_core::initiatives::with_action_line(l, &change).map_err(write::WriteError::Invalid)
        })
    })
    .await
}

/// Sets a task's `#context/…` tags (none clears them).
#[tauri::command]
pub async fn task_set_contexts(app: AppHandle, path: String, line: usize, line_text: String, contexts: Vec<String>) -> Res<Edited> {
    writing(move || {
        let verb = if contexts.is_empty() { "Cleared the contexts of" } else { "Set the contexts of" };
        edit(&app, &path, line, &line_text, verb, |l| write::with_contexts(l, &contexts))
    })
    .await
}

/// Sets a task's `[effort:: …]` (15m, 1h, 1h30m, 2d), or with None clears it.
#[tauri::command]
pub async fn task_set_effort(app: AppHandle, path: String, line: usize, line_text: String, effort: Option<String>) -> Res<Edited> {
    writing(move || {
        let effort = effort.filter(|e| !e.trim().is_empty());
        let verb = if effort.is_some() { "Set the effort of" } else { "Cleared the effort of" };
        edit(&app, &path, line, &line_text, verb, |l| write::with_effort(l, effort.as_deref()))
    })
    .await
}

/// Links a task to a project note (`[[Project. Name]]`), in place of any project it links now, or
/// with None unlinks it. A task written in a project note belongs to it whatever it links, and one
/// in a project's member note (its `Project:` line) falls back to that project once unlinked.
#[tauri::command]
pub async fn task_set_project(app: AppHandle, path: String, line: usize, line_text: String, project_path: Option<String>) -> Res<Edited> {
    writing(move || {
        if let Some(p) = &project_path {
            if !projects::is_project_path(p) {
                return Err(invalid(format!("Not a project note: {p}")));
            }
        }
        let svc = app.state::<VaultService>();
        // Which of the line's links go to a project note, by the index (file name, then alias).
        let targets: Vec<String> = brainstead_core::links::parse_links(&brainstead_core::markdown::lines(&line_text, 0))
            .into_iter()
            .map(|l| l.target)
            .filter(|t| !t.is_empty())
            .collect();
        let resolved = svc.with_index(|ix, _| ix.resolve(&targets))?;
        let to_project: Vec<String> = targets
            .into_iter()
            .zip(resolved)
            .filter(|(t, r)| r.as_deref().is_some_and(projects::is_project_path) || projects::is_project_path(&format!("{t}.md")))
            .map(|(t, _)| t)
            .collect();
        let stem = project_path.as_deref().map(|p| brainstead_core::filename::stem(p).to_string());
        let verb = if project_path.is_some() { "Set the project of" } else { "Cleared the project of" };
        edit(&app, &path, line, &line_text, verb, |l| {
            Ok(write::with_project_link(l, stem.as_deref(), |t| to_project.iter().any(|x| x == &brainstead_core::links::nfc(t))))
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Created {
    path: String,
    undo: String,
}

/// Creates `Project. <name>.md` with its properties and headings. Undo deletes it, if it's
/// unchanged since.
#[tauri::command]
pub async fn project_create(app: AppHandle, name: String, status: String, area: Option<String>, outcome: Option<String>) -> Res<Created> {
    writing(move || {
        writable(&app.state::<AppState>())?;
        let svc = app.state::<VaultService>();
        let root = root(&svc)?;
        let (rel, ch) = projects::create_project(&root, &name, &status, area.as_deref(), outcome.as_deref())?;
        let undo = push_files(&app, &root, format!("Created the project “{}”", projects::project_name(&rel)), std::slice::from_ref(&ch));
        written(&app, &[ch.path]);
        Ok(Created { path: rel, undo })
    })
    .await
}

/// Adds `- [ ] text` (`text` without the checkbox) at the end of a project's `## heading`, Next actions when None.
#[tauri::command]
pub async fn project_add_task(app: AppHandle, path: String, text: String, heading: Option<String>) -> Res<Edited> {
    writing(move || {
        writable(&app.state::<AppState>())?;
        let svc = app.state::<VaultService>();
        let abs = project_of(&svc, &path)?;
        let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() {
            return Err(invalid("Nothing to add.".into()));
        }
        let item = format!("- [ ] {t}");
        // Next actions unless the window names another section (Waiting for, from the Inbox).
        let heading = heading.filter(|h| !h.trim().is_empty()).unwrap_or_else(|| projects::NEXT_ACTIONS.to_string());
        let (i, ch) = write::add_task_under(&abs, &heading, &item)?;
        let label = format!("Added “{}” to {}", task_label(&item), projects::project_name(&path));
        let undo = push_files(&app, &root(&svc)?, label, std::slice::from_ref(&ch));
        written(&app, &[abs]);
        Ok(Edited { line: i, line_text: item, undo: Some(undo) })
    })
    .await
}

/// Adds `- [ ] text` at the top of the To Do list's `#### Other`, as Quick capture does, but
/// undoable with ⌘Z (the weekly review's suggestions).
#[tauri::command]
pub async fn task_add(app: AppHandle, text: String) -> Res<Edited> {
    writing(move || {
        writable(&app.state::<AppState>())?;
        let svc = app.state::<VaultService>();
        let root = root(&svc)?;
        let abs = root.join(inbox::TODO_LIST);
        let before = std::fs::read_to_string(&abs).ok();
        let item = write::capture_task(&abs, &text)?;
        let after = std::fs::read_to_string(&abs).unwrap_or_default();
        let ch = FileChange { path: abs.clone(), before, version: write::version(after.as_bytes()) };
        let undo = push_files(&app, &root, format!("Added “{}” to the To Do list", task_label(&item)), std::slice::from_ref(&ch));
        written(&app, &[abs]);
        let line = after.lines().position(|l| l == item).unwrap_or(0);
        Ok(Edited { line, line_text: item, undo: Some(undo) })
    })
    .await
}

/// Changes a project's `status` (active, on-hold, someday, done), `area` or `outcome`; None or
/// empty removes the property. Returns the toast's undo label.
#[tauri::command]
pub async fn project_set(app: AppHandle, path: String, key: String, value: Option<String>) -> Res<String> {
    writing(move || {
        writable(&app.state::<AppState>())?;
        let svc = app.state::<VaultService>();
        let abs = project_of(&svc, &path)?;
        let value = value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let value = match (key.as_str(), value) {
            ("status", Some(v)) => {
                Some(projects::parse_status(&v).ok_or_else(|| invalid(format!("Not a project status: {v}")))?.to_string())
            }
            ("area" | "outcome" | "status", v) => v,
            _ => return Err(invalid(format!("Projects here have a status, area and outcome, not “{key}”."))),
        };
        let ch = write::set_property(&abs, &key, value.as_deref())?;
        let name = projects::project_name(&path);
        let label = match (key.as_str(), value.as_deref()) {
            ("status", Some("done")) => format!("Marked “{name}” complete"),
            ("status", Some("on-hold")) => format!("Put “{name}” on hold"),
            ("status", Some("someday")) => format!("Moved “{name}” to someday"),
            ("status", _) => format!("Made “{name}” active"),
            (k, Some(_)) => format!("Set the {k} of “{name}”"),
            (k, None) => format!("Cleared the {k} of “{name}”"),
        };
        let undo = push_files(&app, &root(&svc)?, label, std::slice::from_ref(&ch));
        written(&app, &[abs]);
        Ok(undo)
    })
    .await
}

/// Renames an area: sets `area` on each project note in `paths` (the area's projects, as the
/// screen lists them), all undone together. Returns the toast's undo label.
#[tauri::command]
pub async fn projects_set_area(app: AppHandle, paths: Vec<String>, from: String, to: String) -> Res<String> {
    writing(move || {
        writable(&app.state::<AppState>())?;
        let svc = app.state::<VaultService>();
        let to = to.trim().to_string();
        if to.is_empty() {
            return Err(invalid("Give the area a name.".into()));
        }
        if to.contains('\n') {
            return Err(invalid("An area's name is one line.".into()));
        }
        let root = root(&svc)?;
        let abs = paths.iter().map(|p| project_of(&svc, p)).collect::<Res<Vec<_>>>()?;
        let mut changes = Vec::new();
        let mut failed = None;
        for a in &abs {
            match write::set_property(a, "area", Some(&to)) {
                Ok(ch) => changes.push(ch),
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            }
        }
        // What was written stays undoable even when a later note refused.
        let undo = if changes.is_empty() {
            String::new()
        } else {
            push_files(&app, &root, format!("Renamed the area “{from}” to “{to}”"), &changes)
        };
        written(&app, &changes.iter().map(|c| c.path.clone()).collect::<Vec<_>>());
        match failed {
            Some(e) => Err(e.into()),
            None => Ok(undo),
        }
    })
    .await
}

/// Removes a thought from the Scratchpad: `line` is its heading's line and `text` its whole block
/// (`InboxItem.block`), refused as stale if it's changed. Returns the toast's undo label.
#[tauri::command]
pub async fn inbox_remove_thought(app: AppHandle, line: usize, text: String) -> Res<String> {
    writing(move || {
        writable(&app.state::<AppState>())?;
        let svc = app.state::<VaultService>();
        let root = root(&svc)?;
        let abs = root.join(inbox::SCRATCHPAD);
        let ch = inbox::remove_block(&abs, line, &text)?;
        let undo = push_files(&app, &root, "Removed a thought from the Scratchpad".into(), std::slice::from_ref(&ch));
        written(&app, &[abs]);
        Ok(undo)
    })
    .await
}

/// Clarifies a To Do list task into a project: takes its line out of the To Do list and adds
/// `new_line` at the end of the project's `## heading` (Next actions, Waiting for), both or neither.
/// Returns where it is in the project.
#[tauri::command]
pub async fn inbox_move_task(
    app: AppHandle,
    line: usize,
    line_text: String,
    to_path: String,
    heading: String,
    new_line: String,
) -> Res<Edited> {
    writing(move || {
        writable(&app.state::<AppState>())?;
        let svc = app.state::<VaultService>();
        let root = root(&svc)?;
        let from = root.join(inbox::TODO_LIST);
        let to = vault_path(&svc, &to_path)?;
        let (i, chs) = write::move_task(&from, line, &line_text, &to, &heading, &new_line)?;
        let label = format!("Moved “{}” to {}", task_label(&new_line), brainstead_core::filename::stem(&to_path));
        let undo = push_files(&app, &root, label, &chs);
        written(&app, &[to, from]);
        Ok(Edited { line: i, line_text: new_line, undo: Some(undo) })
    })
    .await
}

/// The Inbox's Task: `text` as a task at the end of the To Do list's To Do, with nothing more to
/// set, so it's off the Inbox (which reads only Other). ⌘Z undoes it.
#[tauri::command]
pub async fn todo_add_task(app: AppHandle, text: String) -> Res<Edited> {
    writing(move || {
        writable(&app.state::<AppState>())?;
        let svc = app.state::<VaultService>();
        let root = root(&svc)?;
        let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() {
            return Err(invalid("Nothing to add.".into()));
        }
        let item = format!("- [ ] {t}");
        let abs = root.join(inbox::TODO_LIST);
        let (i, ch) = write::add_task_under_todo(&abs, inbox::TODO_TASKS, &item)?;
        let label = format!("Added “{}” to the To Do list", task_label(&item));
        let undo = push_files(&app, &root, label, std::slice::from_ref(&ch));
        written(&app, &[abs]);
        Ok(Edited { line: i, line_text: item, undo: Some(undo) })
    })
    .await
}

/// The Inbox's Task for a task already on the To Do list (under Other): its line leaves Other and
/// `text` is added at the top of To Do in one write, so a failure leaves the task where it was.
/// ⌘Z undoes it.
#[tauri::command]
pub async fn inbox_task_to_todo(app: AppHandle, line: usize, line_text: String, text: String) -> Res<Edited> {
    writing(move || {
        writable(&app.state::<AppState>())?;
        let svc = app.state::<VaultService>();
        let root = root(&svc)?;
        let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() {
            return Err(invalid("Nothing to add.".into()));
        }
        let item = format!("- [ ] {t}");
        let abs = root.join(inbox::TODO_LIST);
        let (i, ch) = write::move_task_under_todo(&abs, line, &line_text, inbox::TODO_TASKS, &item)?;
        let label = format!("Added “{}” to the To Do list", task_label(&item));
        let undo = push_files(&app, &root, label, std::slice::from_ref(&ch));
        written(&app, &[abs]);
        Ok(Edited { line: i, line_text: item, undo: Some(undo) })
    })
    .await
}

/// The initiatives, for Move to…'s list: (name, path, status), A to Z.
#[tauri::command]
pub async fn initiatives_list(app: AppHandle) -> Res<Vec<(String, String, String)>> {
    crate::blocking(move || {
        let root = root(&app.state::<VaultService>())?;
        let mut v: Vec<_> = brainstead_core::initiatives::all(&root).into_iter().map(|i| (i.name, i.path, i.status)).collect();
        v.sort_by_key(|x| x.0.to_lowercase());
        Ok(v)
    })
    .await
}

/// Moves an initiative's action, whole, to another initiative's Actions (D-20261118-26), as the
/// Inbox's and the page's Move to… do; its task's link follows it. ⌘Z undoes it.
#[tauri::command]
pub async fn initiative_action_move(app: AppHandle, path: String, line: usize, line_text: String, to: String) -> Res<String> {
    writing(move || {
        writable(&app.state::<AppState>())?;
        let svc = app.state::<VaultService>();
        let root = root(&svc)?;
        if !brainstead_core::initiatives::is_initiative(&path) || !brainstead_core::initiatives::is_initiative(&to) {
            return Err(EditError::from("Both pages must be initiatives.".to_string()));
        }
        let (from_abs, to_abs) = (vault_path(&svc, &path)?, vault_path(&svc, &to)?);
        let id = line_text.trim_end().rsplit(' ').next().and_then(|w| w.strip_prefix('^')).unwrap_or("").to_string();
        if id.is_empty() {
            return Err(EditError::from("The action has no id (^a-…) to move it by.".to_string()));
        }
        let mut chs = write::rewrite_pair(&from_abs, &to_abs, |a, b| {
            let lines: Vec<String> = a.lines().map(str::to_string).collect();
            if write::find_line(&lines, line, &line_text).is_none() {
                return Err(write::WriteError::Stale(
                    "This action changed in the file since it was shown. It's been reloaded; try again.".into(),
                ));
            }
            brainstead_core::initiatives::move_action(a, b, &id).map_err(write::WriteError::Invalid)
        })?
        .to_vec();
        // The task made from it links it by page: pointed at the new one.
        let (from_name, to_name) = (brainstead_core::filename::stem(&path).to_string(), brainstead_core::filename::stem(&to).to_string());
        let task_note = brainstead_core::initiatives::parse(&path, &chs[0].before.clone().unwrap_or_default())
            .actions
            .into_iter()
            .find(|a| a.id == id)
            .and_then(|a| a.task)
            .and_then(|t| {
                let name = t.trim().trim_start_matches("[[").trim_end_matches("]]").split(['|', '#']).next()?.trim().to_string();
                svc.with_index(|ix, _| brainstead_core::names::resolve(ix, &name)).ok()?.exact.map(|(p, _)| p)
            });
        if let Some(note) = task_note {
            let abs = root.join(&note);
            if let Ok(src) = std::fs::read_to_string(&abs) {
                if let Some(new) = brainstead_core::initiatives::relink_task(&src, &from_name, &to_name, &id) {
                    write::write_atomic(&abs, new.as_bytes(), false)?;
                    chs.push(FileChange { path: abs, version: write::version(new.as_bytes()), before: Some(src) });
                }
            }
        }
        let label = format!("Moved an action to {to_name}");
        push_files(&app, &root, label.clone(), &chs);
        let paths: Vec<PathBuf> = chs.iter().map(|c| c.path.clone()).collect();
        written(&app, &paths);
        Ok(label)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clarified_source_is_never_dropped_from_the_list() {
        let mut done: Vec<String> = (0..1200).map(|n| format!("sources/Email. Acme {n}.md")).collect();
        done.extend((0..1100).map(|n| format!("Inbox/{n}.md")));
        cap_done(&mut done);
        assert_eq!(done.iter().filter(|p| p.starts_with("sources/")).count(), 1200);
        let others: Vec<_> = done.iter().filter(|p| !p.starts_with("sources/")).collect();
        assert_eq!(others.len(), 1000);
        assert_eq!((others[0].as_str(), others[999].as_str()), ("Inbox/0.md", "Inbox/999.md"));
    }

    #[test]
    fn marking_done_and_forgetting_at_once_lose_neither() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("inbox-captures.json");
        mark_done(&file, "sources/restored.md").unwrap();
        let marks: Vec<_> = (0..16)
            .map(|n| {
                let file = file.clone();
                std::thread::spawn(move || mark_done(&file, &format!("sources/{n}.md")).unwrap())
            })
            .collect();
        let forgets: Vec<_> = (0..16)
            .map(|_| {
                let file = file.clone();
                std::thread::spawn(move || forget_done(&file, "sources/restored.md").unwrap())
            })
            .collect();
        for h in marks.into_iter().chain(forgets) {
            h.join().unwrap();
        }
        let done = read_done(&file);
        assert!((0..16).all(|n| done.contains(&format!("sources/{n}.md"))), "{done:?}");
        assert!(!done.contains(&"sources/restored.md".to_string()));
    }

    /// The Inbox's Task for a To Do list task: the line leaves Other and lands in To Do in one
    /// write. A line that has changed since is refused with the file untouched: the task is never
    /// removed without being added.
    #[test]
    fn an_inbox_task_moves_to_to_do_in_one_write() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join(inbox::TODO_LIST);
        let src = "#### To Do\n\n- [ ] Ring Maya\n\n#### Other\n\n- [ ] Book the room\n- [ ] Pay Acme\n";
        std::fs::write(&p, src).unwrap();
        let stale = write::move_task_under_todo(&p, 6, "- [ ] Book a room", inbox::TODO_TASKS, "- [ ] Book the room 📅 2026-11-01");
        assert!(matches!(stale, Err(write::WriteError::Stale(_))));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), src);
        let (i, ch) =
            write::move_task_under_todo(&p, 6, "- [ ] Book the room", inbox::TODO_TASKS, "- [ ] Book the room 📅 2026-11-01").unwrap();
        assert_eq!(i, 2);
        assert_eq!(ch.before.as_deref(), Some(src));
        assert_eq!(
            std::fs::read_to_string(&p).unwrap(),
            "#### To Do\n\n- [ ] Book the room 📅 2026-11-01\n- [ ] Ring Maya\n\n#### Other\n\n- [ ] Pay Acme\n"
        );
    }
}
