-- NULL metadata keeps older decision records outside the reviewed memory index.
ALTER TABLE fact_revisions ADD COLUMN metadata TEXT CHECK(metadata IS NULL OR json_valid(metadata));
ALTER TABLE fact_revisions ADD COLUMN reviewer TEXT;
ALTER TABLE fact_revisions ADD COLUMN expires_at INTEGER;
ALTER TABLE fact_revisions ADD COLUMN forgotten INTEGER NOT NULL DEFAULT 0 CHECK(forgotten IN (0,1));
CREATE INDEX memory_expiry ON fact_revisions(project,expires_at) WHERE status IN ('approved','proposed');
DROP TRIGGER immutable_decision;
CREATE TRIGGER immutable_decision BEFORE UPDATE OF project,fact,revision,predecessor,source,policy_digest,actor,created_at,metadata,expires_at
ON fact_revisions BEGIN SELECT RAISE(ABORT,'immutable decision revision'); END;
CREATE TRIGGER redact_only BEFORE UPDATE OF content,forgotten ON fact_revisions
WHEN OLD.metadata IS NULL OR OLD.forgotten=1 OR NEW.forgotten!=1 OR NEW.content!='' OR NEW.status!='expired'
BEGIN SELECT RAISE(ABORT,'immutable decision content'); END;

ALTER TABLE runs ADD COLUMN memory_stale INTEGER NOT NULL DEFAULT 0 CHECK(memory_stale IN (0,1));
ALTER TABLE runs ADD COLUMN memory_version INTEGER NOT NULL DEFAULT 0;
CREATE TABLE briefing_pages (
    project TEXT NOT NULL, run TEXT NOT NULL, page INTEGER NOT NULL, digest TEXT NOT NULL,
    acknowledged INTEGER NOT NULL CHECK(acknowledged IN (0,1)),
    PRIMARY KEY(project,run,page), FOREIGN KEY(project,run) REFERENCES runs(project,id)
) STRICT;
CREATE TABLE context_history (
    project TEXT NOT NULL, run TEXT NOT NULL, version INTEGER NOT NULL,
    fact TEXT NOT NULL, revision INTEGER NOT NULL, page INTEGER NOT NULL, digest TEXT NOT NULL,
    PRIMARY KEY(project,run,version,fact),
    FOREIGN KEY(project,run) REFERENCES runs(project,id),
    FOREIGN KEY(project,fact,revision) REFERENCES fact_revisions(project,fact,revision)
) STRICT;
CREATE TRIGGER no_stale_evidence BEFORE UPDATE OF state ON candidates
WHEN NEW.state IN ('eligible','approved','promoted') AND (OLD.state='stale' OR EXISTS (
    SELECT 1 FROM candidate_runs c JOIN runs r ON c.project=r.project AND c.run=r.id
    WHERE c.project=NEW.project AND c.candidate=NEW.id AND (r.memory_stale=1 OR EXISTS(
        SELECT 1 FROM briefing_pages b WHERE b.project=r.project AND b.run=r.id AND b.acknowledged=0
    ) OR EXISTS(
        SELECT 1 FROM run_context u JOIN fact_revisions f ON f.project=u.project AND f.fact=u.fact AND f.revision=u.revision
        WHERE u.project=r.project AND u.run=r.id AND (f.status!='approved' OR f.expires_at<=unixepoch())
    ))
)) BEGIN SELECT RAISE(ABORT,'stale memory evidence'); END;
