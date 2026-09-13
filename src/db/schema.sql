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
