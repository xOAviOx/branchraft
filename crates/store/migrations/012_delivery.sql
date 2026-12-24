ALTER TABLE checks ADD COLUMN context_version INTEGER;

-- Immutable proof inputs and receipts. Git effects are journalled separately.
CREATE TABLE delivery_targets (
 project TEXT PRIMARY KEY REFERENCES projects(id), baseline TEXT NOT NULL,
 state TEXT NOT NULL DEFAULT 'initializing' CHECK(state IN ('initializing','owned'))
) STRICT;
CREATE TABLE delivery_proofs (
 project TEXT NOT NULL, candidate TEXT NOT NULL, payload TEXT NOT NULL CHECK(json_valid(payload)),
 context_digest TEXT NOT NULL, inputs TEXT NOT NULL CHECK(json_valid(inputs)),
 created_at INTEGER NOT NULL DEFAULT(unixepoch()),
 PRIMARY KEY(project,candidate),
 FOREIGN KEY(project,candidate) REFERENCES candidates(project,id)
) STRICT;
CREATE TRIGGER keep_delivery_proof BEFORE UPDATE ON delivery_proofs
BEGIN SELECT RAISE(ABORT,'immutable delivery evidence'); END;
CREATE TABLE delivery_operations (
 project TEXT NOT NULL REFERENCES projects(id), op_key TEXT NOT NULL,
 digest TEXT NOT NULL, response TEXT NOT NULL CHECK(json_valid(response)),
 PRIMARY KEY(project,op_key)
) STRICT;
CREATE TABLE promotions (
 project TEXT NOT NULL, candidate TEXT NOT NULL, expected TEXT NOT NULL, proposed TEXT NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('pending','complete','held')),
 PRIMARY KEY(project,candidate),
 FOREIGN KEY(project,candidate) REFERENCES candidates(project,id)
) STRICT;
CREATE TABLE delivery_settings (
 project TEXT PRIMARY KEY REFERENCES projects(id),
 automation INTEGER NOT NULL DEFAULT 0 CHECK(automation IN (0,1)),
 repairs INTEGER NOT NULL DEFAULT 0 CHECK(repairs>=0),
 last_tree TEXT
) STRICT;
CREATE TABLE candidate_context (
 project TEXT NOT NULL, candidate TEXT NOT NULL, run TEXT NOT NULL, version INTEGER NOT NULL,
 PRIMARY KEY(project,candidate,run),
 FOREIGN KEY(project,candidate) REFERENCES candidates(project,id),
 FOREIGN KEY(project,run) REFERENCES runs(project,id)
) STRICT;
DROP TRIGGER no_stale_evidence;
CREATE TRIGGER no_stale_evidence BEFORE UPDATE OF state ON candidates
WHEN NEW.state IN ('eligible','approved','promoted')
AND NOT (NEW.state='promoted' AND EXISTS(
 SELECT 1 FROM promotions p WHERE p.project=NEW.project AND p.candidate=NEW.id
  AND p.state='complete' AND p.proposed=NEW.candidate_oid AND p.expected=NEW.head_oid
))
AND (
 OLD.state='stale' OR EXISTS (
  SELECT 1 FROM candidate_runs c JOIN runs r ON r.project=c.project AND r.id=c.run
  WHERE c.project=NEW.project AND c.candidate=NEW.id AND NOT EXISTS(
   SELECT 1 FROM candidate_context v WHERE v.project=c.project AND v.candidate=c.candidate
    AND v.run=c.run AND v.version=r.memory_version
  )
 ))
BEGIN SELECT RAISE(ABORT,'stale candidate context'); END;
