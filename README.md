# Brainstead

A home for everything on your mind: tasks, notes and an LLM wiki that writes itself, over a folder of plain markdown.

Brainstead is a Mac and Windows app for [Getting Things Done](https://gettingthingsdone.com), notes and an [LLM wiki](https://gist.github.com/karpathy/442a6bf555914893e9891c11519de94f), all in one folder of markdown files (your vault) that other markdown editors can open too. Your tasks are `- [ ]` lines in your notes, gathered into GTD lists. AI assistants you already have on your computer (Claude Code, Codex, Copilot, Antigravity, or your own Ollama models on this computer, through Codex, for chats and runs you start) answer from the vault, build wiki pages from your sources with every claim quoted, and make changes for you, each listed with Revert.

See it on the [Brainstead website](https://brainstead.davies.co.za/), and learn it step by step with the [tutorials](https://brainstead.davies.co.za/tutorials/): Beginner, Intermediate, Advanced and Power user.

## Download

### Mac

For a Mac with Apple silicon (M1 or later) and macOS 14 or later.

1. Download [Brainstead.dmg](https://github.com/waynetd777/brainstead/releases/latest/download/Brainstead.dmg) from the [latest release](https://github.com/waynetd777/brainstead/releases/latest).
2. Open it and drag **Brainstead** onto **Applications**.
3. Open Brainstead from Applications. macOS says it can't check the app for malicious software, because it isn't notarised by Apple. Click **Done**.
4. Open System Settings › Privacy & Security, scroll down and click **Open Anyway** beside Brainstead, then **Open Anyway** again and enter your password.
5. The first screen asks for Full Disk Access. A vault in a cloud-synced folder (OneDrive, iCloud Drive, Dropbox) needs it, or macOS asks for each folder; you can skip it. Then choose your vault folder, or click **Create a new vault** for a new one with a few example notes to try things on.

### Windows

For Windows 10 or 11 (64-bit). WebView2, which it runs in, is already part of both.

1. Download [Brainstead_x64-setup.exe](https://github.com/waynetd777/brainstead/releases/latest/download/Brainstead_x64-setup.exe) from the [latest release](https://github.com/waynetd777/brainstead/releases/latest).
2. Run it. It installs for your user only, with no administrator rights.
3. The installer isn't signed yet, so SmartScreen shows "Windows protected your PC". Click **More info**, then **Run anyway**.
4. Open Brainstead from the Start menu. There is no Full Disk Access step on Windows: choose your vault folder, or click **Create a new vault** for a new one with a few example notes to try things on.

Brainstead opens a vault you choose read-only (a new one it makes for you opens writable). When you're ready for it to change files (ticking tasks, saving notes), turn off **Read-only** in Settings › Vault. See [First run](docs/features.md#first-run). To build it yourself instead, see [Building it](#building-it).

Brainstead checks for a new version once a day and offers to install it, on a Mac and on Windows; Brainstead › Check for Updates… (Settings › About › Check for Updates… on Windows) checks now.

<a href="docs/images/index.md#the-readme"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/today-dark.png"><img alt="Today: the day in a sentence, the capture box, overdue and deferred tasks, what you're waiting for, and where you left off" src="docs/images/today-light.png"></picture></a>

## What it does

- **Today and [GTD](https://gettingthingsdone.com).** Today sums up your day in a sentence and shows what's overdue, due, coming up this week and waiting. Quick capture (⌃⌥Space on a Mac, Ctrl+Shift+Space on Windows) works from any app. The Inbox, Tasks, Projects and a guided weekly review do the rest. [Tasks and GTD](docs/tasks.md)
- **Notes.** Read in View, write in Edit or Source. Wikilinks, tags, callouts, maths, diagrams, Tasks queries, Dataview and Templater all work. Ticket keys such as `ORBIT-12` can open in your browser. Saving never reformats what you didn't change, and won't overwrite a file changed elsewhere. [Notes](docs/notes.md)
- **A wiki built from your sources.** Ingest emails, Teams chats, PDFs, Office files and images, and the assistant writes wiki pages with every claim quoted from its source. Brainstead checks each quote. Initiative pages track what you're following: its actions (yours, delegated or someone else's) and decisions, each with the quote it came from. [The wiki and sources](docs/wiki.md)
- **Teams, Outlook and Slack, captured for you (macOS and Windows).** Capture what's open with the Chrome extensions, or turn on the sync to read your own chats, meeting transcripts, Inbox mail and calendar into `sources/` on their own. It uses your open Teams tab's sign-in, reads only and uses no Microsoft Graph. It keeps itself signed in: the extensions reload a background tab just before a token runs out, a token turned down for a moment is tried again at the next sync, and the top-bar dot and notifications speak only of a problem that has lasted. [Sync](docs/wiki.md#sync) Slack syncs the same way, while Slack is open in a browser tab. Sync now, Fetch again and an assistant's pull of a topic run in the background, so a long back-fill never times an assistant out: it follows the run with `run_status`.
- **Ask.** Chat with your assistant (Claude Code, Codex, Copilot, Antigravity, or Ollama's local models) about your vault, or let it drive Brainstead from a terminal. It can do almost anything you can do in the app. It can add images for the notes it writes, too. You pick the model, and how much effort each assistant puts in (for each chat and background job, too), or leave that to it. Every change is listed in Changes, where you can revert it, and so is every move to the Trash, yours included. [Ask and assistants](docs/ask.md)
- **Tools.** Draft reply drafts an answer to an email or Teams thread and can leave it in Outlook or Teams, unsent, for you to send. Meeting notes turns a Teams transcript into a meeting note. Compare checks a document against the policy it must follow (Doc check), or compares any two documents. [Meeting notes and the other tools](docs/wiki.md#meeting-notes-and-the-other-tools)
- **Day to day.** A menu-bar icon (a system tray icon on Windows), a daily brief of what came in and what's waiting on you, scheduled daily and weekly summaries, a daily check of the wiki, and help on every screen (`?`). [Day to day](docs/day-to-day.md)

[Features](docs/features.md) has the first run, the window and the keys.

## Licence

Brainstead is free software under the [GNU General Public License](LICENSE), version 3 or later: you may use, share and change it, and anything you pass on must stay free under the same licence. See [Licence and credits](docs/features.md#licence-and-credits).

## Building it

On a Mac you need Rust, Node.js and Xcode's command-line tools.

```sh
npm install
make dev          # run it with hot reload
make install-app  # build it and put it in /Applications
```

On Windows you need Rust (rustup, stable-msvc), Visual Studio Build Tools with the "Desktop development with C++" workload, Node.js 22 or later, Python 3 (as `python3` on your PATH) and ruff. There is no `make` on Windows.

```sh
npm ci
npm run tauri dev      # run it with hot reload
python tools/check.py  # the full check
npm run tauri build    # the installer, in src-tauri/target/release/bundle/nsis/
python tools/install_windows.py  # build it and install it for your user
```

[Development](docs/development.md) has the rest: signing, the checks, the MCP server, evals, screenshots and where things live.
