# Memory Engine Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `mem sync | resume | why <n>`: per-project memory with raw events, refined facts linked to events, and a current state.

**Architecture:** Collectors turn each source into `NewEvent`s inserted idempotently into Postgres. A rules pass derives facts from git/shell events; an LLM pass (`claude -p`) derives facts from transcript events once and stores them. `resume` prints the facts, `why` prints the raw events behind one fact.

**Tech Stack:** Rust 2024, sqlx 0.9 (postgres), tokio, serde/serde_json (add), `git`, `gh`, `claude` CLIs via `std::process::Command`.

**Spec:** `docs/superpowers/specs/2026-11-21-memory-engine-design.md`

## Global Constraints

- Project key = canonical absolute path of the repo directory (`std::fs::canonicalize(".")` as string).
- `events` is append-only: never UPDATE body, never DELETE.
- `events.hash` is UNIQUE; running `sync` twice must not duplicate rows.
- Facts must cite existing event ids; LLM output citing an unknown id is rejected whole.
- LLM transport is the `claude -p` subprocess (no API key, no HTTP client).
- Refined events are marked (`refined = true`) and never re-sent.
- Reuse `src/data/git.rs` functions and `src/db/database.rs::connect`.
- Tests that touch Postgres use `DATABASE_URL` from `.env` and a unique project name per test.

## Review Focus

- Empty or missing shell history file: `sync` succeeds with 0 events.
- Malformed/truncated JSONL line in a transcript: skipped, the rest still ingested.
- `claude -p` returns non-JSON or fails: events stay unrefined, `sync` prints a note and does not error.
- LLM cites an event id not in the batch: batch rejected, nothing stored.
- `sync` run twice: identical row counts.
- `mem why 999` / `mem why abc`: clear message, no panic.
- `gh` not installed or not a GitHub repo: MR source skipped with a note.
- Windows paths and CRLF in history/transcripts: parsed correctly.

---

### Task 1: Schema and event store

**Files:**
- Modify: `src/db/schema.sql`, `Cargo.toml` (add `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`), `src/db/mod.rs` (`pub mod store;`)
- Create: `src/db/store.rs` (tests in a `#[cfg(test)]` module)

**Interfaces:**
- Produces:
  - `pub struct NewEvent { pub source: String, pub ts: i64, pub body: String }`
  - `pub struct Event { pub id: i64, pub source: String, pub ts: i64, pub body: String }`
  - `pub async fn insert_events(pool: &PgPool, project: &str, evs: &[NewEvent]) -> Result<u64, sqlx::Error>` returns rows actually inserted. Hash is Postgres `md5(project||'|'||source||'|'||ts||'|'||body)`, `ON CONFLICT (hash) DO NOTHING`.
  - `pub async fn unrefined(pool: &PgPool, project: &str, source_prefix: &str) -> Result<Vec<Event>, sqlx::Error>`
  - `pub async fn mark_refined(pool: &PgPool, ids: &[i64]) -> Result<(), sqlx::Error>`

Schema to add: `events(id BIGSERIAL PK, project TEXT, source TEXT, ts BIGINT, body TEXT, hash TEXT UNIQUE, refined BOOL DEFAULT false)`, `facts(id BIGSERIAL PK, project TEXT, kind TEXT, text TEXT, ts BIGINT)`, `fact_events(fact_id, event_id, PK on both)`. (The spec's `state` table is deferred: `resume` reads facts directly; see Plan Notes.)

- [ ] **Step 1: Failing test** `insert_is_idempotent`: insert the same 2 events twice under a unique project; first call returns 2, second returns 0.
- [ ] **Step 2:** `cargo test insert_is_idempotent` → FAIL (not defined).
- [ ] **Step 3:** Implement schema and the functions above.
- [ ] **Step 4:** `cargo test insert_is_idempotent` → PASS.
- [ ] **Step 5:** Commit `feat: events schema and idempotent store`.

### Task 2: Git and shell collectors

**Files:**
- Create: `src/data/collect.rs` (tests inline); modify `src/data/mod.rs`

**Interfaces:**
- Consumes: `NewEvent` (Task 1), `data::git::log`
- Produces:
  - `pub fn parse_git_log(raw: &str) -> Vec<NewEvent>`: lines are `hash|iso-date|subject`; source `"git:commit"`; ts = unix seconds of the date; body = the original line. Blank/malformed lines skipped.
  - `pub fn parse_shell_history(raw: &str) -> Vec<NewEvent>`: one event per non-empty line (strip `\r`); source `"shell:cmd"`; ts = 0 (history has no time; order by id).
  - `pub fn shell_history_path() -> Option<PathBuf>`: PowerShell PSReadLine `ConsoleHost_history.txt` under `%APPDATA%\Microsoft\Windows\PowerShell\PSReadLine\`.

- [ ] **Step 1: Failing tests:** `git_log_parses_two_lines`, `git_log_skips_blank`, `shell_history_handles_crlf_and_empty` (`""` → 0 events; `"a\r\nb\r\n"` → bodies `a`, `b`).
- [ ] **Step 2:** run → FAIL. **Step 3:** implement. **Step 4:** run → PASS.
- [ ] **Step 5:** Commit `feat: git and shell collectors`.

### Task 3: Claude Code transcript and MR collectors

**Files:**
- Modify: `src/data/collect.rs`

**Interfaces:**
- Produces:
  - `pub fn parse_transcript(jsonl: &str) -> Vec<NewEvent>`: parse each line with serde_json; keep entries whose `type` is `user` or `assistant` and extract their text content; source `"claude:user"` / `"claude:assistant"`; ts from the entry's `timestamp` (RFC3339 → unix secs, 0 if absent). Unparseable lines are skipped.
  - `pub fn transcript_dir(project: &str) -> PathBuf`: `~/.claude/projects/<slug>` where slug = project path with `:`, `\`, `/` replaced by `-`. Verify against the real directory on this machine.
  - `pub fn collect_mrs() -> Vec<NewEvent>`: runs `gh pr list --state all --json number,title,state,updatedAt`; source `"mr"`; returns an empty Vec (with an `eprintln!` note) if `gh` is missing or fails.

- [ ] **Step 1: Failing tests:** `transcript_skips_malformed_line` (one good + one truncated line → 1 event), `transcript_extracts_user_text`.
- [ ] **Step 2:** FAIL. **Step 3:** implement; read one real `.jsonl` first to confirm field names. **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat: transcript and MR collectors`.

### Task 4: Rule-based facts

**Files:**
- Create: `src/refine/mod.rs`, `src/refine/rules.rs`; add `mod refine;` in `src/main.rs`
- Modify: `src/db/store.rs` (add `insert_fact`)

**Interfaces:**
- Consumes: `Event`, `unrefined`, `mark_refined`
- Produces:
  - `pub async fn insert_fact(pool: &PgPool, project: &str, kind: &str, text: &str, ts: i64, event_ids: &[i64]) -> Result<i64, sqlx::Error>`
  - `pub fn rule_facts(evs: &[Event]) -> Vec<(String, String, Vec<i64>)>` as (kind, text, cited ids): each `git:commit` event → kind `"commit"`, text = subject; each `shell:cmd` event starting with `cargo ` or `git ` → kind `"command"`.
  - `pub async fn run_rules(pool: &PgPool, project: &str) -> Result<usize, sqlx::Error>`: applies to unrefined `git:` and `shell:` events, marks them refined, returns facts created.

- [ ] **Step 1: Failing tests:** `commit_event_becomes_commit_fact` (pure `rule_facts`), `run_rules_is_repeatable` (second call returns 0).
- [ ] **Steps 2–4:** FAIL → implement → PASS. **Step 5:** Commit `feat: rule-based facts`.

### Task 5: LLM refinement via `claude -p`

**Files:**
- Create: `src/refine/llm.rs` (tests inline)

**Interfaces:**
- Consumes: `Event`, `insert_fact`, `mark_refined`
- Produces:
  - `pub fn build_prompt(evs: &[Event]) -> String`: lists events as `[id] source: body`; instructs the model to reply with only JSON `[{"kind":"task|decision|failure|question","text":"...","events":[ids]}]`.
  - `pub struct ParsedFact { pub kind: String, pub text: String, pub events: Vec<i64> }`
  - `pub fn parse_facts(reply: &str, allowed: &[i64]) -> Result<Vec<ParsedFact>, String>`: Err if not JSON or any cited id is not in `allowed` (whole batch rejected). Tolerates a fenced json block.
  - `pub async fn run_llm(pool: &PgPool, project: &str) -> Result<usize, String>`: batches of ≤40 unrefined `claude:` events; runs `claude -p <prompt>` with `Command`; parses; inserts facts; marks the batch refined only on success.

- [ ] **Step 1: Failing tests:** `rejects_unknown_event_id`, `rejects_non_json`, `accepts_fenced_json`.
- [ ] **Steps 2–4:** FAIL → implement → PASS (tests never call the real `claude`).
- [ ] **Step 5:** Commit `feat: llm refinement`.

### Task 6: sync, resume, why, CLI

**Files:**
- Create: `src/cli.rs`; modify `src/main.rs` (replace the demo prints; dispatch on `std::env::args()`: `sync`, `resume`, `why <n>`)
- Modify: `src/db/store.rs` (add `facts_for(project)`, `events_for_fact(fact_id)`)

**Interfaces:**
- Produces:
  - `pub async fn sync(pool: &PgPool, project: &str)`: collect all sources → `insert_events` → `run_rules` → `run_llm`; prints counts; an LLM failure prints a note and does not fail.
  - `pub async fn resume(pool: &PgPool, project: &str)`: prints facts grouped by kind, numbered `1..n` by position in the printed list.
  - `pub async fn why(pool: &PgPool, project: &str, n: &str) -> Result<String, String>`: parses `n`; returns the raw event bodies behind that fact; Err with a clear message for a non-number or out-of-range number.

- [ ] **Step 1: Failing tests:** `why_rejects_non_number`, `why_out_of_range_message`.
- [ ] **Steps 2–4:** FAIL → implement → PASS.
- [ ] **Step 5:** Manual check: `cargo run -- sync` twice (row counts equal), `cargo run -- resume`, `cargo run -- why 1`.
- [ ] **Step 6:** Commit `feat: sync, resume, why commands`.

## Plan Notes

- **Deviation from spec:** the spec lists a `state` table. I left it out of v1 because `resume` can read facts directly; add it only if resume needs a computed "next step". Say so if you want it back.
- Shell output is not captured (commands only), as the spec states.
