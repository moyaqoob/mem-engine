# mem-engine

A local memory layer for a git project: collect what you did, store it in the repo, and **read** it again — session, files, commits, commands — without leaning on AI by default.

## Quick start

```bash
cargo install --path .
cd your-project
mem-engine init
mem-engine sync
mem-engine session today
```

## Commands

```text
mem-engine init
mem-engine sync
mem-engine session|files|commits|commands [today|yesterday|since|on YYYY-MM-DD]
mem-engine why <n>
```

- **init** — creates `.mem-engine/`, adds it to `.gitignore`, installs a `pre-push` hook that runs `sync` (warns on failure, never blocks push)
- **sync** — collects git / shell / transcripts / PRs into `.mem-engine/db.sqlite`, then rule-based facts
- **lenses** — readable views of your work for a time window
- **why** — events behind a stored fact

Optional AI narration (`--narrate`) is intentionally not in the default path.
