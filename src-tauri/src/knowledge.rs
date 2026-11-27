// Copyright © 2026 Wayne Davies. Free software under the GNU General Public License, version 3 or later.
// See LICENSE for the full text.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wiki health (stage 7a): runs the lint in the background whenever the index changes, keeps
//! a day-by-day count for the trend, and applies its safe fixes (cross-links, dates, log lines, system-note headers)
//! straight away, keeping the pages' modification times. Its other fixes are agent changes
//! (src/changes.rs).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use brainstead_core::lint::{self, Report};
use brainstead_core::proposals::{self, Kind, Origin};
use brainstead_core::reviews;
use brainstead_core::write::{self, FileChange};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::edits::{writable, written, EditError, FileUndo, Res, UndoEntry, UndoStack};
use crate::platform;
use crate::vault::VaultService;
use crate::AppState;

const LOG: &str = "log.md";

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

fn invalid(m: impl Into<String>) -> EditError {
    write::WriteError::Invalid(m.into()).into()
}

fn root(app: &AppHandle) -> Res<PathBuf> {
    Ok(app.state::<VaultService>().root().ok_or("No vault is open.".to_string())?)
}

fn read_opt(p: &Path) -> Option<String> {
    std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

// ── Wiki health ──────────────────────────────────────────────────────────

/// What's kept in `health.json`: duplicate pairs marked as not duplicates, issues ignored, and
/// each day's counts.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Kept {
    dismissed: Vec<String>,
    history: BTreeMap<String, Day>,
    /// Each system note's callout as last seen intact, to put back if it goes.
    callouts: BTreeMap<String, String>,
    /// Issues ignored (`lint::ignore_key`), with their page's version then: back when it changes.
    ignored: BTreeMap<String, String>,
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Day {
    total: usize,
    decisions: usize,
}

fn kept_path() -> PathBuf {
    platform::data_dir().join("health.json")
}

fn kept() -> Kept {
    kept_at(&kept_path())
}

fn kept_at(path: &Path) -> Kept {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Held for every read-modify-write of `health.json`, so a run of the checks saving it and an
/// Ignore or a Not duplicates made meanwhile never write over each other.
static KEPT: Mutex<()> = Mutex::new(());

/// Runs `f` on `health.json` as it is now and saves what it leaves, nothing else changing the
/// file in between.
fn with_kept<T>(f: impl FnOnce(&mut Kept) -> T) -> T {
    with_kept_at(&kept_path(), f)
}

fn with_kept_at<T>(path: &Path, f: impl FnOnce(&mut Kept) -> T) -> T {
    let _one = crate::lock(&KEPT);
    let mut k = kept_at(path);
    let out = f(&mut k);
    if let Ok(j) = serde_json::to_vec_pretty(&k) {
        let _ = write::write_atomic(path, &j, false);
    }
    out
}

/// The last report, and the index's state it was made from.
#[derive(Default)]
pub struct Health {
    report: Mutex<Option<Report>>,
    seen: Mutex<i64>,
    /// Held while the checks run, so two runs never overlap.
    running: Mutex<()>,
    /// When the index last changed (`vault_changed`), until the checks have run since.
    changed_at: Mutex<Option<std::time::Instant>>,
}

/// The checks rerun once the vault has been quiet this long after a change.
const QUIET: Duration = Duration::from_millis(400);

/// The index changed (vault.rs): the checks rerun once it's quiet for `QUIET`.
pub fn vault_changed(app: &AppHandle) {
    *app.state::<Health>().changed_at.lock().unwrap() = Some(std::time::Instant::now());
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthView {
    report: Option<Report>,
    /// Day by day, oldest first, the last 8 weeks.
    history: Vec<(String, Day)>,
    ran_at: Option<String>,
}

pub(crate) fn run_lint(app: &AppHandle) -> Option<Report> {
    let h = app.state::<Health>();
    let _one = h.running.lock().unwrap();
    let root = app.state::<VaultService>().root()?;
    let dismissed: HashSet<String> = kept().dismissed.into_iter().collect();
    let mut r = lint::run_read(&root, today(), &dismissed, &crate::gtd::sources_read());
    lint::without_read_sources(&mut r, &root, &lint::read_at(&crate::platform::data_dir()));
    let refresh = app.state::<AppState>().settings.lock().unwrap().ui.get("refreshStale").and_then(|v| v.as_bool()).unwrap_or(false);
    if refresh {
        hold_waiting(&mut r, &root, &crate::daily_check::refreshed());
    }
    // Claims with no citation, from the contradiction check's cached claims (none until it runs).
    r.checks.push(crate::contradict::uncited_check(&root));
    // Finished with `health.json` as it is once the checks are done, not as it was when they
    // started, so an Ignore made meanwhile isn't lost; the report is kept while it's still held.
    with_kept(|k| {
        finish(&root, k, &mut r);
        *h.report.lock().unwrap() = Some(r.clone());
    });
    let _ = app.emit("health-changed", Counts { decisions: r.needs_decision(), total: r.total() });
    Some(r)
}

/// With the daily check ingesting changed sources again, a synced thread that's grown since it was
/// cited is the daily check's to catch up, not a Health issue: it moves to `waiting` (still Changed
/// in Sources) until the daily check has tried it at the version it is now (`tried`, path →
/// version), when it's listed again if the pages are still behind (D-20261120-08).
fn hold_waiting(r: &mut Report, root: &Path, tried: &std::collections::BTreeMap<String, String>) {
    let Some(c) = r.checks.iter_mut().find(|c| c.id == "changed-sources") else { return };
    let mut waiting = Vec::new();
    c.items.retain(|i| {
        let Some(p) = i.page.as_deref().filter(|p| lint::is_synced_thread(p)) else { return true };
        let now = std::fs::read(root.join(p)).ok().map(|b| brainstead_core::write::version(&b));
        if now.is_some() && tried.get(p) == now.as_ref() {
            return true;
        }
        waiting.push(p.to_string());
        false
    });
    r.waiting = waiting;
}

/// A run's report finished with what `health.json` keeps (`k`), and that brought up to date: the
/// system notes' headers checked, pairs marked not duplicates and ignored issues left out (an
/// ignore whose issue has gone, or whose page has changed, dropped), and today's counts.
fn finish(root: &Path, k: &mut Kept, r: &mut Report) {
    r.checks.push(callout_check(root, &mut k.callouts));
    if let Some(c) = r.checks.iter_mut().find(|c| c.id == "duplicates") {
        c.items.retain(|i| !pair_of(i).is_some_and(|p| k.dismissed.contains(&p)));
    }
    lint::without_ignored(r, &mut k.ignored, &|p| page_version(root, p), &|p| read_opt(&root.join(p)));
    k.history.insert(today().to_string(), Day { total: r.total(), decisions: r.needs_decision() });
    let cutoff = (today() - chrono::Duration::days(56)).to_string();
    k.history.retain(|d, _| *d >= cutoff);
}

/// A possible duplicate's pair, as `health.json` keeps it.
fn pair_of(i: &lint::Item) -> Option<String> {
    i.page.as_deref().zip(i.pages.first()).map(|(x, y)| lint::pair_key(x, y))
}

/// System notes (the To Do list, the summaries' notes and the rest, by name) whose system-note
/// callout has gone or no longer reads as one: other parts of Brainstead look for it. Each callout
/// seen intact is remembered (`known`), so the fix can put it back.
fn callout_check(root: &Path, known: &mut BTreeMap<String, String>) -> lint::Check {
    let mut items = Vec::new();
    let names = std::fs::read_dir(root).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok());
    for name in names.filter(|n| {
        n.ends_with(".md") && brainstead_core::rename::is_system(n) && !brainstead_core::vault::SCHEMA_FILES.contains(&n.as_str())
    }) {
        let Some(text) = read_opt(&root.join(&name)) else { continue };
        match brainstead_core::rename::system_callout(&text) {
            Some((a, b)) => {
                known.insert(name, text[a..b].to_string());
            }
            None if known.contains_key(&name) => items.push(lint::Item {
                text: format!("{}: its system-note header is gone", brainstead_core::filename::stem(&name)),
                page: Some(name.clone()),
                detail: Some("Put it back as it was".into()),
                safe: true,
                ..Default::default()
            }),
            None => {}
        }
    }
    lint::Check { id: "system-callouts", title: "System notes missing their header", classic: false, ignored: 0, items }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Counts {
    decisions: usize,
    total: usize,
}

/// Reruns the checks once the vault is quiet after a change (`vault_changed`), so an edit made
/// anywhere (Changes, Ask, another editor) shows within a second; and at start, and whenever the
/// index's stamp moves without a change being heard, looked at every 5 seconds.
pub fn watch_health(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut looked = std::time::Instant::now() - Duration::from_secs(5);
        loop {
            let h = app.state::<Health>();
            let heard = h.changed_at.lock().unwrap().is_some_and(|t| t.elapsed() >= QUIET);
            if heard || looked.elapsed() >= Duration::from_secs(5) {
                looked = std::time::Instant::now();
                let stamp = app.state::<VaultService>().with_index(|ix, _| Ok(ix.stats().map(|s| s.updated_at).unwrap_or(0))).unwrap_or(0);
                let moved = stamp != 0 && *h.seen.lock().unwrap() != stamp;
                if heard || moved {
                    *h.changed_at.lock().unwrap() = None;
                    *h.seen.lock().unwrap() = stamp;
                    run_lint(&app);
                }
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    });
}

#[tauri::command]
pub async fn health_report(app: AppHandle, fresh: bool) -> Result<HealthView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let cached = app.state::<Health>().report.lock().unwrap().clone();
        let report = if fresh || cached.is_none() { run_lint(&app) } else { cached };
        let history = kept().history.into_iter().collect();
        Ok(HealthView { report, history, ran_at: Some(proposals::now_local()) })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A safe fix the window asks for: a check's item, by its page and name.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    check: String,
    page: String,
    name: Option<String>,
    detail: Option<String>,
}

/// A page with its safe fixes made, not yet written.
struct FixedPage {
    page: String,
    before: String,
    after: String,
    /// What was fixed, for the log line.
    what: Vec<String>,
    /// A system note's header was put back.
    header: bool,
}

/// The safe fixes worked out, page by page, and how many unlogged writes are to be logged.
/// `callouts` are the system notes' headers as last seen whole. `day`, when given, is the day
/// `updated:` is set to in place of the file's own date: the day a write that moves the file's
/// date is made.
fn fixed_pages(root: &Path, fixes: &[Fix], callouts: &BTreeMap<String, String>, day: Option<&str>) -> Res<(Vec<FixedPage>, usize)> {
    let mut by_page: BTreeMap<String, Vec<&Fix>> = BTreeMap::new();
    let mut unlogged = 0;
    for f in fixes {
        match f.check.as_str() {
            "missing-crossrefs" | "stale-dates" | "system-callouts" | "broken-properties" => {
                by_page.entry(f.page.clone()).or_default().push(f)
            }
            "unlogged-writes" => unlogged += 1,
            other => return Err(invalid(format!("{other} has no safe fix."))),
        }
    }
    let mut pages = Vec::new();
    for (page, fs) in &by_page {
        brainstead_core::trash::safe_rel(page).map_err(EditError::from)?;
        let Some(before) = read_opt(&root.join(page)) else { continue };
        let mut text = before.clone();
        let mut what: Vec<String> = Vec::new();
        let mut header = false;
        for f in fs {
            let next = match (f.check.as_str(), f.name.as_deref(), f.detail.as_deref()) {
                ("missing-crossrefs", Some(n), _) => lint::link_first_mention(&text, n).inspect(|_| what.push(format!("linked {n}"))),
                ("broken-properties", _, _) => {
                    brainstead_core::frontmatter::repaired(&text).inspect(|_| what.push("properties repaired".into()))
                }
                ("stale-dates", _, Some(d)) => lint::fix_updated(&text, day.unwrap_or(d)).inspect(|_| what.push("updated date".into())),
                ("system-callouts", _, _) => callouts
                    .get(page)
                    .filter(|_| brainstead_core::rename::system_callout(&text).is_none())
                    .map(|c| brainstead_core::rename::with_callout(&text, c))
                    .inspect(|_| {
                        header = true;
                        what.push("system-note header put back".into())
                    }),
                _ => None,
            };
            if let Some(t) = next {
                text = t;
            }
        }
        if text != before {
            pages.push(FixedPage { page: page.clone(), before, after: text, what, header });
        }
    }
    Ok((pages, unlogged))
}

/// One safe fix as a change to submit to Changes.
#[derive(Debug, Serialize)]
pub struct FixChange {
    page: String,
    title: String,
    instruction: brainstead_core::changes::Instruction,
    /// Why only the user can accept it: a system note's header put back.
    hold: Option<String>,
}

/// An assistant's safe fixes (the MCP's fix_health): what `health_fix_now` would write, worked out
/// and not written, one change a page, for the window to submit to Changes, where they're
/// recorded, held by its rules and can be reverted. A header put back is always held (changing a
/// system note's header is the user's to accept, D-20261005-08). `updated:` is `today`, the day
/// the write is made, since a write through Changes moves the file's date. Unlogged writes are
/// logged by the changes' own log lines; with no page to fix, by a line added to `log.md`.
fn fix_changes(root: &Path, fixes: &[Fix], callouts: &BTreeMap<String, String>, now: chrono::NaiveDateTime) -> Res<Vec<FixChange>> {
    let today = now.date().to_string();
    let (pages, unlogged) = fixed_pages(root, fixes, callouts, Some(&today))?;
    let mut out: Vec<FixChange> = pages
        .into_iter()
        .map(|p| FixChange {
            title: format!("Wiki health: {}", p.what.join(", ")),
            instruction: brainstead_core::changes::from_texts(Some(&p.before), &proposals::bump_updated(&p.before, &p.after, &today)),
            hold: p.header.then(|| "It puts back the note's system-note header, which other parts of Brainstead rely on.".to_string()),
            page: p.page,
        })
        .collect();
    if out.is_empty() && unlogged > 0 {
        if let Some(before) = read_opt(&root.join(LOG)) {
            let summary = format!("logged {unlogged} wiki write{}", if unlogged == 1 { "" } else { "s" });
            let entry = reviews::log_entry("lint-fix", "Wiki health", Some(&summary), now);
            out.push(FixChange {
                page: LOG.into(),
                title: format!("Wiki health: {summary}"),
                instruction: brainstead_core::changes::from_texts(Some(&before), &reviews::log_insert(&before, &entry)),
                hold: None,
            });
        }
    }
    if out.is_empty() {
        return Err(invalid("Nothing needed fixing any more."));
    }
    Ok(out)
}

/// Applies safe fixes: a link at a name's first plain mention, `updated:` set to the file's date,
/// and a `log.md` line for the fixes (which also logs any unlogged writes). Pages keep their
/// modification times. One undo for all of them.
fn health_fix_now(app: AppHandle, fixes: Vec<Fix>) -> Res<String> {
    writable(&app.state::<AppState>())?;
    let root = root(&app)?;
    let (pages, unlogged) = fixed_pages(&root, &fixes, &kept().callouts, None)?;
    let mut changes: Vec<FileChange> = Vec::new();
    let mut what: Vec<String> = Vec::new();
    for p in pages {
        let abs = root.join(&p.page);
        let v = write::save_file_as(&abs, &p.after, &write::version(p.before.as_bytes()), true)?;
        changes.push(FileChange { path: abs, before: Some(p.before), version: v });
        what.extend(p.what);
    }
    if changes.is_empty() && unlogged == 0 {
        return Err(invalid("Nothing needed fixing any more."));
    }
    let pages = changes.len();
    if unlogged > 0 {
        what.push(format!("logged {unlogged} wiki write{}", if unlogged == 1 { "" } else { "s" }));
    }
    let summary = what.join(", ");
    let log = root.join(LOG);
    let log_existed = log.exists();
    let log_before = read_opt(&log).unwrap_or_default();
    let entry = reviews::log_entry("lint-fix", "Wiki health", Some(&summary), chrono::Local::now().naive_local());
    let log_after = reviews::log_insert(&log_before, &entry);
    let v = if log_existed {
        write::save_file(&log, &log_after, &write::version(log_before.as_bytes()))?
    } else {
        write::create_file(&log, &log_after)?
    };
    changes.push(FileChange { path: log.clone(), before: log_existed.then_some(log_before), version: v });
    let label = if pages == 0 {
        "Logged the wiki's writes".to_string()
    } else {
        format!("Fixed {pages} page{}", if pages == 1 { "" } else { "s" })
    };
    push_undo(&app, &root, label.clone(), &changes);
    written(&app, &changes.iter().map(|c| c.path.clone()).collect::<Vec<_>>());
    settled(&app, |check, i| {
        fixes.iter().any(|f| f.check == check && i.page.as_deref() == Some(f.page.as_str()) && i.name == f.name && i.detail == f.detail)
    });
    Ok(label)
}

/// The daily check's safe fixes: every one Wiki health lists, as Fix safe issues makes them, but
/// a system note's header, which only the user puts back (D-20261005-08). What it did, for the
/// check's summary.
pub(crate) fn daily_safe_fixes(app: &AppHandle) -> String {
    let Some(report) = run_lint(app) else { return "safe fixes not run: no vault".into() };
    let fixes: Vec<Fix> = report
        .checks
        .iter()
        .filter(|c| c.id != "system-callouts")
        .flat_map(|c| c.items.iter().filter(|i| i.safe).map(move |i| (c.id, i)))
        .filter_map(|(check, i)| {
            Some(Fix { check: check.to_string(), page: i.page.clone()?, name: i.name.clone(), detail: i.detail.clone() })
        })
        .collect();
    if fixes.is_empty() {
        return "no safe fixes to make".into();
    }
    match health_fix_now(app.clone(), fixes) {
        Ok(label) => format!("safe fixes: {}", label.to_lowercase()),
        Err(e) => format!(
            "safe fixes not made: {}",
            serde_json::to_value(&e).ok().and_then(|v| v["message"].as_str().map(String::from)).unwrap_or_default()
        ),
    }
}

/// What Reshape pages did.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reshaped {
    /// The run's group in Changes, to revert it all.
    run: String,
    applied: usize,
    /// Pages it couldn't change, and why.
    failed: Vec<String>,
    /// Pages left for the user: they need a decision first.
    left: usize,
}

/// Reshape pages (D-20261006-06): every page not in the shape that can be reshaped by itself,
/// or the pages named (by path or name, reshaped as proposed even when they'd need the user), each
/// one change in Changes in one run, revertable alone or together. One `log.md` line for the run.
/// Tracker notes are reshaped to the tracker shape only when named.
fn health_reshape_now(app: AppHandle, pages: Option<Vec<String>>, unattended: bool) -> Res<Reshaped> {
    use brainstead_core::pageshape;
    writable(&app.state::<AppState>())?;
    let root = root(&app)?;
    let named = |path: &str| {
        pages.as_ref().map(|ps| {
            ps.iter().any(|p| {
                let p = p.trim().trim_start_matches("[[").trim_end_matches("]]");
                p == path || brainstead_core::filename::stem(path).eq_ignore_ascii_case(p)
            })
        })
    };
    let run = format!("{}{}", crate::changes::RESHAPE_RUN, proposals::new_id());
    let origin = Origin {
        kind: "lint".into(),
        label: Some("Reshape pages".into()),
        run: Some(run.clone()),
        trigger: unattended.then(|| "scheduled".into()),
        ..Default::default()
    };
    let mut done = Reshaped { run, applied: 0, failed: vec![], left: 0 };
    let mut found = 0;
    let trackers = match pages {
        // The index's notes, so excluded folders are left out.
        Some(_) => {
            let notes = app.state::<VaultService>().with_index(|ix, _| ix.list(Some("note")))?;
            pageshape::survey_trackers(&root, &notes.into_iter().map(|f| f.path).collect::<Vec<_>>())
        }
        None => vec![],
    };
    for (r, new) in pageshape::survey(&root).into_iter().chain(trackers) {
        let want = named(&r.path);
        found += usize::from(want == Some(true));
        // A tracker named that isn't reshaped says why.
        if want == Some(true) && pageshape::is_tracker(&r.path) {
            if let Some(why) = pageshape::tracker_left_why(&r, new.as_deref()) {
                done.failed.push(format!("{}: {why}", r.path));
                continue;
            }
        }
        let (Some(new), true) = (new, want.unwrap_or(r.auto) && r.report.broken.is_empty()) else {
            done.left += usize::from(want.is_none() && !r.in_shape);
            continue;
        };
        let Some(before) = read_opt(&root.join(&r.path)) else { continue };
        let rp = &r.report;
        let mut reason = if pageshape::is_tracker(&r.path) {
            format!(
                "Put in the tracker shape: {} Log entries, {} sections added (empty).",
                rp.entries,
                rp.added.iter().filter(|a| a.starts_with("## ")).count()
            )
        } else {
            format!(
                "Put in the page shape: {} Timeline entries, {} headings rewritten, {} Source lines added.",
                rp.entries,
                rp.headings.len(),
                rp.added.iter().filter(|a| a.starts_with("Source:")).count()
            )
        };
        if !rp.reasons.is_empty() {
            reason.push_str(&format!(" Reshaped as proposed although {}.", rp.reasons.join("; ")));
        }
        let s = crate::changes::Submit::new(
            &r.path,
            Kind::Edit,
            if pageshape::is_tracker(&r.path) { "Reshaped to the tracker shape" } else { "Reshaped to the page shape" },
            &reason,
            origin.clone(),
            brainstead_core::changes::from_texts(Some(&before), &new),
        );
        match crate::changes::submit(&app, s) {
            Ok(o) if o.applied => done.applied += 1,
            Ok(o) => done.failed.push(format!("{}: {}", r.path, o.message)),
            Err(e) => done.failed.push(format!("{}: {}", r.path, e.message())),
        }
    }
    if let Some(ps) = &pages {
        if found < ps.len() {
            return Err(invalid(format!(
                "Only {found} of the {} pages named are wiki entity or concept pages or Tracker notes.",
                ps.len()
            )));
        }
    }
    if done.applied > 0 {
        let n = done.applied;
        let detail = format!("reshaped {n} page{}", if n == 1 { "" } else { "s" });
        let entry = reviews::log_entry("lint-fix", "Wiki health", Some(&detail), chrono::Local::now().naive_local());
        if let Err(e) = crate::edits::add_log(&root, &entry) {
            crate::applog!("reshape log line: {e}");
        }
        written(&app, &[root.join(LOG)]);
    }
    // Every page it was asked for reshaped: they leave the list at once.
    if done.failed.is_empty() && done.left == 0 {
        settled(&app, |check, i| check == "page-shape" && i.page.as_deref().is_none_or(|p| named(p).unwrap_or(true)));
    } else {
        relint(&app);
    }
    Ok(done)
}

/// A page's version, as an ignored issue remembers it.
fn page_version(root: &Path, page: &str) -> Option<String> {
    std::fs::read(root.join(page)).ok().map(|b| write::version(&b))
}

/// Ignores an issue (its check and its line, as the report gives them) until its page changes,
/// or for an uncited claim until its line does.
fn health_ignore_now(app: AppHandle, check: String, text: String) -> Res<()> {
    let root = root(&app)?;
    let report = app.state::<Health>().report.lock().unwrap().clone();
    let item = report
        .as_ref()
        .and_then(|r| r.check(&check))
        .and_then(|c| c.items.iter().find(|i| i.text == text))
        .cloned()
        .ok_or_else(|| invalid("That issue isn't in Wiki health any more."))?;
    let version = item.page.as_deref().and_then(|p| page_version(&root, p)).unwrap_or_default();
    with_kept(|k| k.ignored.insert(lint::ignore_key(&check, &text), version));
    // Taken out of the last report at once: running every check again takes seconds.
    let h = app.state::<Health>();
    let counts = {
        let mut report = h.report.lock().unwrap();
        report.as_mut().map(|r| {
            if let Some(c) = r.checks.iter_mut().find(|c| c.id == check) {
                let n = c.items.len();
                c.items.retain(|i| i.text != text);
                c.ignored += n - c.items.len();
            }
            Counts { decisions: r.needs_decision(), total: r.total() }
        })
    };
    match counts {
        Some(c) => {
            let _ = app.emit("health-changed", c);
        }
        None => relint(&app),
    }
    Ok(())
}

/// Wiki health's Ignore all, on the checks that offer it (`IGNORE_ALL`): every issue it lists
/// ignored, each until its page (or a claim's line) changes, as Ignore does one. How many.
fn health_ignore_all_now(app: AppHandle, check: String) -> Res<usize> {
    if !IGNORE_ALL.contains(&check.as_str()) {
        return Err(invalid("Ignore all is for stale pages and claims with no citation."));
    }
    let root = root(&app)?;
    let items =
        app.state::<Health>().report.lock().unwrap().as_ref().and_then(|r| r.check(&check)).map(|c| c.items.clone()).unwrap_or_default();
    with_kept(|k| {
        for i in &items {
            let version = i.page.as_deref().and_then(|p| page_version(&root, p)).unwrap_or_default();
            k.ignored.insert(lint::ignore_key(&check, &i.text), version);
        }
    });
    let h = app.state::<Health>();
    let counts = {
        let mut report = h.report.lock().unwrap();
        report.as_mut().map(|r| {
            if let Some(c) = r.checks.iter_mut().find(|c| c.id == check) {
                c.ignored += c.items.len();
                c.items.clear();
            }
            Counts { decisions: r.needs_decision(), total: r.total() }
        })
    };
    if let Some(c) = counts {
        let _ = app.emit("health-changed", c);
    }
    Ok(items.len())
}

/// The checks with Ignore all: advisory, with no fix of their own.
pub const IGNORE_ALL: [&str; 2] = ["stale-pages", "uncited-claims"];

/// Shows one check's ignored issues again: how many there were. Without a check nothing is
/// shown again (a slip would bring back every issue ever ignored, over a thousand in a big
/// vault); the refusal says which checks have ignored issues, and how many each.
fn unignore(ignored: &mut BTreeMap<String, String>, check: Option<&str>) -> Result<usize, String> {
    let Some(c) = check.map(str::trim).filter(|c| !c.is_empty()) else {
        let mut by: BTreeMap<&str, usize> = BTreeMap::new();
        for key in ignored.keys() {
            *by.entry(key.split('|').next().unwrap_or_default()).or_default() += 1;
        }
        return Err(if by.is_empty() {
            "Nothing is ignored.".into()
        } else {
            let list: Vec<String> = by.iter().map(|(c, n)| format!("{c} {n}")).collect();
            format!("Show again is for one check at a time: give its id. Ignored now: {}.", list.join(", "))
        });
    };
    let before = ignored.len();
    let prefix = format!("{c}|");
    ignored.retain(|key, _| !key.starts_with(&prefix));
    Ok(before - ignored.len())
}

/// Shows a check's ignored issues again, as its Show again button does.
fn health_unignore_now(app: AppHandle, check: Option<String>) -> Res<usize> {
    let n = with_kept(|k| unignore(&mut k.ignored, check.as_deref())).map_err(invalid)?;
    relint(&app);
    Ok(n)
}

/// Marks two pages as not duplicates.
fn health_dismiss_now(app: AppHandle, a: String, b: String) -> Res<()> {
    let key = lint::pair_key(&a, &b);
    with_kept(|k| {
        if !k.dismissed.contains(&key) {
            k.dismissed.push(key.clone());
        }
    });
    settled(&app, |check, i| check == "duplicates" && pair_of(i).as_ref() == Some(&key));
    Ok(())
}

/// Moves an image nothing uses to the Trash (asked first in the window). `origin`: the assistant's
/// (health_issue move_to_trash), so Changes records the move as theirs.
fn health_trash_image_now(app: AppHandle, path: String, origin: Option<brainstead_core::proposals::Origin>) -> Res<String> {
    writable(&app.state::<AppState>())?;
    if !path.starts_with("images/") {
        return Err(invalid("Only images go to the Trash from here."));
    }
    let root = root(&app)?;
    let e = brainstead_core::trash::move_to_trash(&root, &path, "image")?;
    crate::changes::record_trash(&app, &path, &e.id, "Wiki health", origin);
    written(&app, &[root.join(&path)]);
    settled(&app, |check, i| check == "unreferenced-images" && i.page.as_deref() == Some(path.as_str()));
    Ok(e.id)
}

/// A missing page, made: `wiki/<folder>/<Name>.md` from `Templates/Wiki page.md` when there is
/// one, else the ingest skill's starting page. Returns its path.
fn health_create_page_now(app: AppHandle, name: String, folder: String) -> Res<String> {
    writable(&app.state::<AppState>())?;
    let name = name.trim().to_string();
    if !["entities", "concepts"].contains(&folder.as_str()) {
        return Err(invalid("A new page goes in entities or concepts."));
    }
    let rel = format!("wiki/{folder}/{name}.md");
    proposals::valid_new_page(&rel).map_err(invalid)?;
    let root = root(&app)?;
    let kind = if folder == "entities" { "entity" } else { "concept" };
    let text = match read_opt(&root.join("Templates/Wiki page.md")) {
        Some(t) => t.replace("{{title}}", &name),
        None => format!("---\ntype: {kind}\nname: {name}\ndescription: \nsources: []\n---\n\n## Current state\n\n"),
    };
    let abs = root.join(&rel);
    let v = write::create_file(&abs, &text)?;
    push_undo(&app, &root, format!("Created {name}"), &[FileChange { path: abs.clone(), before: None, version: v }]);
    written(&app, &[abs]);
    settled(&app, |check, i| check == "missing-pages" && i.name.as_deref() == Some(name.as_str()));
    Ok(rel)
}

fn push_undo(app: &AppHandle, root: &Path, label: String, changes: &[FileChange]) {
    let files = changes
        .iter()
        .map(|c| FileUndo {
            path: brainstead_core::vault::rel_of(root, &c.path).unwrap_or_default(),
            before: c.before.clone(),
            version: c.version.clone(),
        })
        .collect();
    app.state::<UndoStack>().push(UndoEntry::files(label, files));
}

/// Points a missing page's links at a page that exists: one change per page linking it,
/// `[[Ghost]]` becoming `[[Page|Ghost]]`, applied at once. `to` is the page's path or a name
/// that resolves to it.
fn health_link_ghost_now(app: AppHandle, target: String, to: String, pages: Vec<String>, unattended: bool) -> Res<usize> {
    let root = root(&app)?;
    let to = real_path(&app, &root, to.trim())?;
    let to_name = brainstead_core::filename::stem(&to).to_string();
    let from = format!("{target}.md");
    let mut n = 0;
    for page in pages {
        brainstead_core::trash::safe_rel(&page).map_err(EditError::from)?;
        let Some(before) = read_opt(&root.join(&page)) else { continue };
        let after = relink(&before, &target, &to_name);
        if after == before {
            continue;
        }
        let origin = Origin {
            kind: "lint".into(),
            label: Some("Missing page".into()),
            trigger: unattended.then(|| "scheduled".into()),
            ..Default::default()
        };
        let title = format!("Link [[{target}]] to {to_name}");
        let mut s = crate::changes::Submit::new(
            &page,
            Kind::Edit,
            &title,
            "A missing page from Wiki health.",
            origin,
            brainstead_core::changes::from_texts(Some(&before), &after),
        );
        // Claims on the page made from a file of the missing name (renamed since, their source left
        // behind) name the page it's pointed at now, so a later ingest doesn't link the old name
        // again: written with the change, and put back by its Revert.
        let claims = brainstead_core::claims::path(&page).and_then(|c| read_opt(&root.join(c)));
        if claims.is_some_and(|t| brainstead_core::claims::renamed(&t, &from, &to).is_some()) {
            s.claims = Some(brainstead_core::claims::Update { source: to.clone(), from: Some(from.clone()), ..Default::default() });
        }
        crate::changes::submit(&app, s)?;
        n += 1;
    }
    // As every fix does, so the missing page leaves the list once the links point elsewhere.
    if n > 0 {
        settled(&app, |check, i| check == "missing-pages" && i.name.as_deref() == Some(target.as_str()));
    }
    Ok(n)
}

/// A page to link to, as its vault path: `to` when it's a file in the vault, else what a link to
/// `to` resolves to.
fn real_path(app: &AppHandle, root: &Path, to: &str) -> Res<String> {
    if brainstead_core::trash::safe_rel(to).is_ok() && root.join(to).is_file() {
        return Ok(to.to_string());
    }
    let found = app
        .state::<VaultService>()
        .with_index(|ix, _| Ok(ix.resolve(&[to.to_string()]).ok().and_then(|v| v.into_iter().next().flatten())))?;
    found.ok_or_else(|| invalid(format!("There's no page called {to} to link to.")))
}

/// `[[target]]`, `[[target|x]]` and `[[target#h]]` pointed at `to`, keeping what they show.
fn relink(text: &str, target: &str, to: &str) -> String {
    let re = regex::Regex::new(r"(!?)\[\[([^\]|#\n]+?)((?:#[^\]|\n]*)?)((?:\|[^\]\n]*)?)\]\]").unwrap();
    re.replace_all(text, |c: &regex::Captures| {
        if c[2].trim() != target {
            return c[0].to_string();
        }
        let shown = if c[4].is_empty() { format!("|{}", c[2].trim()) } else { c[4].to_string() };
        format!("{}[[{to}{}{shown}]]", &c[1], &c[3])
    })
    .into_owned()
}

/// Runs a command's work off the main thread, so the window never stalls on the vault.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| EditError::from(e.to_string()))?
}

/// Reruns the checks in the background after a fix; the window hears `health-changed`.
fn relint(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        run_lint(&app);
    });
}

/// After an action: what it settled (`gone`, by check and item) taken out of the last report at
/// once and the window told, as Ignore does, since running every check again takes a second or
/// so; then the checks rerun to be sure.
fn settled(app: &AppHandle, gone: impl Fn(&str, &lint::Item) -> bool) {
    let h = app.state::<Health>();
    let counts = {
        let mut report = h.report.lock().unwrap();
        report.as_mut().map(|r| {
            for c in &mut r.checks {
                let id = c.id;
                c.items.retain(|i| !gone(id, i));
            }
            Counts { decisions: r.needs_decision(), total: r.total() }
        })
    };
    if let Some(c) = counts {
        let _ = app.emit("health-changed", c);
    }
    relint(app);
}

// The window's commands, each running its `_now` on a blocking thread.
#[tauri::command]
pub async fn health_fix(app: AppHandle, fixes: Vec<Fix>) -> Res<String> {
    blocking(move || health_fix_now(app, fixes)).await
}

#[tauri::command]
pub async fn health_fix_changes(app: AppHandle, fixes: Vec<Fix>) -> Res<Vec<FixChange>> {
    blocking(move || fix_changes(&root(&app)?, &fixes, &kept().callouts, chrono::Local::now().naive_local())).await
}

#[tauri::command]
pub async fn health_reshape(app: AppHandle, pages: Option<Vec<String>>, unattended: Option<bool>) -> Res<Reshaped> {
    blocking(move || health_reshape_now(app, pages, unattended.unwrap_or(false))).await
}

#[tauri::command]
pub async fn health_dismiss(app: AppHandle, a: String, b: String) -> Res<()> {
    blocking(move || health_dismiss_now(app, a, b)).await
}

#[tauri::command]
pub async fn health_ignore(app: AppHandle, check: String, text: String) -> Res<()> {
    blocking(move || health_ignore_now(app, check, text)).await
}

#[tauri::command]
pub async fn health_ignore_all(app: AppHandle, check: String) -> Res<usize> {
    blocking(move || health_ignore_all_now(app, check)).await
}

#[tauri::command]
pub async fn health_unignore(app: AppHandle, check: Option<String>) -> Res<usize> {
    blocking(move || health_unignore_now(app, check)).await
}

#[tauri::command]
pub async fn health_trash_image(app: AppHandle, path: String, origin: Option<brainstead_core::proposals::Origin>) -> Res<String> {
    blocking(move || health_trash_image_now(app, path, origin)).await
}

#[tauri::command]
pub async fn health_create_page(app: AppHandle, name: String, folder: String) -> Res<String> {
    blocking(move || health_create_page_now(app, name, folder)).await
}

#[tauri::command]
pub async fn health_link_ghost(app: AppHandle, target: String, to: String, pages: Vec<String>, unattended: Option<bool>) -> Res<usize> {
    blocking(move || health_link_ghost_now(app, target, to, pages, unattended.unwrap_or(false))).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_again_needs_a_check_and_says_which_have_ignored_issues() {
        let mut ignored: BTreeMap<String, String> = [
            lint::ignore_key("stale-pages", "[[Orbit App]] — 200 days"),
            lint::ignore_key("stale-pages", "[[Acme]] — 190 days"),
            lint::ignore_key("orphans", "[[Lena]]"),
        ]
        .into_iter()
        .map(|k| (k, String::new()))
        .collect();
        // No check: refused, nothing shown again, and the checks counted.
        for none in [None, Some(""), Some("  ")] {
            let e = unignore(&mut ignored, none).unwrap_err();
            assert!(e.contains("orphans 1, stale-pages 2"), "{e}");
        }
        assert_eq!(ignored.len(), 3);
        // One check: only its issues come back.
        assert_eq!(unignore(&mut ignored, Some("stale-pages")), Ok(2));
        assert_eq!(ignored.keys().collect::<Vec<_>>(), ["orphans|[[Lena]]"]);
        assert_eq!(unignore(&mut ignored, Some("stale-pages")), Ok(0));
        assert_eq!(unignore(&mut ignored, Some("orphans")), Ok(1));
        assert_eq!(unignore(&mut ignored, None).unwrap_err(), "Nothing is ignored.");
    }

    #[test]
    fn an_assistants_safe_fixes_are_changes_and_a_header_put_back_is_held() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        std::fs::create_dir_all(root.join("wiki/entities")).unwrap();
        let page = "wiki/entities/Orbit App.md";
        let before = "---\nupdated: 2026-10-01\n---\n# Orbit App\n\nMaya leads it.\n";
        std::fs::write(root.join(page), before).unwrap();
        std::fs::write(root.join("Me. To Do List.md"), "- [ ] a\n").unwrap();
        std::fs::write(root.join(LOG), "# Log\n").unwrap();
        let callouts = BTreeMap::from([("Me. To Do List.md".to_string(), "> **This is a system note** - Tasks.".to_string())]);
        let fix = |check: &str, page: &str, detail: Option<&str>| Fix {
            check: check.into(),
            page: page.into(),
            name: None,
            detail: detail.map(String::from),
        };
        let now = chrono::NaiveDate::from_ymd_opt(2026, 11, 20).unwrap().and_hms_opt(9, 0, 0).unwrap();
        let fixes = vec![
            fix("stale-dates", page, Some("2026-10-05")),
            fix("system-callouts", "Me. To Do List.md", None),
            fix("unlogged-writes", page, None),
        ];
        let out = fix_changes(root, &fixes, &callouts, now).unwrap();
        // One change a page, nothing written; the log is left to the changes' own lines.
        assert_eq!(out.iter().map(|c| c.page.as_str()).collect::<Vec<_>>(), ["Me. To Do List.md", page]);
        assert_eq!(std::fs::read_to_string(root.join(page)).unwrap(), before);
        // The header put back waits for the user; the date is the day the write is made.
        assert!(out[0].hold.is_some() && out[1].hold.is_none());
        assert!(out[0]
            .instruction
            .text("Me. To Do List.md", Some("- [ ] a\n"))
            .unwrap()
            .starts_with("> **This is a system note** - Tasks."));
        assert_eq!(out[1].instruction.text(page, Some(before)).unwrap(), before.replace("2026-10-01", "2026-11-20"));
        // Unlogged writes alone: a line in the log.
        let out = fix_changes(root, &[fix("unlogged-writes", page, None)], &callouts, now).unwrap();
        assert_eq!((out.len(), out[0].page.as_str()), (1, LOG));
        assert!(out[0].instruction.text(LOG, Some("# Log\n")).unwrap().contains("Wiki health"));
        // Nothing left to fix says so.
        assert!(fix_changes(root, &[], &callouts, now).is_err());
    }

    #[test]
    fn a_system_note_that_lost_its_header() {
        let t = tempfile::tempdir().unwrap();
        let todo = t.path().join("Me. To Do List.md");
        std::fs::write(&todo, "> **This is a system note** - Tasks.\n\n- [ ] a\n").unwrap();
        std::fs::write(t.path().join("Idea. X.md"), "No header\n").unwrap();
        let mut known = BTreeMap::new();
        // Seen intact: remembered, nothing to say.
        assert!(callout_check(t.path(), &mut known).items.is_empty());
        assert_eq!(known["Me. To Do List.md"], "> **This is a system note** - Tasks.");
        // Gone: flagged, with the safe fix.
        std::fs::write(&todo, "- [ ] a\n").unwrap();
        let c = callout_check(t.path(), &mut known);
        assert_eq!((c.items.len(), c.items[0].safe, c.items[0].page.as_deref()), (1, true, Some("Me. To Do List.md")));
    }

    #[test]
    fn a_grown_thread_waits_for_the_daily_check_and_comes_back_if_it_stays_behind() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("sources")).unwrap();
        let (thread, doc) = ("sources/Email. Thread. Launch - 2026-11-19.md", "sources/Orbit App brief.md");
        std::fs::write(t.path().join(thread), "Maya: thanks\n").unwrap();
        std::fs::write(t.path().join(doc), "Brief\n").unwrap();
        let item = |p: &str| lint::Item { text: p.into(), page: Some(p.into()), ..Default::default() };
        let report = || Report {
            checks: vec![lint::Check {
                id: "changed-sources",
                title: "Changed",
                classic: false,
                ignored: 0,
                items: vec![item(thread), item(doc)],
            }],
            wiki_pages: 0,
            sources: 2,
            ms: 0,
            waiting: Vec::new(),
        };
        let listed = |r: &Report| r.checks[0].items.iter().filter_map(|i| i.page.clone()).collect::<Vec<_>>();
        // Not tried yet: the thread waits, the document is listed.
        let mut r = report();
        hold_waiting(&mut r, t.path(), &BTreeMap::new());
        assert_eq!((listed(&r), r.waiting.clone()), (vec![doc.to_string()], vec![thread.to_string()]));
        // Tried at this version and still behind: listed again.
        let v = write::version(&std::fs::read(t.path().join(thread)).unwrap());
        let mut r = report();
        hold_waiting(&mut r, t.path(), &BTreeMap::from([(thread.to_string(), v)]));
        assert_eq!((listed(&r).len(), r.waiting.len()), (2, 0));
    }

    #[test]
    fn an_ignore_made_while_the_checks_run_is_kept() {
        let t = tempfile::tempdir().unwrap();
        let (root, path) = (t.path(), t.path().join("health.json"));
        let items = (0..20).map(|n| lint::Item { text: format!("Page {n}"), ..Default::default() }).collect();
        let check = lint::Check { id: "orphans", title: "Orphans", classic: false, ignored: 0, items };
        let report = Report { checks: vec![check], wiki_pages: 0, sources: 0, ms: 0, waiting: Vec::new() };
        // A run has its report when an Ignore is saved: finishing it keeps the ignore and leaves the
        // issue out.
        let mut r = report.clone();
        with_kept_at(&path, |k| k.ignored.insert(lint::ignore_key("orphans", "Page 0"), String::new()));
        with_kept_at(&path, |k| finish(root, k, &mut r));
        assert!(kept_at(&path).ignored.contains_key(&lint::ignore_key("orphans", "Page 0")));
        assert_eq!((r.checks[0].items.len(), r.checks[0].ignored), (19, 1));
        // Ignores and runs at the same time: none lost.
        std::thread::scope(|s| {
            for n in 1..20 {
                let path = &path;
                s.spawn(move || with_kept_at(path, |k| k.ignored.insert(lint::ignore_key("orphans", &format!("Page {n}")), String::new())));
            }
            for _ in 0..10 {
                let (path, report) = (&path, &report);
                s.spawn(move || with_kept_at(path, |k| finish(root, k, &mut report.clone())));
            }
        });
        assert_eq!(kept_at(&path).ignored.len(), 20);
    }

    #[test]
    fn relinking_a_ghost() {
        let t = "See [[Steerco Charter]], [[Steerco Charter|the charter]], [[Steerco Charter#Scope]] and [[Other]].";
        assert_eq!(
            relink(t, "Steerco Charter", "Orbit App"),
            "See [[Orbit App|Steerco Charter]], [[Orbit App|the charter]], [[Orbit App#Scope|Steerco Charter]] and [[Other]]."
        );
    }
}
