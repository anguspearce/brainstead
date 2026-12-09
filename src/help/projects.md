---
title: Projects
kind: screen
screens: [projects]
order: 4
summary: Every project note by status and area, with its next actions, waiting-fors and a flag when one is stuck.
---
A project is a note named `Project. <name>.md`. Its properties hold its status, area and outcome. Its tasks are those written in it, those in its documents, and any task elsewhere that links it. In the daily and weekly summaries, area Personal goes under **Personal** and any other area under **Work done**, done projects included.

## Find a project
**Active**, **On hold**, **Someday** and **Completed** in the top bar switch by status, each with its count (in a narrow window the counts go, then the four become a drop-down menu). The list groups projects by area (no area last). Under each project's name, a grey line says how many next actions and waiting-fors it has and when the note or any of its tasks last changed. Click a project to open it on the right, and click it again to let it go. Click an area's name to fold its projects away or show them again; what's folded is remembered.

To put areas or projects in your own order, point at a row and drag it by the grip on its left: an area among the areas, a project among its area's projects. **No area** stays last, and areas and projects you haven't moved come after the ones you have, A to Z. The order is kept in Brainstead's settings on this Mac, not in your notes.

To rename an area, point at its band and click the pencil, type the new name and press `↩`. It changes the area on every project under it, whatever its status, undone together with **Undo** in the toast. The area keeps its place in your order, and undoing the rename puts the old name back where it was. A name already in use merges the two, where that area was.

An active project that's stuck says **No next action** in red, and one that's quiet says **Quiet** in grey when nothing has changed for two weeks (worth a look, not a problem); an assistant sees the same flags. The sidebar counts active projects, in bold when any has no next action.

## Work on a project
Click a project to open it. Edit its name, **Done looks like** (the outcome) and **Area** in place (each has a pencil): click, type and press `↩`. Renaming the project renames its note, as **Rename** in the file menu does: links to it follow, and **Undo** in the toast (or ⌘Z) puts the old name back. To change anything else in the note, click the pencil on the project's row, or **Edit** under its tasks: the project note opens in Edit.

**Next actions** lists its open tasks. Tick them, drag them into order (an assistant can too), click a task's chips to change its fields, use its ⋯ menu or the task-list keys. Type in **Add a next action** and press `↩` to add one under the note's `## Next actions` heading; `@calls`, `effort:15m` and `due:fri` work as in capture.

**Waiting for** and **Someday / maybe** list those tasks when there are any. Each waiting-for has **Draft nudge**, which asks [Ask](app:ask) for a follow-up to copy into Outlook or Teams.

When the project has a tracker, **Current state** under its name shows the tracker's `## Current state` section (the first tracker by title, when there are several); the tracker's name beside it opens it.

The side shows the project note, its **Documents**, the other notes that link it (**Show all** when there are more than 12), **Tickets and links**, wiki pages it links, recent activity and what's done (cancelled tasks struck through).

**Tickets and links** appears once a prefix is set under **Reference links** in [Settings › Notes](app:settings/notes). It gathers each ticket key and link written in the project note's properties, its documents' properties and the project's open tasks, once each. Each says where it appears: **Project note**, a document's title, **Next action**, **Waiting for** or **Someday / maybe**. Click one to open it in your browser. It isn't shown when there are none. Write a key where it belongs, on the task or in the `tickets:` property of the project note or one of its documents, and the card collects it.

## Documents
A note belongs to a project when a line near its top, within its first 15 lines after the properties, says `Project: [[Project. <name>]]` (an alias such as `[[Project. <name>|<name>]]` is fine). Only the first such line counts. The line can be indented, but it must start with `Project:` and the link: a Dataview field (`Project:: [[…]]`), a bold label (`**Project:**`) and a line in a code block or an HTML comment don't count, nor does a link inside an HTML comment on the line. Only notes belong to projects, not wiki pages, sources or templates. **Documents** lists these notes by type: Tracker, Plan, Findings, Review, Ticket, Prompt, then Other, each with its `summary` property when it has one.

A document's tasks are the project's, on its page, on [Tasks](app:tasks) and in its counts, and in the task's pane each says **From its note's Project: line** instead of offering Clear: to take it out of the project, move it to another note. The exception is a task whose own line links a different project: its Clear takes that link off, and the task is the note's project's again. A task whose own line links a project note that isn't there is in no project and has no Clear; picking a project in its pane puts that one in place of the missing link.

## Trackers
A tracker (`Tracker. <title>.md`) keeps where the work stands. Its shape is the opening with the `Project:` line, then `## Current state`, `## Blockers`, `## Next` and `## Log`, the Log a list of dated lines (`- 2026-10-02: …`) newest first. Any other sections stay below those. A heading with more after its name, behind a bracket or a dash (`## Log (newest first)`), is that section. A heading or a Log line inside an HTML comment (`<!-- … -->`) is left where it is and doesn't count. An assistant can put a tracker in this shape (reshape_pages, naming it), which adds the missing sections empty and sorts the Log without dropping a line; a tracker whose `Project:` line is inside a section is left as it is, with why, since sections added above the line could push it past the 15 lines that make the note the project's, and so is one that needs you where reshaping changes nothing (an undated Log line, text between Log lines). An assistant can also rewrite its Current state and add a Log line (write_current_state). Rewriting the Current state changes only its own text, above any `###` parts it has (and an `updated:` property, which moves to today), a Log line is spaced like the entries below it, and a section or line it adds follows the note's blank lines (one after each heading, or none). A write to a tracker's sections that would push its `Project:` line past those 15 lines is refused, with why, and so is a Current state or Log line that opens an HTML comment without closing it, which would hide the rest of the note. Both are recorded in [Changes](app:review), where you can revert them.

## Update a project with what's happened
**Update…** in the project's bar takes a line saying what has happened ("the vendor signed, kickoff is on the 3rd"). An assistant applies it in the background, in an Ask chat of its own called **Update: …**, with Brainstead's own tools: it marks things done or dropped, changes a date, owner or wording, adds a follow-up (a waiting-for when someone else has the next step) and notes what happened on the project's or initiative's page. Change only what the update means is the rule it works to; when it can't tell, it changes nothing and says what it needs. While it works it's in the sidebar's Running line; when it ends a message says what it changed, with **Open** for its chat. Every change is in [Changes](help:review) with **Revert**, made at once as anything you start is.

## Change its status
Under the tasks are **Mark complete** (or **Make active**), **Edit** and ⋯. They change only the note's status:

- **Mark complete** moves it to Completed.
- **Make active** brings it back to Active.
- **Put on hold** (on ⋯) moves an active project to On hold.
- **Someday** (on ⋯) parks it on Someday.

**Ask about this project** (on ⋯) opens [Ask](app:ask) with the project note attached. **Move to the Trash** (on ⋯) says how many tasks are in the note, how many elsewhere link it and how many are in its documents, then moves it to the [Trash](app:trash). **Undo** in the toast, or restoring it, brings it back; until then, tasks elsewhere link a missing note, and the tasks in its documents have no project.

## Find projects in your notes
At the top of the **Active** projects, **Find tasks and projects** has an assistant read your last 90 days of notes for work they keep coming back to that isn't a project yet. A one-line chip says how many it found (**2 suggestions**, with a spinner while it reads), with **Suggest**, then **Suggest again**, beside it. Click the chip to open the list and again to fold it; Brainstead remembers which. Each suggestion has a name, what done looks like, the notes it rests on and up to three next actions. Suggested tasks show in [Tasks](app:tasks)' Next actions.

- **Accept** makes the project note with its first actions, revertable in [Changes](app:review).
- **Edit** changes its name or outcome first. A name can't contain `/ \ : * ? " < > | [ ] # ^` or start with a dot.
- **Skip** leaves it out for good.

## Start a new project
**New project** asks for a **Name**, what **Done looks like** and an **Area** (areas in use are offered). **Make project** writes `Project. <name>.md` with its properties and `## Next actions`, `## Waiting for` and `## Notes` headings. ⌘Z undoes it.

Or start one from ⌘K, or from an [Inbox](app:inbox) item with `P`.

## Link tasks to a project
Add the project's link to a task's line, as in `- [ ] Draft the launch post [[Project. Orbit App launch]]`, or click the row's **+** and choose Project (or its project chip, to change it), or use More… in its ⋯ menu or the task pane on [Tasks](app:tasks). Rows show the project as a chip; click it for **Open** with the project's name, or to choose another. A task in one of the project's documents belongs to it already.

## Resize the panes
Drag the line between the project list and the open project to resize them, and the line beside a project's side column; a double-click puts either back ([pane widths](help:settings-general)).
