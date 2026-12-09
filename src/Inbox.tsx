// Copyright © 2026 Wayne Davies. Free software under the GNU General Public License, version 3 or later.
// See LICENSE for the full text.
// SPDX-License-Identifier: GPL-3.0-or-later

// The Inbox (stage 6): GTD's clarify step over what you've captured, the Scratchpad's thoughts and
// the To Do list's `#### Other` tasks. For each, choose what it becomes; Brainstead writes that
// and the item leaves the Inbox (a thought's block is removed; a task leaves once it has a
// project, a context or a waiting-for or someday tag, is done, or is moved). ⌘Z undoes. A
// suggestion from the model is only shown until you accept it.

import { ask as askChats, askedFromInbox } from "./askState";
import { UpdateBox } from "./UpdateBox";
import { nav, openDoc, useViewState } from "./nav";
import { useEffect, useMemo, useRef, useState } from "react";
import { sampleSuggestion, sceneInboxSuggest } from "./scene";
import { api, ClarifySuggestion, InboxItem, ProjectRow } from "./api";
import { prepareCapture } from "./Capture";
import {
  captureDone,
  keepInSources,
  contextName,
  fmtEffort,
  effortMinutes,
  projectLink,
  projectName,
  unclarified,
  useInbox,
  useProjects,
} from "./gtd";
import { Icon } from "./icons";
import { fmtShortDate, resolveDateWord } from "./md/dates";
import { localToday } from "./md/taskQuery";
import { ingest, meetingProgress, runs, startRuns } from "./Ingest";
import { changes, startKnowledge } from "./knowledge";
import { NewProject } from "./Projects";
import { askAboutNote } from "./Ask";
import { meetingTip, SOURCE_ACTION } from "./sourceActions";
import { useSearch } from "./Search";
import { reportEditError, undoLast } from "./taskModel";
import { toast } from "./Toast";
import { askQuote, TopBar } from "./TopBar";
import { reviewWeek } from "./Weekly";
import { Dialog, LayerTag, TableBand } from "./ui";
import { Markdown } from "./md/Markdown";
import { settings, useStore } from "./store";
import { useVaultVersion } from "./state";
import { followThrough, isTranscriptPath, makeMeetingNotes } from "./meetingFlow";
import { TaskText } from "./TaskList";
import {
  actionTaskText,
  appendAsReference,
  doneNow,
  eachItem,
  eachSaid,
  choiceGroups,
  inboxChoices,
  inboxItemKind,
  leadChoice,
  makeTask,
  newReferenceNote,
  settleInboxItem,
  suggestKind,
  trashCapture,
} from "./inboxActions";
import { keyLabel } from "./platform";
import { MoveAction } from "./MoveAction";
import { isStrayKey } from "./strayKeys";
import { usePanes } from "./PaneResizer";
import { SuggestButton, SuggestChip, SuggestionRow } from "./Suggestions";
import { BookmarksBand } from "./skills/Triage";
import { PANES } from "./panes";

export { unclarified } from "./gtd";

export interface Clarified {
  text: string;
  project?: string | null;
  context?: string | null;
  effort?: string | null;
  due?: string | null;
  tag?: "waiting-for" | "someday-maybe" | null;
}

/** The task line an outcome writes: text, then project link, context, effort, tag and due date. */
export function taskLine(c: Clarified): string {
  const bits = [c.text.trim()];
  if (c.project) bits.push(projectLink(projectName(c.project)));
  if (c.context) bits.push(`#context/${contextName(c.context)}`);
  if (c.tag) bits.push(`#${c.tag}`);
  if (c.effort && effortMinutes(c.effort) !== null) bits.push(`[effort:: ${c.effort}]`);
  if (c.due) bits.push(`📅 ${c.due}`);
  return `- [ ] ${prepareCapture("task", bits.join(" "))}`;
}

const TAG = /(^|\s)#([A-Za-z][\w/-]*)/g;

/** An item's first line with its #tags after it, as a task row shows them: contexts as @calls, the
 *  rest as #tag, in grey. `plain` draws its links as text, for a row that is a button. */
function ItemTitle({ text, plain = false }: { text: string; plain?: boolean }) {
  const tags = [...text.matchAll(TAG)].map((m) => m[2]);
  return (
    <>
      <TaskText
        plain={plain}
        text={
          tags.length
            ? text
                .replace(TAG, "$1")
                .replace(/\s{2,}/g, " ")
                .trim()
            : text
        }
      />
      {tags.map((g) => (
        <span key={g} className="itag">
          {g.startsWith("context/") ? `@${g.slice(8)}` : `#${g}`}
        </span>
      ))}
    </>
  );
}

const itemText = (i: InboxItem) => (i.kind === "task" ? i.text : i.text).trim();
/** The list's bands, in the order shown (and J / K follow): where each item came from. */
const SOURCES: { kind: InboxItem["kind"]; label: string; icon: string; tip: string }[] = [
  {
    kind: "action",
    label: "Actions",
    icon: "tasks",
    tip: "your actions on your initiatives, and ones you delegated that are past their due date",
  },
  { kind: "capture", label: "Captures", icon: "source", tip: "captured from Outlook or Teams, or added to Sources and not yet ingested" },
  { kind: "thought", label: "Scratchpad", icon: "note", tip: "on the Scratchpad" },
  { kind: "task", label: "To Do list › Other", icon: "tasks", tip: "under Other on the To Do list" },
];
/** The items to clarify in the order the list shows them, band by band (Actions, Captures, Scratchpad,
 *  To Do list › Other), so the top bar's Suggest asks about the same first 20 (an assistant's list_inbox too). */
export function inboxRows(raw: InboxItem[]): InboxItem[] {
  const open = raw.filter(unclarified);
  return SOURCES.flatMap((g) => open.filter((i) => i.kind === g.kind));
}

/** The band an item is listed under. */
export const bandOf = (i: InboxItem) => SOURCES.find((g) => g.kind === i.kind)!.label;

/** What a row says under its text; its band already says where it came from. */
const actionNote = (i: InboxItem) => {
  const a = i.action;
  if (!a) return "";
  const who = a.owner === "delegated" ? `waiting for ${a.person ?? "someone"}${!a.due && a.since ? ` since ${a.since}` : ""}` : "";
  const due = a.due ? `${a.overdue ? "overdue since" : "due"} ${a.due}` : "";
  return [a.initiative, who, due].filter(Boolean).join(" · ");
};
const rowNote = (i: InboxItem) =>
  i.kind === "capture" ? [i.lineText, i.stamp].filter(Boolean).join(" · ") : i.kind === "action" ? actionNote(i) : (i.stamp ?? "");
const sourceOf = (i: InboxItem) =>
  i.kind === "thought"
    ? `Scratchpad · ${i.stamp ?? ""}`
    : i.kind === "capture"
      ? `${i.lineText} · ${i.stamp ?? ""}`
      : i.kind === "action"
        ? `Initiative · ${actionNote(i)}`
        : "To Do list · Other";
/** A Teams meeting transcript, which becomes a meeting note: Suggest needn't ask about it. */
const isTranscript = (i: InboxItem) => i.kind === "capture" && isTranscriptPath(i.path);
/** Suggest doesn't ask about a transcript (it becomes a meeting note) or an action (already clarified
 *  by its ingest: it's a task, a waiting-for, done or dropped). */
const unsuggested = (i: InboxItem) => isTranscript(i) || i.kind === "action";

/** Each choice's key, label and tip for one item (what `inboxChoices` gives it, in that order). */
/** Each choice's key is its name's first letter where it can be: unique among the choices one item
 *  shows (Done and Draft a reply never meet, nor Move to… and a meeting note). */
const CHOICE: Record<string, { key: string | ((i: InboxItem) => string); label: (i: InboxItem) => string; tip: (i: InboxItem) => string }> =
  {
    // A capture's source actions, named as Sources names them (src/sourceActions.ts).
    meeting: {
      key: SOURCE_ACTION.meeting.key,
      label: () => SOURCE_ACTION.meeting.label(false),
      tip: () => SOURCE_ACTION.meeting.tip(false),
    },
    reply: { key: SOURCE_ACTION.reply.key, label: () => SOURCE_ACTION.reply.label(false), tip: () => SOURCE_ACTION.reply.tip(false) },
    ingest: {
      key: SOURCE_ACTION.ingest.key,
      label: () => SOURCE_ACTION.ingest.label(false),
      tip: () => `${SOURCE_ACTION.ingest.tip(false)}, and take it out of the Inbox`,
    },
    ask: {
      key: SOURCE_ACTION.ask.key,
      label: () => SOURCE_ACTION.ask.label(false),
      tip: () => `${SOURCE_ACTION.ask.tip(false)}; it stays in the Inbox`,
    },
    todo: {
      key: "T",
      label: () => "To Do",
      tip: (i) =>
        i.kind === "action"
          ? "Put it on the To Do list as it is, due date and all, with nothing to fill in (Next action asks for a project or context)"
          : "Put it on the To Do list as it is, with nothing to fill in (Next action asks for a project or context)",
    },
    move: {
      key: "M",
      label: () => "Move to…",
      tip: () => "Move the action to another initiative, with its quotes; it stays in the Inbox",
    },
    next: { key: "N", label: () => "Next action", tip: () => "Make it a next action; you set its project, context and due date first" },
    project: { key: "P", label: () => "New project", tip: () => "Start a new project from it" },
    waiting: { key: "W", label: () => "Waiting for", tip: () => "Make it a task tagged waiting-for, to chase later" },
    done: {
      key: "D",
      label: (i) => (i.kind === "action" ? "Done" : "Done now (under 2 min)"),
      tip: (i) =>
        i.kind === "action"
          ? keyLabel("It's done already, or takes two minutes: mark the action done on its initiative; ⌘Z undoes")
          : "It takes two minutes: do it now, and this marks it done",
    },
    someday: { key: "S", label: () => "Someday / maybe", tip: () => "Park it as a task tagged someday-maybe" },
    reference: {
      key: (i) => (i.kind === "capture" ? "K" : "F"),
      label: (i) => (i.kind === "capture" ? "Keep in Sources" : "File as reference"),
      tip: (i) =>
        i.kind === "capture"
          ? "Keep the capture in Sources and take it out of the Inbox"
          : "Add it as a bullet to the end of a note you pick",
    },
    delete: {
      key: "⌫",
      label: (i) => (i.kind === "capture" ? "Move to the Trash" : i.kind === "action" ? "Drop" : "Delete"),
      tip: (i) =>
        i.kind === "capture"
          ? "Move the captured file to the vault’s Trash"
          : i.kind === "action"
            ? keyLabel("It isn't happening: mark the action dropped on its initiative; ⌘Z undoes")
            : keyLabel("Delete it from the Inbox; ⌘Z undoes"),
    },
  };

/** A choice's key for this item. */
const keyOf = (b: string, i: InboxItem) => {
  const k = CHOICE[b].key;
  return typeof k === "function" ? k(i) : k;
};

/** The choices that can be made for several ticked items at once, in order. */
const BULK = ["meeting", "ingest", "todo", "done", "someday", "reference", "delete"];
const BULK_LABEL: Record<string, (n: number, caps: boolean) => [string, string, string]> = {
  meeting: (n) => ["M", followThrough().ingest ? `Make and ingest ${n} meeting notes` : `Make ${n} meeting notes`, meetingTip(n)],
  ingest: (n) => ["I", `Ingest ${n} into the wiki`, "Have the AI read each into the wiki and take it out of the Inbox"],
  todo: (n) => ["T", `Put ${n} on the To Do list`, "Put each on the To Do list as it is, with nothing to fill in"],
  done: (n) => ["D", `Mark ${n} done`, "Each took two minutes: done, and out of the Inbox"],
  someday: (n) => ["S", `Move ${n} to Someday / maybe`, "Park each as a task tagged someday-maybe"],
  reference: (n) => ["K", `Keep ${n} in Sources`, "Keep the captures in Sources and take them out of the Inbox"],
  delete: (n, caps) => [
    "⌫",
    caps ? `Move ${n} to the Trash` : `Delete ${n}`,
    caps
      ? "Move the captured files to the vault’s Trash"
      : keyLabel("Delete them from the Inbox (captures go to the Trash); ⌘Z undoes one at a time"),
  ],
};
/** Choices for several ticked items at once, as [key, choice, label, tip]: those every one of them
 *  has (inboxChoices) and that need no form each (Next action, Waiting for and New project are one
 *  at a time); Keep in Sources only when all are captures (filing a thought needs a note picked). */
export function bulkChoices(ps: InboxItem[]) {
  const caps = ps.every((i) => i.kind === "capture");
  const common = BULK.filter((b) => ps.every((i) => inboxChoices(i).includes(b)) && (b !== "reference" || caps));
  return common.map((b) => {
    const [k, label, tip] = BULK_LABEL[b](ps.length, caps);
    return [k, b, label, tip] as const;
  });
}
/** What a choice made for several items says, once done. */
const DONE_ALL: Record<string, string> = {
  task: "Made tasks on the To Do list",
  ingest: "Ingesting: their changes are listed in Changes",
  done: "Done, and out of the Inbox",
  someday: "Moved to Someday / maybe",
  reference: "Kept in Sources",
  delete: "Deleted",
};
/** What a capture becomes as a task, by default: a follow-up linking the file. */
const startText = (i: InboxItem) =>
  i.kind === "capture" ? `Follow up on [[${i.text}]]` : i.kind === "action" ? actionTaskText(i) : itemText(i);

export function InboxScreen() {
  const panes = usePanes({ "inbox.left": PANES["inbox.left"] }, { minFlex: 320 });
  // Drawn again when settings change: Make a meeting note's label follows the Meeting notes switches.
  useStore(settings);
  const raw = useInbox();
  const projects = useProjects();
  const items = useMemo(() => inboxRows(raw ?? []), [raw]);
  const [sel, setSel] = useViewState<string | null>("inbox:sel", null);
  const [form, setForm] = useState<{ mode: "next" | "waiting"; c: Clarified } | null>(null);
  // Update…'s box, at its button (src/UpdateBox.tsx).
  const [upd, setUpd] = useState<DOMRect | null>(null);
  const updBtn = useRef<HTMLButtonElement>(null);
  const [filing, setFiling] = useState(false);
  const [making, setMaking] = useState<string | null>(null);
  const [moving, setMoving] = useState(false);
  const [sugg, setSugg] = useState<Record<string, ClarifySuggestion>>({});
  const [thinking, setThinking] = useState(false);
  // Asked this visit (or a suggestion skipped): the button is Suggest again.
  const [asked, setAsked] = useState(false);
  // Every item seen in the Inbox this visit: one that has left it, however (clarified here, ingested
  // by a run, cleared by an assistant), counts as done, so the total holds still while the count climbs.
  const [seen, setSeen] = useState<string[]>([]);
  // A capture by its file: two captures can share a line and the start of their text (two Teams
  // transcripts did), and then both rows were chosen at once.
  const key = (i: InboxItem) =>
    i.kind === "capture"
      ? `capture:${i.path}`
      : i.kind === "action"
        ? `action:${i.path}:${i.action?.id ?? i.line}`
        : `${i.kind}:${i.line}:${i.lineText.slice(0, 40)}`;
  // Ticked to act on together; clicking a row chooses it alone.
  const [checked, setChecked] = useState<string[]>([]);
  const toggle = (k: string) =>
    setChecked((c) => {
      const next = c.includes(k) ? c.filter((x) => x !== k) : [...c, k];
      if (next.length === 1) setSel(next[0]);
      return next;
    });
  // What the weekly review's preparation suggested for these items, until Suggest asks again;
  // read again when a preparation finishes.
  const [prepped, setPrepped] = useState(0);
  useEffect(() => {
    const off = api.onWeekprepChanged(() => setPrepped((n) => n + 1));
    return () => void off.then((f) => f());
  }, []);
  useEffect(() => {
    void api
      .weekprepStatus(reviewWeek(localToday()))
      .then((p) => {
        const ready: Record<string, ClarifySuggestion> = {};
        for (const x of p.prep?.suggestions ?? []) {
          const a = x.action;
          if (a?.do !== "clarify") continue;
          const id = key({ ...a.item, stamp: null });
          ready[id] = {
            id,
            becomes: a.becomes,
            text: a.text ?? "",
            project: a.project,
            context: a.context,
            effort: null,
            due: a.due,
            why: x.text,
          };
        }
        setSugg((m) => ({ ...ready, ...m }));
      })
      .catch(() => {});
  }, [prepped]);
  const idx = Math.max(
    0,
    items.findIndex((i) => key(i) === sel),
  );
  const cur = items[idx] ?? null;
  // Screenshots: the open item shows a sample suggestion, as Suggest would make.
  useEffect(() => {
    if (!sceneInboxSuggest.get() || !cur || unsuggested(cur)) return;
    const id = key(cur);
    setSugg((m) => (m[id] ? m : { ...m, [id]: sampleSuggestion(id) }));
  }, [cur]);
  // A transcript whose meeting note is under way (or failed): its row says so, and while it's
  // under way it can't be ticked or chosen, so it isn't made twice.
  useEffect(startRuns, []);
  useEffect(startKnowledge, []);
  const runList = useStore(runs);
  const changeRows = useStore(changes);
  const progress = (i: InboxItem) => (isTranscript(i) ? meetingProgress(runList ?? [], i.path, changeRows) : null);
  const busy = (i: InboxItem) => !!progress(i)?.busy;
  // What's ticked and still in the Inbox; with more than one, the pane acts on them together.
  const picked = items.filter((i) => checked.includes(key(i)) && !busy(i));
  const many = picked.length > 1;
  const active = (projects ?? []).filter((p) => p.status === "active");

  const after = (msg: string) => {
    setForm(null);
    setFiling(false);
    const next = items[idx + 1] ?? items[idx - 1] ?? null;
    setSel(next ? key(next) : null);
    toast(msg, { label: "Undo", kbd: "⌘Z", run: () => void undoLast() }, "ok");
  };
  const settle = settleInboxItem;
  // One action at a time: a second key while the first is still writing would act on the same item again.
  const inFlight = useRef(false);
  const act = (f: () => Promise<unknown>, msg: string) => {
    if (inFlight.current) return;
    inFlight.current = true;
    return f()
      .then(() => after(msg))
      .catch(reportEditError)
      .finally(() => {
        inFlight.current = false;
      });
  };

  const outcome = (i: InboxItem, s: ClarifySuggestion | { becomes: string; text?: string; project?: string | null }) => {
    const proj = s.project ? (active.find((p) => p.name.toLowerCase() === s.project!.toLowerCase())?.path ?? null) : null;
    // An action's due date comes with it.
    const base: Clarified = { text: s.text || startText(i), project: proj, ...(i.action?.due ? { due: i.action.due } : {}) };
    const full = "context" in s ? { ...base, context: s.context, effort: s.effort, due: s.due } : base;
    switch (s.becomes) {
      case "next":
        return setForm({ mode: "next", c: full });
      case "waiting":
        return setForm({ mode: "waiting", c: { ...full, tag: "waiting-for" } });
      case "project":
        return setMaking(s.text || itemText(i));
      case "meeting":
        // In one step when Brainstead is sure of the note; otherwise the meeting screen asks.
        return void makeMeetingNotes([i.path]);
      case "reply":
        return nav.go({ screen: "reply", path: i.path });
      case "ask":
        // Its strip shows on the chat about it, and goes with a new chat (that clears it).
        askAboutNote(i.path);
        return askedFromInbox.set({ path: i.path, chat: askChats.get().active ?? "" });
      case "ingest":
        if (inFlight.current) return;
        ingest([i.path]);
        return act(() => captureDone(i.path), "Ingesting: its changes are listed in Changes");
      case "done":
        return act(() => doneNow(i), "Done, and out of the Inbox");
      case "someday":
        return act(() => settle(i, taskLine({ ...full, tag: "someday-maybe" }), proj, "Next actions"), "Moved to Someday / maybe");
      case "move":
        return setMoving(true);
      case "todo":
        return act(() => makeTask(i, base.text), "Put on the To Do list");
      case "reference":
        if (i.kind === "capture") return act(() => keepInSources(i.path), "Kept in Sources");
        return setFiling(true);
      case "delete":
        if (i.kind === "capture")
          // Not marked clarified: the file leaving sources/ takes it out, and restored (from the
          // Trash, ⌘Z or Changes) it's back in the Inbox. A transcript's links point at its note first.
          return act(() => trashCapture(i.path), "Moved to the Trash");
        return act(() => settle(i, null), "Deleted");
    }
  };

  // Several ticked: what can be done to all of them at once (bulkChoices).
  const n = picked.length;
  const actAll = (ps: InboxItem[], b: string) => {
    if (inFlight.current || !ps.length) return;
    if (b === "meeting") {
      // Each transcript stays (its row says how its note is getting on) until the note is made and
      // ingested; pressed again meanwhile, nothing more starts (makeMeetingNotes).
      setChecked([]);
      return void makeMeetingNotes(ps.map((i) => i.path));
    }
    if (b === "ingest") ingest(ps.map((i) => i.path));
    const one = (i: InboxItem): Promise<unknown> => {
      if (b === "reference") return keepInSources(i.path);
      if (b === "ingest") return captureDone(i.path);
      if (b === "done") return doneNow(i);
      if (b === "todo") return makeTask(i, startText(i));
      if (b === "someday") return settle(i, taskLine({ text: startText(i), project: null, tag: "someday-maybe" }), null, "Next actions");
      if (i.kind === "capture") return trashCapture(i.path);
      return settle(i, null);
    };
    // Bottom up within a note, so taking a line out doesn't move the lines still to do. One that
    // fails doesn't stop the rest: it stays ticked, and the toast says why.
    const order = [...ps].sort((x, y) => x.path.localeCompare(y.path) || y.line - x.line);
    inFlight.current = true;
    eachItem(order, one)
      .then(({ ok, failed }) => {
        const gone = new Set(ok.map(key));
        setChecked((c) => c.filter((k) => !gone.has(k)));
        toast(
          eachSaid(
            DONE_ALL[b],
            ok.length,
            failed.map(([i, why]) => `${i.kind === "capture" ? captureTitle(i.text) : itemText(i).split("\n")[0]}: ${why}`),
          ),
          undefined,
          failed.length ? "bad" : "ok",
        );
      })
      .finally(() => {
        inFlight.current = false;
      });
  };

  // Keys: the choices, J / K between items, ↩ the suggestion; with several ticked, their choices.
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (!cur || form || filing || making || moving || e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) return;
      // Its meeting note under way: J / K still move, nothing acts on it.
      if (busy(cur) && !many && !["j", "k", "ArrowDown", "ArrowUp"].includes(e.key)) return;
      if ((e.target as HTMLElement)?.closest?.("input, textarea, [contenteditable]")) return;
      if (many) {
        const c = bulkChoices(picked).find(([k]) => (k === "⌫" ? "Backspace" : k.toLowerCase()) === e.key);
        if (!c) return;
        e.preventDefault();
        // Typing meant for somewhere else (a password prompt, the window just back in front) acts on nothing.
        if (!e.repeat && !isStrayKey(e)) actAll(picked, c[1]);
        return;
      }
      const s = unsuggested(cur) ? undefined : sugg[key(cur)];
      const map: Record<string, string> = Object.fromEntries(
        inboxChoices(cur).map((b) => [keyOf(b, cur) === "⌫" ? "Backspace" : keyOf(b, cur).toLowerCase(), b]),
      );
      if (e.key === "u" && !map.u && !busy(cur) && updBtn.current) {
        if (!e.repeat && !isStrayKey(e)) setUpd(updBtn.current.getBoundingClientRect());
      } else if (e.key === "j" || e.key === "ArrowDown") setSel(key(items[Math.min(items.length - 1, idx + 1)]));
      else if (e.key === "k" || e.key === "ArrowUp") setSel(key(items[Math.max(0, idx - 1)]));
      else if ((e.key === "Enter" && s) || map[e.key]) {
        // A held key repeats: it acts once, and not again while that action is still under way.
        if (!e.repeat && !inFlight.current && !isStrayKey(e)) outcome(cur, e.key === "Enter" && s ? s : { becomes: map[e.key] });
      } else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  });

  const suggest = (which: InboxItem[]) => {
    setThinking(true);
    setAsked(true);
    api
      .clarifySuggest(
        which.map((i) => ({ id: key(i), kind: suggestKind(i), text: itemText(i) })),
        active.map((p) => p.name),
      )
      .then((r) => {
        setSugg((m) => ({ ...m, ...Object.fromEntries(r.map((x) => [x.id, x])) }));
        // Said either way, so a Suggest that found nothing isn't silent.
        if (!r.length) toast("The AI gave no suggestions this time; try Suggest again", undefined, "bad");
        else if (which.length > 1)
          toast(
            `${r.length === 1 ? "1 suggestion" : `${r.length} suggestions`}: “suggests …” under each item, and on the item when it's open`,
            undefined,
            "ok",
          );
      })
      .catch((e) => toast(String(e), undefined, "bad"))
      .finally(() => setThinking(false));
  };

  const keys = items.map(key);
  const keyList = keys.join("\n");
  useEffect(() => {
    const now = keyList ? keyList.split("\n") : [];
    setSeen((s) => (now.every((k) => s.includes(k)) ? s : [...new Set([...s, ...now])]));
  }, [keyList]);
  const total = new Set([...seen, ...keys]).size;
  const done = total - items.length;
  // What Suggest asks about: not transcripts, whose choice is the meeting note.
  const askable = items.filter((i) => !unsuggested(i));
  // The items with a suggestion waiting: the chip counts them and goes to the next one.
  const suggested = askable.filter((i) => sugg[key(i)]);
  const nextSuggested = () => {
    const after = suggested.find((i) => items.indexOf(i) > idx) ?? suggested[0];
    if (after) setSel(key(after));
  };
  return (
    <main className="main">
      <TopBar
        title="Inbox"
        sub={raw ? `${items.length} to clarify` : undefined}
        ask={
          cur
            ? { about: `the Inbox item ${askQuote(cur.text)}`, prompt: `About the Inbox item “${cur.text.replace(/\s+/g, " ").trim()}”: ` }
            : { about: "your Inbox", prompt: "About my Inbox: " }
        }
      >
        {total > 0 && (
          <>
            {/* What's been clarified this visit, of all there was: where the open item sits isn't progress
                (items arriving above it moved it, and the bar with it). */}
            <span className="faint small wprog">{items.length ? `${done} of ${total} done` : "All clear"}</span>
            <span className="pbar">
              <i style={{ width: `${(done / total) * 100}%` }} />
            </span>
          </>
        )}
        <SuggestChip n={suggested.length} busy={thinking} onToggle={nextSuggested} />
        <SuggestButton
          big
          again={asked}
          busy={thinking}
          disabled={!askable.length}
          title={
            askable.length
              ? `Ask the AI what ${askable.length > 20 ? "the first 20 items" : "each item"} should become (a transcript is a meeting note, so it isn't asked about); nothing changes until you choose`
              : "Nothing in the Inbox to ask about"
          }
          onClick={() => suggest(askable.slice(0, 20))}
        />
      </TopBar>
      <div className="body inbox" {...panes.root}>
        {panes.resizers}
        <div className="ilist tb" role="table" aria-label="Inbox">
          {raw === null && <p className="faint pad">Loading…</p>}
          {raw && !items.length && (
            <p className="faint pad">
              Nothing to clarify. Notes captured to the Scratchpad, tasks under Other on the To Do list, and emails and Teams chats captured
              from the browser land here.
            </p>
          )}
          {SOURCES.map((g) => {
            const these = items.filter((i) => i.kind === g.kind);
            if (!these.length) return null;
            return (
              <div key={g.kind} className="tb-group" role="rowgroup">
                <TableBand
                  lead={
                    <CheckAll
                      keys={these.filter((i) => !busy(i)).map(key)}
                      checked={checked}
                      label={g.label}
                      onChange={(on) =>
                        setChecked((c) =>
                          on
                            ? [...new Set([...c, ...these.filter((i) => !busy(i)).map(key)])]
                            : c.filter((k) => !these.some((i) => key(i) === k)),
                        )
                      }
                    />
                  }
                  icon={g.icon}
                  label={g.label}
                  n={these.length}
                  tip={`${these.length} to clarify ${g.tip}`}
                />
                {these.map((i) => {
                  const note = [rowNote(i), sugg[key(i)] && `suggests ${LABEL[sugg[key(i)].becomes]}`].filter(Boolean).join(" · ");
                  const p = progress(i);
                  const on = checked.includes(key(i)) && !p?.busy;
                  return (
                    <div
                      key={key(i)}
                      role="row"
                      className={`irowc tb-row ${p?.busy ? "busy" : ""} ${(many ? on : cur && key(cur) === key(i)) ? "sel" : ""}`}
                    >
                      <input
                        type="checkbox"
                        className="icheck"
                        checked={on}
                        disabled={p?.busy}
                        aria-label="Tick to act on it with others"
                        title={p?.busy ? "Its meeting note is under way" : "Tick to act on several items together"}
                        onChange={() => toggle(key(i))}
                      />
                      <button
                        type="button"
                        className="irow"
                        disabled={p?.busy}
                        title={p?.busy ? `${p.label} It leaves the Inbox once that's done.` : "Show this item to clarify it (J / K)"}
                        onClick={() => {
                          setChecked([]);
                          setSel(key(i));
                        }}
                      >
                        <span className="tt">
                          <ItemTitle plain text={i.kind === "capture" ? captureTitle(i.text) : itemText(i).split("\n")[0]} />
                        </span>
                        {p ? (
                          <span className={`faint iprog ${p.busy ? "" : "bad"}`} title={p.why}>
                            {p.busy && <span className="spin" />}
                            {p.label}
                          </span>
                        ) : (
                          note && <span className="faint">{note}</span>
                        )}
                      </button>
                    </div>
                  );
                })}
              </div>
            );
          })}
          <BookmarksBand />
        </div>
        <div className="iopen">
          {many ? (
            <>
              <span className="eyebrow">{n} items ticked</span>
              <ul className="imany">
                {picked.map((i) => (
                  <li key={key(i)}>
                    <span className="ikindsm" title={inboxItemKind(i).label}>
                      <Icon name={inboxItemKind(i).icon} size={13} />
                    </span>
                    <ItemTitle text={i.kind === "capture" ? captureTitle(i.text) : itemText(i).split("\n")[0]} />
                    <span className="faint small"> · {sourceOf(i)}</span>
                  </li>
                ))}
              </ul>
              <div className="ikeys">
                {bulkChoices(picked).map(([k, b, l, tip]) => (
                  <button key={b} type="button" className="key" title={`${tip} (${k})`} onClick={() => actAll(picked, b)}>
                    <span className="kbd">{k}</span>
                    {l}
                  </button>
                ))}
              </div>
              <p className="faint small">
                Next action, Waiting for and New project are one item at a time: click an item to clarify it alone.{" "}
                <button type="button" className="blink" title="Untick every item" onClick={() => setChecked([])}>
                  Untick all
                </button>
              </p>
            </>
          ) : cur ? (
            <>
              <span className="eyebrow ikind" title={inboxItemKind(cur).label}>
                <Icon name={inboxItemKind(cur).icon} size={16} />
                {sourceOf(cur)}
              </span>
              {cur.kind === "capture" ? (
                <CaptureBody item={cur} />
              ) : (
                <ItemBody text={cur.kind === "action" ? actionBody(cur) : itemText(cur)} />
              )}
              {progress(cur) && (
                <div className={`doc-banner ${progress(cur)!.busy ? "" : "warn"}`} role="status">
                  {progress(cur)!.busy ? <span className="spin" /> : <Icon name="info" size={14} />}
                  <span>
                    {progress(cur)!.label}
                    {progress(cur)!.busy
                      ? " It leaves the Inbox once its note is made and ingested."
                      : progress(cur)!.why
                        ? ` ${progress(cur)!.why}`
                        : ""}
                  </span>
                </div>
              )}
              {unsuggested(cur) ? null : sugg[key(cur)] ? (
                <SuggestionCard
                  s={sugg[key(cur)]}
                  onAccept={busy(cur) ? undefined : (text) => outcome(cur, text ? { ...sugg[key(cur)], text } : sugg[key(cur)])}
                  onSkip={() => {
                    const k = key(cur);
                    setSugg((m) => Object.fromEntries(Object.entries(m).filter(([x]) => x !== k)));
                    setAsked(true);
                  }}
                />
              ) : (
                <SuggestButton
                  again={asked}
                  busy={thinking}
                  title="Ask the AI what this item should become; nothing changes until you choose"
                  onClick={() => suggest([cur])}
                />
              )}
              {!busy(cur) && (
                // GTD's question, does it need doing? The choices that make it a task or a reply, and
                // those that file, park or drop it; each with its key.
                <div className="igroups">
                  {(
                    [
                      ["It needs doing", choiceGroups(cur).doing],
                      ["It doesn't need doing", choiceGroups(cur).notDoing],
                    ] as [string, string[]][]
                  )
                    .filter(([, list]) => list.length)
                    .map(([label, list]) => (
                      <section key={label} className="igroup" aria-label={label}>
                        <h3 className="eyebrow">{label}</h3>
                        <div className="ilist-keys">
                          {list.map((b) => {
                            const c = CHOICE[b];
                            return (
                              <button
                                key={b}
                                type="button"
                                className={`key ${b === leadChoice(cur) && !sugg[key(cur)] ? "rec" : ""}`}
                                title={`${c.tip(cur)} (${keyOf(b, cur)})`}
                                onClick={() => outcome(cur, { becomes: b })}
                              >
                                <span className="grow">{c.label(cur)}</span>
                                <span className="kbd">{keyOf(b, cur)}</span>
                              </button>
                            );
                          })}
                        </div>
                      </section>
                    ))}
                </div>
              )}
              {!busy(cur) && (
                <div className="iasks">
                  {choiceGroups(cur).ask && (
                    <button
                      type="button"
                      className="btn sm ghost iask"
                      title={`${CHOICE.ask.tip(cur)} (${keyOf("ask", cur)})`}
                      onClick={() => outcome(cur, { becomes: "ask" })}
                    >
                      <Icon name="ask" size={13} />
                      {CHOICE.ask.label(cur)}
                      <span className="kbd">{keyOf("ask", cur)}</span>
                    </button>
                  )}
                  <button
                    ref={updBtn}
                    type="button"
                    className="btn sm ghost iask"
                    title="Say what's happened (“Lena has already replied to Maya”) and an assistant applies it in the background (U)"
                    onClick={(e) => setUpd(e.currentTarget.getBoundingClientRect())}
                  >
                    <Icon name="pencil" size={13} />
                    Update…
                    <span className="kbd">U</span>
                  </button>
                </div>
              )}
            </>
          ) : (
            raw && (
              <div className="soon">
                <Icon name="inbox" size={28} />
                <h1 className="h2">Inbox zero</h1>
                <p className="muted">{done ? `${done} clarified this time.` : "Nothing waiting to be clarified."}</p>
              </div>
            )
          )}
        </div>
      </div>
      {upd && cur && <UpdateBox target={{ kind: "inbox", item: cur }} at={upd} onClose={() => setUpd(null)} />}
      {form && cur && (
        <ClarifyForm
          mode={form.mode}
          start={form.c}
          projects={active}
          onClose={() => setForm(null)}
          onSave={(c) =>
            act(
              () => settle(cur, taskLine(c), c.project ?? null, form.mode === "waiting" ? "Waiting for" : "Next actions"),
              form.mode === "waiting"
                ? "Added to Waiting for"
                : c.project
                  ? `Next action on ${projectName(c.project)}`
                  : "Next action added",
            )
          }
        />
      )}
      {moving && cur?.kind === "action" && (
        <MoveAction path={cur.path} line={cur.line} lineText={cur.lineText} onClose={() => setMoving(false)} />
      )}
      {filing && cur && (
        <FileAsReference item={cur} onClose={() => setFiling(false)} onDone={(to) => act(() => settle(cur, null), `Filed in ${to}`)} />
      )}
      {making !== null && cur && (
        <NewProject
          name={making}
          onClose={() => setMaking(null)}
          onMade={(path) => {
            setMaking(null);
            void act(
              () => settle(cur, cur.kind === "task" ? taskLine({ text: itemText(cur) }) : null, path),
              `Project ${projectName(path)} made`,
            );
          }}
        />
      )}
    </main>
  );
}

/** A band's tick-all box: ticked when all its items are, part-ticked when some are. */
function CheckAll({
  keys,
  checked,
  label,
  onChange,
}: {
  keys: string[];
  checked: string[];
  label: string;
  onChange: (on: boolean) => void;
}) {
  const ref = useRef<HTMLInputElement>(null);
  const some = keys.filter((k) => checked.includes(k)).length;
  const all = some === keys.length && some > 0;
  useEffect(() => {
    if (ref.current) ref.current.indeterminate = some > 0 && !all;
  }, [some, all]);
  return (
    <input
      ref={ref}
      type="checkbox"
      className="icheck"
      checked={all}
      aria-label={`Tick every item in ${label}`}
      title={all ? `Untick every item in ${label}` : `Tick every item in ${label}`}
      onChange={() => onChange(!all)}
    />
  );
}

/** "Email. Thread. Re Launch - 2026-10-02" → "Re Launch". */
const captureTitle = (stem: string) => stem.replace(/^(Email|Teams)\.( [A-Z][a-z]+\.)? /, "").replace(/ - \d{4}-\d{2}-\d{2}(-\d+)?$/, "");

/** A capture: its title, a link to the file, and the start of its text. */
function CaptureBody({ item }: { item: InboxItem }) {
  const [doc, setDoc] = useState<{ content: string; root: string } | null>(null);
  const v = useVaultVersion();
  useEffect(() => {
    let live = true;
    api
      .docRead(item.path)
      .then((d) => live && setDoc({ content: d.content, root: d.root }))
      .catch(() => live && setDoc(null));
    return () => {
      live = false;
    };
  }, [item.path, v]);
  // The heading, link and time above the first `---` are shown above it already.
  const text = doc?.content ?? "";
  const cut = text.indexOf("\n---\n");
  const body = (cut >= 0 ? text.slice(cut + 5) : text.replace(/^# .*\n+/, "")).trim();
  return (
    <div className="ibody selectable">
      <h1 className="h2 itext">{captureTitle(item.text)}</h1>
      <button type="button" className="btn sm icopen" title="Open the captured file in full" onClick={() => openDoc(item.path)}>
        <Icon name="source" size={12} />
        Open the capture
      </button>
      {doc && (
        <div className="icapture">
          <Markdown content={body.length > 4000 ? `${body.slice(0, 4000)}…` : body} path={item.path} root={doc.root} />
        </div>
      )}
    </div>
  );
}

/** The open item: its first line as the title, the rest drawn as markdown at reading size. */
/** An action's text, then the quotes it came from (the header above says where it is). */
const actionBody = (i: InboxItem) => [i.text.trim(), "", ...(i.action?.quotes ?? []).map((q) => `> ${q}`)].join("\n");

function ItemBody({ text }: { text: string }) {
  const root = useStore(settings).vaultPath ?? "";
  const [first, ...rest] = text.split("\n");
  const body = rest.join("\n").trim();
  return (
    <div className="ibody selectable">
      <h1 className="h2 itext">
        <TaskText text={first.replace(/^[-*+]\s+\[.\]\s+/, "").replace(/\\([\\`*_{}[\]()#+\-.!&])/g, "$1")} />
      </h1>
      {body && <Markdown content={body} path="" root={root} />}
    </div>
  );
}

const LABEL: Record<string, string> = {
  next: "a next action",
  project: "a project",
  waiting: "waiting for",
  done: "done now",
  someday: "someday / maybe",
  reference: "reference",
  delete: "delete",
  ingest: "ingest into the wiki",
  meeting: "a meeting note",
  reply: "a reply",
};

/** Suggestions whose words Edit can change first: what the item becomes when it's a task or a project. */
const WORDED = new Set(["next", "waiting", "project", "someday", "todo"]);

/** What the AI suggests the item becomes, first, as the one suggestion component's row
 *  (src/Suggestions.tsx): Accept (↩) does it in one press, Edit changes its words first, Skip drops
 *  the suggestion and leaves the item. */
function SuggestionCard({ s, onAccept, onSkip }: { s: ClarifySuggestion; onAccept?: (text?: string) => void; onSkip: () => void }) {
  const what = LABEL[s.becomes] ?? s.becomes;
  return (
    <div className="card isugg">
      <SuggestionRow
        id={s.id}
        enterKey
        text={
          <>
            <div className="isugg-what">
              <Icon name="cpu" size={13} />
              Suggested: {what}
            </div>
            {s.text && s.becomes !== "delete" && <div className="isugg-text">{s.text}</div>}
          </>
        }
        detail={
          (s.project || s.context || s.effort || s.due) && (
            <span className="isugg-meta">
              {s.project && <span>{s.project}</span>}
              {s.context && <span>@{s.context}</span>}
              {s.effort && effortMinutes(s.effort) !== null && <span>{fmtEffort(effortMinutes(s.effort)!)}</span>}
              {s.due && <span>Due {fmtShortDate(s.due)}</span>}
            </span>
          )
        }
        accept={onAccept && { title: `Do what the AI suggests: ${what}`, run: (e) => onAccept(e?.text) }}
        edit={
          onAccept && WORDED.has(s.becomes)
            ? { title: "Change the words before doing it", fields: [{ key: "text", label: "The words", value: s.text }] }
            : undefined
        }
        skip={{ title: "Drop the suggestion; the item stays in the Inbox to clarify yourself", run: onSkip }}
      />
      {s.why && <p className="isugg-why">{s.why}</p>}
    </div>
  );
}

/** The next action or waiting-for, before it's written. */
function ClarifyForm({
  mode,
  start,
  projects,
  onClose,
  onSave,
}: {
  mode: "next" | "waiting";
  start: Clarified;
  projects: ProjectRow[];
  onClose: () => void;
  onSave: (c: Clarified) => void;
}) {
  const [c, setC] = useState<Clarified>(start);
  const [dueWord, setDueWord] = useState(start.due ?? "");
  const due = dueWord ? (resolveDateWord(dueWord, localToday()) ?? null) : null;
  // A next action needs a project or a context, or it would land back in the Inbox.
  const ok = !!c.text.trim() && (mode === "waiting" || !!c.project || !!c.context?.trim());
  const save = () => ok && onSave({ ...c, due });
  return (
    <Dialog onClose={onClose} width={520} label={mode === "next" ? "Next action" : "Waiting for"}>
      <div className="confirm">
        <h2 className="h2">{mode === "next" ? "Next action" : "Waiting for"}</h2>
        <label className="nnf">
          <span className="faint">{mode === "next" ? "What's the next physical step?" : "Who, and what are you waiting for?"}</span>
          <span className="inp">
            <input
              autoFocus
              value={c.text}
              onChange={(e) => setC({ ...c, text: e.target.value })}
              onKeyDown={(e) => e.key === "Enter" && save()}
            />
          </span>
        </label>
        <label className="nnf">
          <span className="faint">Project</span>
          <select
            title={
              mode === "next"
                ? "The active project this next action belongs to; with none, give it a context"
                : "The active project it belongs to, or none for the To Do list"
            }
            className="sel"
            value={c.project ?? ""}
            onChange={(e) => setC({ ...c, project: e.target.value || null })}
          >
            <option value="">{mode === "next" ? "None: give it a context below" : "None (the To Do list)"}</option>
            {projects.map((p) => (
              <option key={p.path} value={p.path}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
        <div className="row gap">
          <label className="nnf grow">
            <span className="faint">Context</span>
            <span className="inp">
              <input value={c.context ?? ""} placeholder="calls" onChange={(e) => setC({ ...c, context: e.target.value || null })} />
            </span>
          </label>
          <label className="nnf grow">
            <span className="faint">Effort</span>
            <span className="inp">
              <input value={c.effort ?? ""} placeholder="15m" onChange={(e) => setC({ ...c, effort: e.target.value || null })} />
            </span>
          </label>
          <label className="nnf grow">
            <span className="faint">Due {due ? `· ${fmtShortDate(due)}` : ""}</span>
            <span className="inp">
              <input value={dueWord} placeholder="fri, next week" onChange={(e) => setDueWord(e.target.value)} />
            </span>
          </label>
        </div>
        <p className="faint mono small">{taskLine({ ...c, due })}</p>
        {mode === "next" && !c.project && !c.context?.trim() && (
          <p className="faint small">
            <Icon name="info" size={12} /> With no project, it needs a context (calls, office…) to land on a list; without either it would
            come back to the Inbox.
          </p>
        )}
        <div className="row">
          <span className="grow" />
          <button type="button" className="btn lg" title="Close and leave the item in the Inbox (Esc)" onClick={onClose}>
            Cancel
          </button>
          <span
            title={
              ok
                ? "Save the task and take the item out of the Inbox"
                : c.text.trim()
                  ? "Give it a project or a context first"
                  : "Write the task first"
            }
          >
            <button type="button" className="btn lg pri" disabled={!ok} onClick={save}>
              Save
            </button>
          </span>
        </div>
      </div>
    </Dialog>
  );
}

/** File as reference: append the item's text to a note you pick (or a new one). */
function FileAsReference({ item, onClose, onDone }: { item: InboxItem; onClose: () => void; onDone: (title: string) => void }) {
  const [q, setQ] = useState("");
  const found = useSearch(q, ["note", "wiki"], 8);
  const text = itemText(item).replace(/^[-*+]\s+\[.\]\s+/, "");
  const append = async (path: string, title: string) => {
    try {
      await appendAsReference(path, text);
      onDone(title);
    } catch (e) {
      reportEditError(e);
    }
  };
  const create = async () => {
    const title = q.trim();
    if (!title) return;
    try {
      await newReferenceNote(title, text);
      onDone(title);
    } catch (e) {
      reportEditError(e);
    }
  };
  return (
    <Dialog onClose={onClose} width={520} label="File as reference">
      <div className="confirm">
        <h2 className="h2">File as reference</h2>
        <p className="muted small">Adds it to the end of a note as a bullet.</p>
        <label className="inp">
          <Icon name="search" size={14} />
          <input autoFocus placeholder="Find a note, or type a new note's name" value={q} onChange={(e) => setQ(e.target.value)} />
        </label>
        <div className="ifile">
          {(found?.hits ?? []).map((h) => (
            <button
              key={h.file.path}
              type="button"
              className="blink"
              title={`Add it as a bullet at the end of ${h.file.title}`}
              onClick={() => void append(h.file.path, h.file.title)}
            >
              <span className="lbt">
                <LayerTag layer="note" />
                <span className="ell">{h.file.title}</span>
              </span>
              <span className="faint">{h.file.path}</span>
            </button>
          ))}
          {q.trim() && (
            <button type="button" className="blink" title="Create a new note with this name holding the item" onClick={() => void create()}>
              <span className="lbt">
                <LayerTag layer="note" />
                <span className="ell">New note “{q.trim()}”</span>
              </span>
            </button>
          )}
        </div>
      </div>
    </Dialog>
  );
}
