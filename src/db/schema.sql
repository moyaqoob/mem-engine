-- One row per git commit we remember.
CREATE TABLE IF NOT EXISTS commits (
    hash TEXT PRIMARY KEY,
    repo TEXT NOT NULL,
    author TEXT,
    timestamp INTEGER,
    message TEXT
);

-- Which files changed in that commit (not full file contents).
CREATE TABLE IF NOT EXISTS file_changes (
    commit_hash TEXT NOT NULL REFERENCES commits(hash),
    path TEXT NOT NULL,
    insertions INTEGER,
    deletions INTEGER,
    PRIMARY KEY (commit_hash, path)
);

-- Raw, append-only record of everything that happened in a project.
CREATE TABLE IF NOT EXISTS events (
    id BIGSERIAL PRIMARY KEY,
    project TEXT NOT NULL,
    source TEXT NOT NULL,
    ts BIGINT NOT NULL,
    body TEXT NOT NULL,
    hash TEXT NOT NULL UNIQUE,
    refined BOOLEAN NOT NULL DEFAULT false
);

-- Refined statements, each linked to the events it came from.
CREATE TABLE IF NOT EXISTS facts (
    id BIGSERIAL PRIMARY KEY,
    project TEXT NOT NULL,
    kind TEXT NOT NULL,
    text TEXT NOT NULL,
    ts BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS fact_events (
    fact_id BIGINT NOT NULL REFERENCES facts(id),
    event_id BIGINT NOT NULL REFERENCES events(id),
    PRIMARY KEY (fact_id, event_id)
);
