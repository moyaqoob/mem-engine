-- Raw, append-only record of everything that happened in a project.
CREATE TABLE IF NOT EXISTS events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project TEXT NOT NULL,
    source TEXT NOT NULL,
    ts INTEGER NOT NULL,
    body TEXT NOT NULL,
    hash TEXT NOT NULL UNIQUE,
    refined INTEGER NOT NULL DEFAULT 0
);

-- Refined statements, each linked to the events it came from.
CREATE TABLE IF NOT EXISTS facts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project TEXT NOT NULL,
    kind TEXT NOT NULL,
    text TEXT NOT NULL,
    ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS fact_events (
    fact_id INTEGER NOT NULL REFERENCES facts(id),
    event_id INTEGER NOT NULL REFERENCES events(id),
    PRIMARY KEY (fact_id, event_id)
);
