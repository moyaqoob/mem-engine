# mem-engine — Readable Memory CLI Design

**Date:** 2026-11-28  
**Status:** Approved for planning  
**Supersedes in spirit:** flat `events`/`resume` as the hero UX; central Postgres as the product store  
**Keeps:** collect → store → rules-based facts; optional AI only as narration

---

## 1. Philosophy

People lean too hard on AI and forget that **reading their own changes and code** is how they actually remember work. mem-engine exists to put that reading back in front of them.

- **Default:** clear, human-readable views of what *you* did — sessions, files, commits, commands — grounded in stored events and git.
- **Not default:** AI summaries that replace looking at the log.
- **Optional AI (`--narrate`):** a polish layer over the *same* selected rows when an API key is present. AI never invents events; if the key is missing, the truth view still works.

Accuracy of *what happened* comes from local collection and rules. Reasoning/narration may use an API key; it must cite or stay faithful to those rows.

---

## 2. Product shape

### 2.1 Decentralized, per-project

Each git repo that installs mem-engine gets its own footprint:

```text
<repo>/
  .mem-engine/
    db.sqlite          # source of truth for this project
    config.toml        # optional narrate settings / key ref (never commit)
  .gitignore           # must include .mem-engine/
  .git/hooks/pre-push  # refresh local memory before push
```

- Memory is **local to the project**, not a shared cloud/Postgres brain.
- **SQLite in `.mem-engine/db.sqlite`** replaces project-global Postgres for this design.
- `mem init` (or first use) creates `.mem-engine/`, ensures gitignore, installs the hook.

### 2.2 Gitignore + pre-push (both)

| Step | Behavior |
|------|----------|
| Gitignore | Append `.mem-engine/` (and config secrets patterns if needed) when missing |
| `pre-push` | Run `mem sync` so the local day-log is fresh |
| Push on sync failure | **Warn, do not block push** — memory must not trap shipping code |
| Privacy | `.mem-engine/` never pushed |

### 2.3 CLI: lens first, time second

```text
mem <lens> [window] [--narrate]
```

**Lenses (v1 catalog; grow later):**

| Lens | Shows |
|------|--------|
| `session` | Ordered story for the window: commits, commands, pulls/PRs/other activity, chat snippets folded into one readable log |
| `files` | Paths touched in the window |
| `commits` | Commit subjects, hashes, times |
| `commands` | Shell commands (start with `git` / `cargo`; grow the filter list later) |

**Windows:**

| Window | Meaning |
|--------|---------|
| `today` | Local midnight → now (default if omitted) |
| `yesterday` | Previous calendar day |
| `since` | First stored event for this project → now |
| `on YYYY-MM-DD` | That calendar day only — simple day log |

**Examples:**

```text
mem session
mem session yesterday
mem files on 2026-11-27
mem commits since
mem commands today
mem session today --narrate
```

**Plumbing commands:**

| Command | Role |
|---------|------|
| `mem init` | Project install: `.mem-engine/`, gitignore, pre-push hook |
| `mem sync` | Collect → SQLite events → rule facts (no LLM) |
| `mem why <n>` | Optional: evidence for a numbered fact (keep if useful alongside lenses) |

Hero UX is lenses + windows. Flat `events` / `resume` are demoted (aliases or removed once lenses cover them).

---

## 3. Data flow

```text
mem init
  → .mem-engine/ + gitignore + pre-push

mem sync  (also from pre-push)
  → collect: git log, shell history, transcripts, mrs, …
  → insert events into .mem-engine/db.sqlite
  → rules → facts (deterministic; no LLM)

mem <lens> <window>
  → resolve time range
  → query events (and git-derived file lists as needed)
  → format a clear terminal view

mem <lens> <window> --narrate
  → same query as above
  → if API configured: short narration of those rows only
  → else: clear message; still print the truth view
```

**Truth path never depends on AI.**

---

## 4. Session vs sharp lenses

- **`session`:** human story for the window — categories folded in (commits, commands, PRs/pulls, chat). This is the “what did I do beyond only editing files?” view.
- **`files` / `commits` / `commands`:** sharp, scannable lists — same window filter, one concern each.
- Precise event→section mapping lives in a small catalog in code; **grow the list later** without changing the CLI shape.

---

## 5. Presentation (CLI craft)

Goals for layout (implementation may iterate):

- One glance: which lens + which window is active.
- Sections with stable headings inside `session` (e.g. Commits / Commands / Activity / Chat).
- Timestamps and paths readable; avoid unstructured dumps.
- Empty windows say so plainly (“nothing recorded for 2026-11-27 — run sync?”).
- Tone: calm, precise, inviting reading — not chatbot chrome.

Optional `--narrate` output appears **after** the structured truth view, clearly labeled as narration.

---

## 6. Architecture (code units)

| Unit | Responsibility |
|------|----------------|
| `init` | Create `.mem-engine/`, gitignore patch, install pre-push |
| `db` | SQLite connect + schema (port from current SQL; drop Postgres requirement for product path) |
| `data/collect` + `data/git` | Unchanged role: fetch + parse into events |
| `refine/rules` | Event → fact rules only (no LLM module) |
| `cli/lenses` | Window resolution + per-lens queries + formatting |
| `narrate` (optional module) | API call over already-fetched rows; feature-gated by config |

Binary stays a library + `main` CLI dispatcher: `init | sync | <lens> | why`.  
Cargo package/binary name remains `mem-engine` for now; docs/examples may say `mem` as the short UX name (alias later).

---

## 7. Error handling

| Case | Behavior |
|------|----------|
| Not a git repo / no init | Tell user to run `mem init` from a repo root |
| Sync collect partial failure | Skip source with a note; store the rest |
| Pre-push sync fails | Print warning; exit 0 so push proceeds |
| `--narrate` without key | Print truth view + one-line how to configure |
| Unknown lens/window/date | Usage error with examples |

---

## 8. Testing

- Unit: window parsing (`today` / `yesterday` / `on YYYY-MM-DD` / `since`).
- Unit: lens formatters with fixture events (no DB).
- Integration: init creates dir + gitignore line; sync idempotent inserts; lens queries respect time bounds (temp sqlite).
- Hook: script invokes sync path; failure path returns success to git.

---

## 9. Out of scope (this design)

- Cloud sync / multi-device merge.
- Blocking pre-push on memory failure.
- AI as primary memory or fact extractor.
- Full always-on file watcher (v1 stays sync + hook driven).
- Replacing git itself.

---

## 10. Migration note

Current codebase uses Postgres + `sync` / `events` / `resume` / `why`. This design:

1. Switches store to per-project SQLite under `.mem-engine/`.
2. Reworks CLI to lens + window (+ `init`, keep `sync` / optional `why`).
3. Keeps collect + rules; leaves narrate as a later optional slice after the beautiful truth CLI works.
