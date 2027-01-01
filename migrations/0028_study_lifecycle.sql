-- Study lifecycle state overrides (`draft` / `live` / `paused` / `archived`)
-- and an append-only transition audit log.
--
-- Study definitions and pre-registered sampling rules remain compiled in
-- `src/studies.rs` so they travel with git; operational visibility and
-- participation gating live here so admins can stage drafts on the live site,
-- promote or archive them, and pause or archive live studies without redeploying.

CREATE TABLE IF NOT EXISTS study_states (
    study_id      TEXT PRIMARY KEY,
    status        TEXT NOT NULL CHECK (status IN ('draft', 'live', 'paused', 'archived')),
    updated_at    TEXT NOT NULL,     -- YYYY-MM-DD (UTC)
    updated_at_ms INTEGER NOT NULL,  -- epoch ms
    updated_by    TEXT               -- admin email or 'token'
);

CREATE TABLE IF NOT EXISTS study_state_events (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    study_id      TEXT NOT NULL,
    from_status   TEXT NOT NULL,
    to_status     TEXT NOT NULL,
    changed_at_ms INTEGER NOT NULL,
    changed_by    TEXT,
    note          TEXT
);

CREATE INDEX IF NOT EXISTS idx_study_state_events_study
    ON study_state_events (study_id, changed_at_ms DESC);
