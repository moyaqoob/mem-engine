# Readable Memory CLI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship a per-project, SQLite-backed mem-engine CLI that shows lens-first, time-filtered views of real work (session/files/commits/commands), with init/gitignore/pre-push, and optional `--narrate` later — no AI in the default path.

**Architecture:** Keep collect → events → rules. Replace Postgres with `.mem-engine/db.sqlite` in each repo. Add `init` (dir + gitignore + pre-push). Replace hero commands with `mem-engine <lens> [window]`. Format views for reading. Narrate is a follow-on module after truth CLI works.

**Tech Stack:** Rust 2024, sqlx (sqlite), tokio, chrono, serde/serde_json, dotenvy optional for narrate keys only.

**Spec:** `docs/superpowers/specs/2026-11-28-readable-memory-cli-design.md`

## Global Constraints

- Default path never calls an LLM/API; `--narrate` is optional and post-processes already selected rows.
- Store is per-repo SQLite at `.mem-engine/db.sqlite`; do not require Postgres for the product path.
- Pre-push must run sync and **warn on failure without blocking push** (hook exits 0 after warning).
- Always ensure `.gitignore` contains `.mem-engine/`.
- Binary name remains `mem-engine`; UX may say `mem`.
- Lenses: `session`, `files`, `commits`, `commands`. Windows: `today` (default), `yesterday`, `since`, `on YYYY-MM-DD`.
- Grow command/activity catalogs later; keep CLI shape stable.

## File map

| File | Responsibility |
|------|----------------|
| `src/db/database.rs` | Open/create `.mem-engine/db.sqlite`, apply schema |
| `src/db/schema.sql` | SQLite-compatible events/facts/fact_events (drop unused commits tables or keep inert) |
| `src/db/store.rs` | Insert/query events & facts; add time-range queries |
| `src/init.rs` (new) | `.mem-engine/`, gitignore, pre-push hook install |
| `src/timewin.rs` (new) | Parse/resolve windows → `(start_ts, end_ts)` |
| `src/view/` (new) | Lens queries + terminal formatting |
| `src/cli.rs` | Dispatch sync + lenses; demote old events/resume |
| `src/main.rs` | Arg parse for new surface |
| `src/data/*`, `src/refine/rules.rs` | Keep; point sync at sqlite pool |
| `tests/timewin.rs`, `tests/view_format.rs`, `tests/init_gitignore.rs` | Coverage |

---

### Task 1: SQLite database bootstrap

**Files:**
- Modify: `Cargo.toml` (sqlx features: add `sqlite`, can keep or drop `postgres`)
- Modify: `src/db/schema.sql`
- Modify: `src/db/database.rs`
- Modify: `src/db/store.rs` (md5 → sqlite-friendly hash if needed)
- Test: `tests/db_sqlite.rs`

**Interfaces:**
- Produces: `pub async fn connect(path: &Path) -> Result<SqlitePool, sqlx::Error>`
- Produces: schema creates `events`, `facts`, `fact_events` on SQLite

- [x] **Step 1: Write failing test** that opens a temp sqlite file and creates schema

```rust
#[tokio::test]
async fn connect_creates_events_table() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("db.sqlite");
    let pool = mem_engine::db::database::connect(&db).await.unwrap();
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE name='events'")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(n, 1);
}
```

- [x] **Step 2: Add `tempfile` dev-dependency; run test — expect fail (Postgres connect or missing sqlite)**

Run: `cargo test --test db_sqlite -- connect_creates_events_table`

- [x] **Step 3: Implement SQLite `connect` + schema**

`database.rs` should:
1. `std::fs::create_dir_all` on parent of `path`
2. `SqlitePoolOptions::connect` with `sqlite:PATH?mode=rwc`
3. `sqlx::raw_sql(include_str!("schema.sql")).execute(&pool)`

Adapt `schema.sql` for SQLite: `INTEGER PRIMARY KEY AUTOINCREMENT` instead of `BIGSERIAL`; keep `events(project, source, ts, body, hash UNIQUE, refined)`.

Replace Postgres `md5(...)` insert with app-side hash (e.g. `format!(...)` + `std::collections` or simple hex of default hasher) bound as `hash` text so inserts stay portable.

- [x] **Step 4: Run test — PASS**

- [x] **Step 5: Commit** (`4f8076c`)

```bash
git add Cargo.toml src/db/database.rs src/db/schema.sql src/db/store.rs tests/db_sqlite.rs
git commit -m "feat(db): per-project SQLite bootstrap for mem-engine"
```

---

### Task 2: Time windows

**Files:**
- Create: `src/timewin.rs`
- Modify: `src/lib.rs` (`pub mod timewin`)
- Test: `tests/timewin.rs`

**Interfaces:**
- Produces: `pub enum Window { Today, Yesterday, Since, On { y: i32, m: u32, d: u32 } }`
- Produces: `pub fn parse_window(args: &[&str]) -> Result<(Window, &[String]), String>`
- Produces: `pub fn resolve(window: &Window, now: DateTime<Local>, earliest_ts: Option<i64>) -> (i64, i64)`
  - half-open or closed range documented: `[start, end)` in unix seconds local calendar

- [x] **Step 1: Failing tests**

```rust
#[test]
fn parses_on_date() {
    let w = mem_engine::timewin::parse_one("on", Some("2026-11-27")).unwrap();
    assert!(matches!(w, mem_engine::timewin::Window::On { y: 2026, m: 11, d: 27 }));
}

#[test]
fn today_range_is_local_midnight_to_now() {
    // fix `now` with a known Local datetime; assert start == that day's midnight unix
}
```

- [x] **Step 2: Run — FAIL**

- [x] **Step 3: Implement `timewin.rs` with chrono Local**

- [x] **Step 4: PASS**

- [x] **Step 5: Commit** `7d00348` `feat: parse and resolve lens time windows`

---

### Task 3: `mem init` — folder, gitignore, pre-push

**Files:**
- Create: `src/init.rs`
- Modify: `src/lib.rs`, `src/main.rs`, `src/cli.rs`
- Test: `tests/init_gitignore.rs`

**Interfaces:**
- Produces: `pub fn init_project(repo_root: &Path) -> Result<(), String>`
  - creates `repo_root/.mem-engine/`
  - ensures `.gitignore` contains a line `.mem-engine/`
  - writes `.git/hooks/pre-push` (or appends) that runs `mem-engine sync` and on failure prints warning then `exit 0`

Hook body (concept):

```sh
#!/bin/sh
if command -v mem-engine >/dev/null 2>&1; then
  mem-engine sync || echo "mem-engine: sync failed (push continues)" >&2
fi
exit 0
```

- [ ] **Step 1: Test** temp dir with fake `.git`; after `init_project`, assert `.mem-engine` exists and `.gitignore` contains `.mem-engine/`

- [ ] **Step 2: FAIL → implement → PASS**

- [ ] **Step 3: Wire `mem-engine init` in `main.rs`**

- [ ] **Step 4: Commit** `feat: mem init creates local store, gitignore, pre-push`

---

### Task 4: Sync against local SQLite

**Files:**
- Modify: `src/cli.rs` (`sync`)
- Modify: `src/main.rs` (resolve db path: `repo/.mem-engine/db.sqlite`; require init or auto-create dir)
- Modify: `tests/store.rs` to use temp sqlite instead of `DATABASE_URL` postgres

**Interfaces:**
- Consumes: `database::connect`, collect/git, `rules::run_rules`
- Sync signature stays `sync(pool, project)` but pool is `SqlitePool`

- [ ] **Step 1: Update store tests for sqlite**
- [ ] **Step 2: Point sync at `.mem-engine/db.sqlite` relative to cwd repo root**
- [ ] **Step 3: Remove hard dependency on `.env` DATABASE_URL for default path**
- [ ] **Step 4: `cargo test` store + rules paths green**
- [ ] **Step 5: Commit** `feat: sync writes to per-project sqlite`

---

### Task 5: Lens queries + formatting (truth CLI)

**Files:**
- Create: `src/view/mod.rs`, `src/view/format.rs`, `src/view/query.rs`
- Modify: `src/db/store.rs` — `events_between(pool, project, start, end) -> Vec<Event>`
- Modify: `src/cli.rs`, `src/main.rs`
- Test: `tests/view_format.rs`

**Interfaces:**
- Produces: `pub async fn show(pool, project, lens: Lens, window: Window) -> Result<(), String>`
- `Lens { Session, Files, Commits, Commands }`
- Session printer groups by source kind with headings; files/commits/commands are tight lists
- Empty: `nothing recorded for <window> — try: mem-engine sync`

- [ ] **Step 1: Unit-test formatters with fixture `Event` slices (no DB)**
- [ ] **Step 2: Implement formatters**
- [ ] **Step 3: Implement `events_between` + lens filters** (`git:commit`, `shell:cmd`, `mr`, paths from commit bodies / future file events)
- [ ] **Step 4: Wire argv:** `session|files|commits|commands` + optional window tokens + reject unknown
- [ ] **Step 5: Manual** `cargo run -- sync` then `cargo run -- session today`
- [ ] **Step 6: Commit** `feat: lens-first CLI views with time windows`

---

### Task 6: Demote old UX; usage string

**Files:**
- Modify: `src/main.rs`, `src/cli.rs`
- Modify: `README.md` only if already documenting commands (keep minimal)

- [ ] Remove hero reliance on `events` / `resume` (keep as hidden aliases mapping to `session today` if desired, or delete)
- [ ] Usage:

```text
mem-engine init | sync | session|files|commits|commands [today|yesterday|since|on YYYY-MM-DD] | why <n>
```

- [ ] Commit `docs: align CLI usage with readable memory design`

---

### Task 7 (optional follow-on): `--narrate`

**Files:**
- Create: `src/narrate.rs`
- Modify: `src/view` / `cli` to accept `--narrate` after printing truth view
- Config: `.mem-engine/config.toml` or env `MEM_ENGINE_API_KEY`

- [ ] Only send the already-filtered event text to the API
- [ ] No key → print truth view + one line on configuring key
- [ ] Commit `feat: optional --narrate over selected events`

Do **not** start Task 7 until Tasks 1–6 feel good in daily use.

---

## Spec coverage check

| Spec item | Task |
|-----------|------|
| Philosophy / no AI default | 5–6, 7 optional |
| Lens + window CLI | 2, 5, 6 |
| `on YYYY-MM-DD` day log | 2, 5 |
| SQLite `.mem-engine/` | 1, 3, 4 |
| Gitignore + pre-push warn-not-block | 3 |
| sync collect + rules | 4 |
| `--narrate` optional | 7 |
| Demote events/resume | 6 |

## Plan self-review

- No TBD steps left in Tasks 1–6.
- Postgres removal is explicit in Tasks 1 and 4.
- Hook non-blocking behavior specified in Task 3.
