# Tasks and GTD

Brainstead runs [Getting Things Done](https://gettingthingsdone.com) (GTD) over the tasks already in your notes. A task is a `- [ ]` line in any note. Brainstead gathers them into lists, and each change rewrites only that one line, so other markdown editors see the same task.

[Today](#today) · [Quick capture](#quick-capture) · [The Inbox](#the-inbox) · [Tasks](#tasks) · [Projects](#projects) · [The weekly review](#the-weekly-review) · [How tasks are written](#how-tasks-are-written)

## Today

On Windows, ⌘ is Ctrl, so Today's ⌘1 is Ctrl+1, and the other screen shortcuts follow it up to 0.

<a href="images/index.md#tasks-and-gtd"><picture><source media="(prefers-color-scheme: dark)" srcset="images/today-dark.png"><img alt="Today: the day in a sentence, the capture box, the Overdue, Due today, Deferred until now, Coming up this week and Waiting for bands, and the right-hand cards" src="images/today-light.png"></picture></a>

Today (⌘1) is what needs you now:

- The day in one sentence under the greeting, each count a link to its band, then bands for **Overdue**, **Due today**, **Deferred until now**, **Coming up this week** (due in the next seven days) and **Waiting for**. On a wide window the last three sit beside the first two. A task deferred to a later day stays off Today until then, even if it's due. Tick, date and change tasks in place; ⌘Z undoes.
- `@context` chips to show one context.
- A capture box, the same as Quick capture.
- **To process**, the one list of what needs you: the Inbox to clarify (sources waiting to be ingested among it), changes held for you, bookmarks to triage, Wiki health to decide, and the weekly review on its day. Each row's count is the one its screen shows, as the sidebar and the menu-bar window count, and its button names what you do: **Clarify**, **Decide**, **Triage**, **Start**.
- The latest **Daily brief**, **Weekly summary** and **Daily summary**, and, with the sync on, your **Upcoming meetings**.
- **Continue where you left off**.

A waiting-for row shows how many days it has waited. **Draft nudge** drafts a follow-up with Ask to copy into Outlook or Teams; nothing is sent.

## Quick capture

Press ⌃⌥Space in any app (Ctrl+Shift+Space on Windows; change it in Settings › General).

- Type a task and press ↩. It goes on the To Do list under Other.
- Press Tab for a **Scratchpad note**. It goes to the Scratchpad under a date and time heading.
- As you type, `due: fri`, `defer: +3d`, `@calls` and `effort:15m` become the task format. `[[` links a note and `#` adds a tag.

Both kinds wait in the Inbox.

## The Inbox

<a href="images/index.md#tasks-and-gtd"><picture><source media="(prefers-color-scheme: dark)" srcset="images/inbox-dark.png"><img alt="The Inbox: captures, Scratchpad notes and tasks to clarify, one open with its choices" src="images/inbox-light.png"></picture></a>

The Inbox (⌘2) lists what you've captured but not decided: first the **Actions** on your [initiatives](wiki.md#initiatives) that are yours, and those you delegated that are past their due date or, with no due date, were handed over more than a week ago (Next action or Waiting for makes the task, with the action's due date, and marks the action so it leaves the Inbox; Done and Drop mark it done or dropped, and Move to… (`M`) moves it to another initiative; the task links the action, so ticking it marks the action done), then emails and Teams chats from the browser extensions, sources added to `sources/` and not yet ingested, Scratchpad notes, and tasks under Other on the To Do list. Pick one (`J` and `K` move) and choose what it becomes. A suggestion from the AI shows first, and `↩` accepts it; the choices are in two lists, **It needs doing** and **It doesn't need doing**:

| Key | Choice |
|---|---|
| `N` | Next action, with its project, context, effort and due date |
| `T` | To Do: at the top of the To Do list's To Do as it is (unranked, so it sorts first), nothing to fill in |
| `P` | A new project |
| `W` | Waiting for |
| `D` | Done now (under 2 min); `D` is Draft a reply on an email thread, which has no Done |
| `S` | Someday / maybe |
| `F` / `K` | File as reference in a note / keep a capture in Sources |
| `M` | Move an action to another initiative (a transcript's `M` is its meeting note) |
| `⌫` | Delete |

The keys ignore typing that wasn't meant for the Inbox: a key in the second and a half after Brainstead comes back to the front, and keys pressed in quick succession, as when a password goes to the wrong window. Press the key again on its own.

Under the items, a **Bookmarks** band lists the bookmarks to triage; click one to open Triage on it.

Tick several items (a section's header box ticks them all) to act on them together: make meeting notes, ingest, put them on the To Do list, keep in Sources, mark done, move to Someday / maybe or delete. One that fails doesn't stop the rest: it stays ticked and the message says why. Next action, Waiting for and New project stay one at a time.

A capture offers only the choices that fit its kind. A transcript: make a meeting note (`M`), ingest (`I`), ask about it (`A`), keep in Sources (`K`) or delete. An email or chat thread: draft a reply (`D`), ingest, ask, Next action, To Do, New project, Waiting for, Someday / maybe, keep in Sources or delete. Any other capture: the same without the reply or Waiting for. A capture has no Done now, and only a thread can be Waiting for. **Ask about this source** starts a chat about it in Ask, where a **Still in the Inbox** strip takes it out when you're done. A transcript stays in the Inbox until its meeting note is made and ingested; if either fails it stays, to be chosen again. Suggest only suggests what the Inbox offers for that kind of item. **Suggest** in the top bar suggests a choice for the first 20 items (then it's **Suggest again**); ↩ or **Accept** takes one, **Edit** changes its words first, **Skip** drops it. ⌘Z undoes each choice.

## Tasks

<a href="images/index.md#tasks-and-gtd"><picture><source media="(prefers-color-scheme: dark)" srcset="images/task-pane-dark.png"><img alt="Tasks: Next actions with a task open in the pane on the right, showing its dates, priority, context, effort and project" src="images/task-pane-light.png"></picture></a>

Tasks (⌘3) has the GTD lists: **Next actions**, **Follow-ups**, **Waiting for**, **Deferred**, **Someday / maybe**, and **Done this week** and **last week**. Next actions leaves out deferred tasks until their day, Inbox tasks until you clarify them, and the tasks of a project that's On hold or Someday until it's active again (the task's `projectStatus`, read from its project note's `status`; they still show on the project's page).

- Only tasks in your notes count. A checklist in a wiki page, a source or a template isn't listed here, counted in the tray or Projects, or listed by an assistant.
- Tick to finish a task; a recurring one gets its next occurrence. ⌘Z undoes.
- A row's chips (due, defer, priority, context, effort, project) each open a picker with their quick choices, and its **+** adds a field it hasn't got. The ⋯ menu, or a right-click, renames a task, marks it in progress or waiting for, cancels, deletes or opens its note, and its **More…** sets every date, priority, context, effort and project in one place. The pane on the right shows all of them at once.
- Drag rows into your own order, kept in the file as `^rank-N`. **Sort** switches from **Manual order** (the list's own order: yours, or by date in Deferred and the Done lists) to **By priority**: highest first, tasks with no priority last, same-priority tasks in the list's own order. Drag only works in **Manual order** and while the list isn't grouped.
- Keys: `↑` `↓` choose, `↩` opens, `Space` ticks, `⌫` deletes (⌘Z puts it back), `/` searches. They work on Today, Projects and the weekly review too.
- **Search tasks** narrows every list to tasks matching all its words.
- Group by **Project**, **Context**, **Due** or **Priority**, filter by context and effort, and **Save this list…**.
- Click a group's name in its band to fold its tasks away, or **Collapse all** and **Expand all** in the top bar; what's folded is remembered for each grouping.
- **New task** takes the current list's tag and context. From a list with neither, it waits in the Inbox.
- **Find tasks and projects** has an assistant read your last 90 days of notes for tasks and projects you haven't written down. A one-line chip (at the end of Tasks' filter bar, at the top of Projects) says how many it found, with **Suggest**, then **Suggest again**; click it to open the list. Each suggestion quotes its note; **Accept**, **Edit** or **Skip** it. Accepted ones are listed in Changes with Revert. It runs only when you start it.

## Projects

<a href="images/index.md#tasks-and-gtd"><picture><source media="(prefers-color-scheme: dark)" srcset="images/projects-dark.png"><img alt="Projects: active projects by area with their next actions and waiting-fors, one open on the right" src="images/projects-light.png"></picture></a>

A project is a note named `Project. <name>.md`, with its status, area and outcome as properties. Its tasks are the ones written in it, the ones in its documents, and any that link it. Projects (⌘4) lists them by status and area.

A note is one of a project's documents when one of its first 15 lines after the properties says `Project: [[Project. <name>]]` (an alias is fine; indented is fine; a `Project::` field, a bold label, a line in code or an HTML comment doesn't count, nor does a link in a comment on the line; only the first such line counts; notes only, not the wiki, sources or templates). Its tasks belong to that project, and the task pane says **From its note's Project: line** in place of Clear, unless a task's own line links another project, or a project note that isn't there. The project's page lists its documents by type (Tracker, Plan, Findings, Review, Ticket, Prompt, Other) with each one's `summary` property, and shows its tracker's **Current state** under the project's name. A tracker's shape is `## Current state`, `## Blockers`, `## Next` and `## Log` (dated lines, newest first) after the `Project:` line, other sections below; an assistant can reshape a tracker to it and write its Current state and Log lines, each a change in Changes. A reshape leaves a tracker as it is when its `Project:` line is inside a section or it needs you (an undated Log line, text between Log lines), and a write that would push the `Project:` line past the first 15 lines is refused; either comes back with why.

An active project with no next action says **No next action** in red, and one where nothing has moved for two weeks says **Quiet** in grey. Add next actions, edit the outcome, area and status, and draft nudges for waiting-fors. **New project** writes the note with its headings.

A project's page also has a **Tickets and links** card: each ticket key and link written in the project note's properties, its documents' properties and its open tasks, once each, with where it appears (**Project note**, a document's title, **Next action**, **Waiting for** or **Someday / maybe**). It appears only once a reference prefix is set, and is left out when there is nothing to list. `list_projects` gives the same as its `references`, and none without a prefix.

- Click an area to fold its projects away; what's folded is remembered. Its pencil renames the area on every project under it; it keeps its place in the order, and undoing the rename (the toast's Undo, ⌘Z, Revert in Changes) puts it back where it was.
- Drag an area, or a project within its area, by its grip to put them in order. The order is a Brainstead setting, not written to your notes; ones never moved come after, A to Z.
- Click the project's name on its page to rename it; its note is renamed and links to it follow.
- The pencil on a project's row, or **Edit** on its page, opens the project note in Edit.

In the daily and weekly summaries, area Personal goes under **Personal** and any other area under **Work done** ([Day to day](day-to-day.md)).

### Update…: say what's happened

An Inbox item (`U`), a task's ⋯ menu and a project's bar have **Update…**: a line saying what has happened, such as "Lena has already replied to Maya" on a *Close the loop with Maya* action. Brainstead hands it to an assistant in an Ask chat of its own (**Update: …**), in the background, and it applies the update with Brainstead's tools: the action or task done or dropped, a new date or owner, a follow-up when someone else has the next step, a dated line on the project's or initiative's note. When it can't tell what the update means it changes nothing and says so. The sidebar's Running line shows it while it works and a message says what changed when it ends; each change is in Changes with Revert. Assistants can do the same with the `update_item` tool, but not in an unattended session.

## The weekly review

<a href="images/index.md#tasks-and-gtd"><picture><source media="(prefers-color-scheme: dark)" srcset="images/weekly-dark.png"><img alt="The weekly review: the steps by phase on the left, and the current step's real items to act on" src="images/weekly-light.png"></picture></a>

The weekly review walks you through GTD's three phases, Get clear, Get current and Get creative, in eleven steps over your real lists, acting on each item as you go.

- Open it from **Weekly review** in the sidebar, or **Start** on Today from the review's time (Friday 16:00 by default, set on its start page or in Settings › Automations).
- **Pause** keeps your place.
- **Finish and save** writes the week's review note. ⌘Z undoes it.

On a Monday or Tuesday it covers the week just ended, otherwise this week. The scheduled weekly summary is separate, and reads your review note.

With an AI assistant set up, each step shows suggestions from your week, such as a task to add from a meeting, one to tick, defer, reword, mark waiting for or move to Someday / maybe, or what an Inbox item should become. Each has **Accept**, **Edit** (where there are words to change) and **Skip**, as suggestions do elsewhere; **Suggest again** prepares a fresh set. Nothing changes until you click, and each one can be undone. What an assistant accepts for you is made as a change in Changes, with Revert, and held there when a check fails; an Inbox item it clarifies follows the Inbox's own rules. Assistants use `weekly_review`, `weekly_suggestion` and `weekly_step`.

## How tasks are written

Tasks follow the widely used Tasks format, so other markdown editors read them:

```markdown
- [ ] Call Sam about the launch date #context/calls [effort:: 15m] 📅 2026-10-06 ^rank-2048
- [ ] Security sign-off from Lena #waiting-for ➕ 2026-09-30
- [x] Send the steerco pack ✅ 2026-10-02
```

- Dates: `📅` due, `⏳` deferred until, `🛫` start, `➕` created, `✅` done, `❌` cancelled.
- Priority: `🔺` highest, `⏫` high, `🔼` medium, `🔽` low, `⏬` lowest.
- Repeat: a rule such as `🔁 every week`.
- A deferred task stays off Next actions until its day. A start date doesn't hide a task; it only makes it less urgent until then.
- A context is a `#context/<name>` tag, and effort a `[effort:: …]` field.
- `#followup`, `#waiting-for` and `#someday-maybe` put a task on those lists.
- A task belongs to a project when it's in the project's note, links it, or is in one of its documents (a note whose `Project:` line names it) without linking another project or a project note that isn't there.
- Tasks inside quotes and callouts (`> - [ ] …`) count too.
- A link is `[label](https://example.com)` and a bare web address works too. A row shows the label (or the domain) as a link that opens in your browser; a click doesn't select the row. In an Inbox list row it is plain text, since the row is itself a button. A ticket key such as `ORBIT-12` is a link when its prefix is set under Reference links in Settings › Notes ([Notes](notes.md#reference-links)). Write each key once, on the task or the note it belongs to.

The app shows dates and fields as icons and plain text under the task, never the emoji.
