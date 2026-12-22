-- A project has one approved fixture plan. Proposed revisions remain immutable.
ALTER TABLE plans ADD COLUMN definition TEXT CHECK(json_valid(definition));
ALTER TABLE plans ADD COLUMN paused INTEGER NOT NULL DEFAULT 0 CHECK(paused IN (0,1));
ALTER TABLE plans ADD COLUMN started INTEGER;
ALTER TABLE runs ADD COLUMN stop_reason TEXT;
ALTER TABLE runs ADD COLUMN last_beat INTEGER;
ALTER TABLE messages ADD COLUMN delivered_at INTEGER;
ALTER TABLE messages ADD COLUMN target_run TEXT;
CREATE UNIQUE INDEX one_fixture_plan ON plans(project) WHERE approval_digest IS NOT NULL AND definition IS NOT NULL;
CREATE TABLE child_requests(
    project TEXT NOT NULL, id TEXT NOT NULL, parent TEXT NOT NULL, proposal TEXT NOT NULL CHECK(json_valid(proposal)),
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','approved','cancelled')),
    PRIMARY KEY(project,id), FOREIGN KEY(project,parent) REFERENCES runs(project,id)
) STRICT;
CREATE TABLE run_reports(
    project TEXT NOT NULL, run TEXT NOT NULL, summary TEXT NOT NULL, evidence TEXT NOT NULL CHECK(json_valid(evidence)),
    PRIMARY KEY(project,run), FOREIGN KEY(project,run) REFERENCES runs(project,id)
) STRICT;
