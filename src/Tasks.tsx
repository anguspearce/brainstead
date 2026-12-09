// Copyright © 2026 Wayne Davies. Free software under the GNU General Public License, version 3 or later.
// See LICENSE for the full text.
// SPDX-License-Identifier: GPL-3.0-or-later

// Tasks: the previous app's To Do lists as views, each task live from the notes it's written in.

import { FoundBar, FoundList } from "./Found";
import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { CaptureBox } from "./Capture";
import { EFFORT_LIMITS, GroupBy, groupTasks, matchesSearch, SortBy, sortTasks, withinEffort } from "./taskGroups";
import { fieldIcon, fieldValue, taskFieldsOf } from "./taskFields";
import type { TaskRow } from "./api";
import { contextsInUse, useInbox } from "./gtd";
import { Icon } from "./icons";
import { fmtShortDate } from "./md/dates";
import { taskLabel } from "./md/TaskBlock";
import { localToday } from "./md/taskQuery";
import { useHourly } from "./state";
import { nav, openDoc, useViewState } from "./nav";
import { askWith } from "./askState";
import { InfoTip, TaskEditor, taskKey, TaskList, TasksFailed, useTaskListKeys } from "./TaskList";
import { taskDate } from "./taskDates";
import { tasksFailed, useAllTasks, viewRows, VIEWS, ViewId } from "./taskModel";
import { askLink, askQuote, TopBar } from "./TopBar";
import { BandFold, fmtCount, Popover, SearchBox, Seg, Squeeze, TableBand, useDebounced, usePinnedBar } from "./ui";
import { settings, useStore } from "./store";
import type { SavedTaskList } from "./api";
import { keyLabel } from "./platform";
import { usePanes } from "./PaneResizer";
import { PANES } from "./panes";

/** Each grouping's band icon, and what its count's tooltip says. */
const GROUP_ICON: Record<GroupBy, string> = {
  none: "",
  project: "project",
  context: "tag",
  due: taskDate("due").icon,
  priority: "priority",
};
const groupTip = (by: GroupBy, label: string) =>
  by === "project"
    ? label === "No project"
      ? "with no project"
      : "in this project"
    : by === "context"
      ? label === "No context"
        ? "with no context"
        : "in this context"
      : by === "priority"
        ? label === "No priority"
          ? "with no priority"
          : `with ${label.toLowerCase()} priority`
        : label === "No due date"
          ? "with no due date"
          : label === "Overdue"
            ? "overdue"
            : `due ${label.toLowerCase()}`;

export function TasksScreen() {
  const panes = usePanes({ "tasks.left": PANES["tasks.left"], "tasks.side": PANES["tasks.side"] }, { minFlex: 320 });
  const all = useAllTasks();
  const inbox = useInbox();
  const [viewId, setViewId] = useViewState("tasks:view", "next");
  const [sel, setSel] = useViewState<string | null>("tasks:sel", null);
  // Redrawn on the hour and on coming back from sleep, so a list left open overnight moves on a day.
  const today = localToday(useHourly());
  const view = VIEWS.find((v) => v.id === viewId) ?? VIEWS[0];
  // The search narrows every list, so the counts on the left say where the matches are.
  const [q, setQ] = useViewState("tasks:q", "");
  const dq = useDebounced(q).trim();
  const counts = useMemo(
    () => new Map(VIEWS.map((v) => [v.id, all ? viewRows(all, v, today, inbox).filter((t) => matchesSearch(t, dq)).length : 0])),
    [all, inbox, today, dq],
  );
  const [ctx, setCtx] = useViewState("tasks:context", "");
  const [effort, setEffort] = useViewState("tasks:effort", "");
  const [groupBy, setGroupBy] = useViewState<GroupBy>("tasks:group", "none");
  const [sortBy, setSortBy] = useViewState<SortBy>("tasks:sort", "manual");
  const [adding, setAdding] = useState<DOMRect | null>(null);
  const contexts = useMemo(() => (all ? contextsInUse(all) : []), [all]);
  const filtered = useCallback(
    (t: TaskRow) => (!ctx || (t.contexts ?? []).includes(ctx)) && withinEffort(t, effort) && matchesSearch(t, dq),
    [ctx, effort, dq],
  );
  const rows = useMemo(
    () => sortTasks((all ? viewRows(all, view, today, inbox) : []).filter(filtered), sortBy),
    [all, inbox, view, today, filtered, sortBy],
  );
  // The whole manual list, with what the search and filters hide, for a drag's renumber.
  const every = useMemo(() => (all && view.manual ? viewRows(all, view, today, inbox) : undefined), [all, inbox, view, today]);
  const groups = useMemo(() => groupTasks(rows, groupBy, today), [rows, groupBy, today]);
  // The groups folded shut, by key ("" is the one with no project or context), for each grouping;
  // kept across visits and restarts.
  const [folded, setFolded] = useViewState<string[]>(`tasks:folded:${groupBy}`, []);
  const fold = (key: string) => setFolded((f) => (f.includes(key) ? f.filter((k) => k !== key) : [...f, key]));
  const allFolded = groups.every((g) => folded.includes(g.key));
  // Collapse all folds the groups showing and leaves folded the ones a search or filter hides.
  const foldAll = () => setFolded((f) => (allFolded ? [] : [...new Set([...f, ...groups.map((g) => g.key)])]));
  // Saved lists: a view with its context, effort and grouping, by name (settings `taskLists`).
  const saved = useStore(settings).taskLists ?? [];
  const savedOn = saved.find((l) => l.view === view.id && l.context === ctx && l.effort === effort && l.group === groupBy)?.name ?? null;
  const applySaved = (l: SavedTaskList) => {
    setViewId(l.view as ViewId);
    setCtx(l.context);
    setEffort(l.effort);
    setGroupBy(l.group as GroupBy);
  };
  const [naming, setNaming] = useState<{ at: DOMRect; name: string } | null>(null);
  const saveList = (name: string) => {
    if (!name.trim()) return;
    const l: SavedTaskList = { name: name.trim(), view: view.id, context: ctx, effort, group: groupBy };
    settings.update({ taskLists: [...saved.filter((x) => x.name !== l.name), l] });
    setNaming(null);
  };
  const selected = rows.find((t) => taskKey(t) === sel) ?? null;
  // The selection is a line in a note. When lines above it come or go (an edit elsewhere), it
  // follows its task: the same text in the same note, nearest to where it was.
  const selText = useRef<{ key: string | null; text: string | null }>({ key: null, text: null });
  useEffect(() => {
    const { key, text: was } = selText.current;
    selText.current = { key: sel, text: selected?.lineText ?? null };
    // Only when the rows changed under the same selection, not when another task was chosen.
    if (!was || !sel || key !== sel || selected?.lineText === was) return;
    const at = Number(sel.slice(sel.lastIndexOf(":") + 1));
    const path = sel.slice(0, sel.lastIndexOf(":"));
    const moved = rows
      .filter((t) => t.path === path && t.lineText === was)
      .sort((a, b) => Math.abs(a.line - at) - Math.abs(b.line - at))[0];
    if (moved) {
      selText.current = { key: taskKey(moved), text: moved.lineText };
      setSel(taskKey(moved));
    }
  }, [rows, selected, sel, setSel]);
  const failed = useStore(tasksFailed);
  // A new task takes the list's tag and context, so it shows where you are; with none it goes to the Inbox.
  const adds = [view.adds, ctx && `#context/${ctx}`].filter(Boolean).join(" ");
  const search = useRef<HTMLInputElement>(null);
  const pinned = usePinnedBar();
  useTaskListKeys(search);
  // On a narrow main area the grid has no column for the task's pane (the stylesheet drops it), so it
  // slides over the list from the right while a task is picked: Esc or its × puts it away and keeps
  // the task picked; picking a task again brings it back.
  const overlay = panes.gone.has("tasks.side");
  const [shut, setShut] = useState(false);
  const pick = (k: string | null) => {
    setShut(false);
    setSel(k);
  };
  const paneOpen = overlay && !!selected && !shut;
  useEffect(() => {
    if (!paneOpen) return;
    const k = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
      if ((e.target as HTMLElement)?.closest?.("input, textarea, select, [contenteditable]")) return;
      if (document.querySelector(".scrim, [role='dialog'], .popover")) return;
      setShut(true);
      e.preventDefault();
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [paneOpen]);
  return (
    <main className="main">
      <TopBar
        title="Tasks"
        sub={[view.label, all && !failed && (rows.length === 1 ? "1 task" : `${fmtCount(rows.length)} tasks`)].filter(Boolean).join(" · ")}
        ask={
          selected
            ? {
                about: `the task ${askQuote(taskLabel(selected.text))}`,
                prompt: `About the task “${taskLabel(selected.text)}” in ${askLink(selected.path)}: `,
              }
            : { about: `your ${view.label.toLowerCase()}`, prompt: `About my ${view.label.toLowerCase()}: ` }
        }
      >
        <span className="seglabel faint">Group by</span>
        <Seg<GroupBy>
          label="Group by"
          value={groupBy}
          onChange={setGroupBy}
          options={[
            ["none", "None", "No groups: one list, in its own order (drag to reorder where the list allows)"],
            ["project", "Project"],
            ["context", "Context"],
            ["due", "Due"],
            ["priority", "Priority"],
          ]}
        />
        {groupBy !== "none" && groups.length > 0 && (
          <button
            type="button"
            className="btn"
            title={allFolded ? "Show the tasks in every group" : "Fold every group away, leaving its band and count"}
            onClick={foldAll}
          >
            <Icon name={allFolded ? "chevdown" : "chevup"} size={14} />
            <Squeeze full={allFolded ? "Expand all" : "Collapse all"} narrow="" />
          </button>
        )}
        <button
          type="button"
          className="btn pri"
          title={
            adds
              ? `A task onto the To Do list, with ${adds}${view.adds || view.id === "next" ? `, so it shows in ${view.label}` : ""}`
              : "A task into the Inbox (the To Do list, under Other), to clarify there"
          }
          onClick={(e) => setAdding(e.currentTarget.getBoundingClientRect())}
        >
          <Icon name="plus" size={14} />
          <Squeeze full="New task" narrow="New" />
        </button>
      </TopBar>
      <div className="body tasks3" {...panes.root}>
        {panes.resizers}
        <nav className="tagtree" aria-label="Task lists">
          {VIEWS.map((v) => (
            <button
              key={v.id}
              type="button"
              className={`tnode ${v.id === view.id && !savedOn ? "on" : ""}`}
              title={`Show ${v.label.toLowerCase()}`}
              onClick={() => setViewId(v.id as ViewId)}
            >
              <Icon name={v.icon} size={13} />
              <span className="ell">{v.label}</span>
              <span className="n">{fmtCount(counts.get(v.id) ?? 0)}</span>
            </button>
          ))}
          {saved.length > 0 && <div className="sect static">Saved</div>}
          {saved.map((l) => (
            <div key={l.name} className={`tnode saved ${savedOn === l.name ? "on" : ""}`}>
              <button type="button" className="grow ell" title={`Show the saved list “${l.name}”`} onClick={() => applySaved(l)}>
                <Icon name="tag" size={13} />
                {l.name}
              </button>
              <button
                type="button"
                className="ibtn xs"
                aria-label={`Forget “${l.name}”`}
                title={`Forget the saved list “${l.name}”; its tasks stay as they are`}
                onClick={() => settings.update({ taskLists: saved.filter((x) => x.name !== l.name) })}
              >
                <Icon name="x" size={11} />
              </button>
            </div>
          ))}
          {(ctx || effort || groupBy !== "none") && !savedOn && (
            <button
              type="button"
              className="tnode faint"
              title="Save this view, with its context, effort and grouping, as a named list"
              onClick={(e) =>
                setNaming({ at: e.currentTarget.getBoundingClientRect(), name: [ctx && `@${ctx}`, view.label].filter(Boolean).join(" · ") })
              }
            >
              <Icon name="plus" size={13} />
              <span className="ell">Save this list…</span>
            </button>
          )}
        </nav>
        <div className="tpage">
          {failed ? (
            <TasksFailed />
          ) : all === null ? (
            <div className="tempty faint">Loading…</div>
          ) : (
            <>
              <div className="tfilters" role="group" aria-label="Filter" ref={pinned}>
                <SearchBox
                  value={q}
                  onChange={setQ}
                  onKeyDown={(e) => e.key === "Escape" && setQ("")}
                  placeholder="Search tasks"
                  className="tasksq"
                  inputRef={search}
                />
                {contexts.length > 0 && (
                  <button
                    type="button"
                    className={`chip f ${ctx ? "" : "on"}`}
                    aria-pressed={!ctx}
                    title="Show tasks from every context"
                    onClick={() => setCtx("")}
                  >
                    All
                  </button>
                )}
                {contexts.map((c) => (
                  <button
                    key={c}
                    type="button"
                    className={`chip f ${ctx === c ? "on" : ""}`}
                    aria-pressed={ctx === c}
                    title={ctx === c ? "Show tasks in every context" : `Show only tasks in @${c}`}
                    onClick={() => setCtx(ctx === c ? "" : c)}
                  >
                    @{c}
                  </button>
                ))}
                <select
                  title="Show only tasks that take this long or less"
                  className="sel sm"
                  aria-label="Effort"
                  value={effort}
                  onChange={(e) => setEffort(e.target.value)}
                >
                  {EFFORT_LIMITS.map(([v, l]) => (
                    <option key={v} value={v}>
                      {l}
                    </option>
                  ))}
                </select>
                <select
                  title="Order the list: its own order (yours, dragged, or by date in Deferred and the Done lists), or by priority, highest first and tasks with none last"
                  className="sel sm"
                  aria-label="Sort"
                  value={sortBy}
                  onChange={(e) => setSortBy(e.target.value as SortBy)}
                >
                  <option value="manual">Manual order</option>
                  <option value="priority">By priority</option>
                </select>
                {view.id === "next" && <FoundBar kind="task" />}
              </div>
              {view.id === "next" && <FoundList kind="task" />}
              <div className="ttable" role="table" aria-label={view.label}>
                {groups.map((g) => (
                  <div key={g.key} className="tb-group" role="rowgroup">
                    {groupBy !== "none" && (
                      <TableBand
                        label={
                          <BandFold
                            icon={GROUP_ICON[groupBy]}
                            label={g.label}
                            folded={folded.includes(g.key)}
                            onFold={() => fold(g.key)}
                            title={folded.includes(g.key) ? `Show the tasks in ${g.label}` : `Fold ${g.label} away`}
                          />
                        }
                        none={g.key === "" || g.key === "none"}
                        n={g.rows.length}
                        tip={`${fmtCount(g.rows.length)} ${g.rows.length === 1 ? "task" : "tasks"} ${groupTip(groupBy, g.label)}`}
                      />
                    )}
                    {(groupBy === "none" || !folded.includes(g.key)) && (
                      <TaskList
                        table
                        rows={g.rows}
                        manual={view.manual && groupBy === "none" && sortBy === "manual"}
                        every={every}
                        selected={sel}
                        onSelect={(t) => pick(taskKey(t))}
                        onDeselect={() => pick(null)}
                        onOpen={() => document.querySelector<HTMLElement>(".trow.sel .trename")?.click()}
                        keys
                        empty={
                          dq
                            ? `No tasks in this list match “${dq}”.`
                            : ctx || effort
                              ? "No tasks here match the filter."
                              : "No tasks in this list."
                        }
                      />
                    )}
                  </div>
                ))}
              </div>
            </>
          )}
        </div>
        {naming && (
          <Popover anchor={naming.at} onClose={() => setNaming(null)} width={260} place="right">
            <div className="newtask row">
              <label className="inp grow">
                <input
                  autoFocus
                  aria-label="The list's name"
                  value={naming.name}
                  onChange={(e) => setNaming({ ...naming, name: e.target.value })}
                  onKeyDown={(e) => e.key === "Enter" && saveList(naming.name)}
                />
              </label>
              <button
                type="button"
                className="btn sm pri"
                title={keyLabel("Save the list under this name (↩)")}
                onClick={() => saveList(naming.name)}
              >
                Save
              </button>
            </div>
          </Popover>
        )}
        {adding && (
          <Popover anchor={adding} onClose={() => setAdding(null)} width={460}>
            <div className="newtask">
              <CaptureBox autoFocus adds={adds} onDone={(saved) => saved && setAdding(null)} />
            </div>
          </Popover>
        )}
        {(!overlay || paneOpen) && (
          <aside className={`tpane${overlay ? " overlay" : ""}`} aria-label={overlay ? "The task" : undefined}>
            {overlay && (
              <button
                type="button"
                className="ibtn tpaneclose"
                aria-label="Close"
                title="Close the task's pane (Esc); the task stays picked"
                onClick={() => setShut(true)}
              >
                <Icon name="x" />
              </button>
            )}
            {selected ? <TaskDetail t={selected} /> : <p className="faint">Select a task to see where it lives.</p>}
          </aside>
        )}
      </div>
    </main>
  );
}

/** A task's fields the editor doesn't set (a recurrence, an id, what it depends on…), shown as written. */
const otherFields = (t: TaskRow) =>
  taskFieldsOf(t.text).filter((p) => !["due", "scheduled", "start", "created", "done", "priority"].includes(p.field.id));

function TaskDetail({ t }: { t: TaskRow }) {
  return (
    <div className="tdetail">
      {/* The same sections and verbs as the row's chips and its ⋯ menu, so the pane offers everything they do. */}
      <TaskEditor t={t} />
      {(otherFields(t).length > 0 || t.tags.some((g) => !g.startsWith("context/"))) && (
        <dl className="kv">
          {otherFields(t).map((p, i) => (
            <Fragment key={i}>
              <dt className="datelabel">
                <Icon name={fieldIcon(p)} size={13} />
                {p.field.label}
                <InfoTip name={p.field.label.toLowerCase()} text={p.field.explain} />
              </dt>
              <dd>{fieldValue(p, fmtShortDate)}</dd>
            </Fragment>
          ))}
          {t.tags.some((g) => !g.startsWith("context/")) && (
            <>
              <dt className="datelabel">
                Tags
                <InfoTip name="tags" text="The task's other #tags, as written on its line" />
              </dt>
              <dd className="chips">
                {t.tags
                  .filter((g) => !g.startsWith("context/"))
                  .map((g) => (
                    <span key={g} className="chip">
                      #{g}
                    </span>
                  ))}
              </dd>
            </>
          )}
        </dl>
      )}
      <div className="eyebrow">Lives in</div>
      <button
        type="button"
        className="card liveslink"
        title="Open the note the task lives in, at its heading"
        onClick={() => openDoc(t.path, t.heading ? { anchor: t.heading } : {})}
      >
        <Icon name="note" style={{ color: "var(--l-note)" }} />
        <span className="t">
          <b className="ell">{t.title}</b>
          <span className="faint">
            line {t.line + 1}
            {t.heading ? ` · under “${t.heading}”` : ""}
          </span>
        </span>
      </button>
      <p className="faint small">Saved in that note as a checklist line.</p>
      <div className="row tdacts">
        <button
          type="button"
          className="btn sm"
          title="Ask the assistant about this task's context and what would help get it done"
          onClick={() => {
            askWith(
              `About this task, from [[${t.title}]]: “${taskLabel(t.text)}”. What's the context, and what would help me get it done?`,
            );
            nav.go("ask");
          }}
        >
          <Icon name="ask" size={12} />
          Ask about this
        </button>
      </div>
    </div>
  );
}
