-- Preferences apply only to the next assignment. Receipts retain the exact
-- policy inputs, versioned rates and ranking observed at admission.
CREATE TABLE route_preferences (
    project TEXT NOT NULL, task TEXT NOT NULL, settings TEXT NOT NULL CHECK(json_valid(settings)),
    pending INTEGER NOT NULL CHECK(pending>=0),
    PRIMARY KEY(project,task), FOREIGN KEY(project,task) REFERENCES tasks(project,id)
) STRICT;
ALTER TABLE routes ADD COLUMN decision TEXT CHECK(decision IS NULL OR json_valid(decision));
ALTER TABLE routes ADD COLUMN decisions INTEGER NOT NULL DEFAULT 0 CHECK(decisions>=0);
CREATE TRIGGER immutable_route BEFORE UPDATE ON routes
BEGIN SELECT RAISE(ABORT,'immutable route receipt'); END;

-- Freeze duration and interruption evidence even if the owner later cancels
-- a blocked task. Completion does not imply acceptance.
CREATE TABLE run_finishes (
    project TEXT NOT NULL, run TEXT NOT NULL, finished INTEGER NOT NULL,
    state TEXT NOT NULL, reason TEXT,
    PRIMARY KEY(project,run), FOREIGN KEY(project,run) REFERENCES runs(project,id)
) STRICT;
INSERT INTO run_finishes SELECT project,id,updated_at,state,stop_reason FROM runs
    WHERE state IN ('frozen','cancelled','failed','interrupted','exited');
CREATE TRIGGER record_finish AFTER UPDATE OF state ON runs
WHEN NEW.state IN ('frozen','cancelled','failed','interrupted','exited')
BEGIN
    INSERT INTO run_finishes VALUES(NEW.project,NEW.id,NEW.updated_at,NEW.state,NEW.stop_reason)
    ON CONFLICT(project,run) DO NOTHING;
END;

ALTER TABLE charges ADD COLUMN corrects TEXT;
ALTER TABLE charges ADD COLUMN original_time INTEGER;
CREATE UNIQUE INDEX one_correction ON charges(project,source,corrects) WHERE corrects IS NOT NULL;
CREATE TRIGGER immutable_charge BEFORE UPDATE ON charges
BEGIN SELECT RAISE(ABORT,'append a new correction'); END;
CREATE TRIGGER retain_charge BEFORE DELETE ON charges
BEGIN SELECT RAISE(ABORT,'append a new correction'); END;
