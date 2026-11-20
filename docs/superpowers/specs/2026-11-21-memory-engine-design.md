# mem-engine: per-project memory — design

## Intent
Forgetting what I was working on between sessions. Come back next day and get the
*exact* state I left (not a summary), and be able to drill from any abstraction
down to the raw input, including accidental/typo input.

## Goals
- Capture everything done in a project: Claude Code sessions, shell commands, git
  commits/status, merge requests, chats.
- Three layers, each drillable to the one below:
  1. **events** — raw, append-only, never edited or deleted.
  2. **facts** — structured (task, decision, failure, file, open question), each
     linked to the event ids it came from.
  3. **state** — current picture: working on, blocked, next step.
- Deterministic reads: asking twice returns the same answer (facts stored once).
- Commands v1: `mem sync`, `mem resume`, `mem why <n>`.

## Non-goals
- Free-text "ask" command (later).
- Multi-project dashboard, cloud sync, UI.
- Real-time capture on every keystroke.

## Anti-goals
- A prose summary that can't be traced back to raw events.
- Refined data that changes between runs.
- Losing raw input because it looked like a mistake.

## Constraints
- Rust, Postgres via sqlx (already in repo). Per project, keyed by repo directory.
- Existing code: `src/data/git.rs` (git current/status/log), `src/db/` (connect + schema.sql).

## Approaches considered
- Refinement A (Claude only): best quality, API cost, run-to-run variance.
- Refinement B (rules only): free/deterministic, can't understand chat.
- **Refinement C (chosen): rules for git/commands/files; Claude refines chat and
  transcripts once, result stored.**
- LLM transport: API key (predictable, structured) vs **`claude -p` subprocess
  (chosen by user: uses existing login, matches how git.rs shells out)**.

## Decisions (user's)
- Option C refinement. `claude -p` as the LLM transport.
- Drill-down from state -> facts -> events.

## Decisions (my calls, correct me)
- Raw events live in the existing Postgres. Tables: `events(id, project, source,
  ts, body, hash UNIQUE)`, `facts(id, project, kind, text, ts)`,
  `fact_events(fact_id, event_id)`, `state(project, key, value, updated)`.
  `events.hash` makes `sync` idempotent.
- Sources v1: Claude Code transcripts (`~/.claude/projects/<slug>/*.jsonl`), git
  (existing code), shell history file, MRs via `gh`.
- Only unrefined events are sent to the LLM; a `refined` marker prevents repeats.
- Ask the LLM for JSON facts citing event ids; reject output that cites unknown ids.

## Open for the builder
- Shell **output** is not in history files; v1 stores commands only
  (shortcut: upgrade by wrapping the shell later).
- "Chats" source is undefined beyond Claude Code transcripts; not built until named.
- How `claude -p` is billed on the user's plan is unverified; measure before relying on it.
- Model/prompt wording and batching size for refinement.
