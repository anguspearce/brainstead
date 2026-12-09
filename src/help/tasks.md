---
title: Tasks
kind: screen
screens: [tasks]
order: 3
summary: Every task in the vault, live from the notes it's written in, as GTD lists you can tick, date, filter and reorder.
---
A task is a `- [ ]` line in any note. Tasks lists them all, and each change rewrites only that one line in its note. A checklist inside a wiki page, a source or a template isn't a task here, and isn't counted in the tray, in Projects or by an assistant either.

## Choose a list
Each list on the left shows its count:

- **Next actions**: open tasks without `#followup`, `#waiting-for` or `#someday-maybe`, and the sidebar's count. Deferred tasks stay off until their day, tasks still in the [Inbox](app:inbox) until you clarify them, and the tasks of a project that's On hold or Someday until it's active again (they still show on the project's page in [Projects](app:projects)).
- **Follow-ups**: tasks tagged `#followup`.
- **Waiting for**: tasks tagged `#waiting-for`.
- **Deferred**: tasks with a defer date, soonest first.
- **Someday / maybe**: tasks tagged `#someday-maybe`.
- **Done this week** and **Done last week**: ticked tasks by done date, weeks starting on Monday.

To copy a task's words, drag across them (or double-click a word) and press `⌘C`, or right-click the selection and choose Copy. Selecting doesn't choose the row. The same works for Inbox items, answers in Ask, quotes and the other text you'd want to copy.

In Next actions, Follow-ups, Waiting for and Someday / maybe, drag rows by their grip to set your own order (not while grouped, or sorted by priority). The order is saved at the end of each line as `^rank-1024`, and the list is renumbered when it needs room. Tasks a search or filter hides at the time keep their places next to the tasks they followed. An assistant moves a task the same way.

## Use the keys
- `↑` and `↓` choose a task, carrying on into the next list.
- `↩` puts the task's words in a box on its row to change.
- `Space` ticks or unticks it.
- `⌫` deletes it (`⌘Z` puts it back).
- `/` goes to **Search tasks**.

They work on [Today](app:today), [Projects](app:projects) and the [Weekly review](app:weekly) too, where `↩` opens the task's note, but not in task blocks inside a note.

## Update a task with what's happened
**Update…** in a task's ⋯ menu takes a line saying what has happened ("Maya has replied", "moved to next Friday"). An assistant applies it in the background, in an Ask chat of its own called **Update: …**, with Brainstead's own tools: it marks things done or dropped, changes a date, owner or wording, adds a follow-up (a waiting-for when someone else has the next step) and notes what happened on the project's or initiative's page. Change only what the update means is the rule it works to; when it can't tell, it changes nothing and says what it needs. While it works it's in the sidebar's Running line; when it ends a message says what it changed, with **Open** for its chat. Every change is in [Changes](help:review) with **Revert**, made at once as anything you start is.

## Tick, defer and undo
Tick a task to mark it done; it gets a done date (`✅ 2026-10-03`). Untick it to remove it. ⌘Z undoes up to five task changes, even after a restart, as long as the line hasn't changed since. A deleted task goes back between the two lines it sat between; if they're no longer next to each other, it isn't put back.

Click a chip on a row to change that field: the due or defer date, priority, a context, the effort or the project. Each opens a small picker with its quick choices:

- **Due**: Today, Tomorrow, Mon or Next week.
- **Defer until**: Tomorrow, Mon, Next week or 2 weeks. A deferred task stays off Next actions until that day, then shows on [Today](app:today).
- **Pick…** for a calendar, **Clear** to remove.
- Priority, context, effort and project, with quick chips and **Find…** or **Other…**. The project's picker also has **Open** with the project's name, to go to it on [Projects](app:projects).

To add a field the task hasn't got, point at the row (or select it) and click its **+**: it lists the fields the task has none of (due, defer, start, priority, context, effort, project) and opens that field's picker.

Right-click a row, or click its ⋯ button, for the task's menu:

- **Rename…** changes the task's words in the menu (`↩` keeps, `Esc` goes back); its dates and tags stay.
- **Mark in progress** (its box shows a dot) and **Back to to-do**.
- **Waiting for someone**, **Cancel task** and **Reopen** on a cancelled task.
- **More…** shows every field in one place: the due, defer, start and created dates, priority, context, effort and project, with the same quick choices as the chips. A start date doesn't hide the task; it only makes it less urgent until then.
- **Open** with the note's name, and **Delete task**, which ⌘Z puts back.

The chips, the **+**, the ⋯ menu and the task pane work the same on [Today](app:today), [Projects](app:projects), the [Weekly review](app:weekly) and in task blocks inside a note.

## Use the task pane
Click a task to show it in the pane on the right; click it again to let it go. On a narrow window the pane slides over the list from the right instead of taking a column: `Esc` or its × puts it away and the task stays picked, and clicking a task brings it back. The pane shows every field at once, in one column: its dates with quick picks (**More dates…** adds start and created), priority, context, effort and project, then the ⋯ menu's **Rename…**, **Mark in progress**, **Waiting for someone**, **Cancel task**, its note and **Delete task**. Fields the pane doesn't set (a recurrence, an id) and its other tags are listed under them. Context offers the ones in use plus calls, computer, errands, office and personal, or **Other…** for a new one.

To change a task's words in any list, point at it and click the pencil after them, or press `↩` on the selected one (`↩` keeps, `Esc` drops; dates and tags stay).

**Lives in** shows the note, line and heading; click it to open the note there. **Ask about this** opens [Ask](app:ask) about the task. ⌘Z undoes any change.

## Group, filter and save lists
**Group by** in the top bar (**None**, **Project**, **Context**, **Due** or **Priority**) groups the list, with a band and count per group; in a narrow window it's a drop-down menu instead. Grouped lists can't be dragged. Priority bands run Highest, High, Medium, Low, Lowest, then **No priority**.

The **Sort** menu beside the effort menu picks **Manual order** (the list's own order, the default: your dragged order, or by date in Deferred and the Done lists) or **By priority**: highest first, tasks with no priority last, and tasks of the same priority keep the list's own order. A sorted list can't be dragged; switch back to **Manual order** to reorder. The sort isn't kept in saved lists.

Click a group's name in its band to fold its tasks away; the band and its count stay, and what's folded is remembered for each grouping. **Collapse all** in the top bar folds every group showing, and becomes **Expand all** once they're all folded; **Expand all** opens every group, including any a search or filter is hiding. A folded group stays folded while you search or filter; its count says how many of its tasks match.

**Search tasks** narrows every list to tasks with all the words you type, in their text, note, heading, project, tags or context. The counts on the left follow, and `Esc` clears it. Context chips (**All**, `@calls`, `@office`…) show one context; click the chip again, or **All**, to show all. The effort menu shows tasks of 15 minutes, 30 minutes or an hour or less.

**Save this list…** keeps a context, effort and grouping under a name, under Saved on the left. Its x forgets it; the tasks stay. An assistant can use the same search, sort, grouping and filters.

## Find tasks in your notes
In **Next actions**, **Find tasks and projects** has an assistant read your last 90 days of notes (not the wiki, sources, templates or project notes) for things you'd do, or are waiting on, that aren't tasks yet. At the end of the search and filter bar, a chip says how many it found (**2 suggestions**, with a spinner while it reads) and **Suggest** starts it, then **Suggest again** looks once more; **Stop** shows while it runs. It runs only when you start it, here, in [Projects](app:projects) or from `⌘K`. Click the chip to open the list under the filters and again to fold it; Brainstead remembers which.

Each suggestion names its note: hover for the quote, click to open it. Brainstead checks the quote is in that note and leaves out anything that's already a task.

- **Accept** adds the task to its project's Next actions, or the To Do list, and lists it in [Changes](app:review), where you can revert it.
- **Edit** lets you reword it first (`↩` adds it, `Esc` leaves it).
- **Skip** leaves it out.

Neither comes back. Suggested projects are at the top of [Projects](app:projects). Its model is set under Models by job in [Settings › AI assistants](app:settings/assistants).

## Add a task
**New task** opens the capture box and puts the task under Other on the To Do list, with the list's tag and chosen context: `#followup` in Follow-ups, say, or `#context/calls` with `@calls` chosen. With neither, it waits in the [Inbox](app:inbox); the tooltip says which. As you type:

- `due:`, `defer:`, `start:` or `created:` and a word (today, tomorrow, fri, next week, +3d, 2026-10-05) become dates. `due:` on its own opens a date picker.
- `@calls` becomes the context tag `#context/calls`.
- `effort:15m` becomes `[effort:: 15m]`. Efforts read 15m, 1h, 1h30m or 2d (a day is 8 hours).
- `[[` links a note and `#` adds a tag, with suggestions from the vault.

## How tasks are written
Tasks are plain markdown, so other editors read them too.

- Dates are emoji before the date: `📅` due, `⏳` deferred until, `🛫` start, `➕` created, `✅` done.
- Priority is one emoji: `🔺` highest, `⏫` high, `🔼` medium, `🔽` low, `⏬` lowest.
- A context is a tag like `#context/calls`, and effort a field like `[effort:: 30m]`.
- A task belongs to a project when it's in the project's note, links `[[Project. Orbit App launch]]`, or is in one of its documents, a note with a `Project: [[Project. Orbit App launch]]` line near its top ([Documents](help:projects)). A project link at the end of the words shows as the project under the row; one inside the sentence stays in the words.
- A recurring task carries a rule such as `🔁 every week`. Tick it and the next one is added above, with its dates moved on.
- Tasks inside quotes and callouts (`> - [ ] Call Maya`) work like any other.
- A link is `[label](https://example.com)`. A row shows just the label, or a bare web address as its domain, and a click opens it in your browser without selecting the row. A ticket key such as `ORBIT-12` does the same once its prefix is set in [Settings › Notes](app:settings/notes). Write a key once, on the task or note it belongs to: the note and its project gather them.

Rows show these under the task as one line of grey text with small icons, not emoji: an overdue date is red and one due in the next three days is darker. In its project's own note a row shows the project, not the note's name. If the tasks can't be read, the list says **Couldn't load the tasks.** with **Retry**.

An assistant can change tasks as you can here; each change is listed in [Changes](app:review) with Revert. A task it adds gets the list's tag, as **New task** does, and one with no project waits in the [Inbox](app:inbox).

## Resize the panes
Drag the line beside the lists, or beside the task pane, to resize them; a double-click on it puts it back ([pane widths](help:settings-general)).
