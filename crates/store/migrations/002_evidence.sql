-- Metadata for future consumers. Bodies are private cache files, never inline in the journal.
CREATE TABLE artifacts (
    project TEXT NOT NULL REFERENCES projects(id), id TEXT NOT NULL, owner TEXT NOT NULL,
    path TEXT NOT NULL UNIQUE, digest BLOB NOT NULL CHECK(length(digest)=32),
    size INTEGER NOT NULL CHECK(size>=0), protected INTEGER NOT NULL CHECK(protected IN (0,1)),
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), expires_at INTEGER NOT NULL,
    deleting INTEGER NOT NULL DEFAULT 0 CHECK(deleting IN (0,1)), PRIMARY KEY(project,id)
) STRICT;
CREATE INDEX artifacts_expiring ON artifacts(project,expires_at);
CREATE TABLE messages (
    project TEXT NOT NULL, id TEXT NOT NULL, sender TEXT NOT NULL, recipient TEXT NOT NULL,
    run TEXT NOT NULL, summary TEXT NOT NULL, body TEXT, client_id TEXT NOT NULL, sequence INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), received_at INTEGER, expires_at INTEGER NOT NULL,
    PRIMARY KEY(project,id), UNIQUE(project,sender,client_id), UNIQUE(project,recipient,sequence),
    FOREIGN KEY(project,sender) REFERENCES agents(project,id), FOREIGN KEY(project,recipient) REFERENCES agents(project,id),
    FOREIGN KEY(project,run) REFERENCES runs(project,id), FOREIGN KEY(project,body) REFERENCES artifacts(project,id)
) STRICT;
CREATE TABLE routes (
    project TEXT NOT NULL, run TEXT NOT NULL, policy_version TEXT NOT NULL, eligible TEXT NOT NULL,
    scores TEXT NOT NULL, exclusions TEXT NOT NULL, created_at INTEGER NOT NULL DEFAULT(unixepoch()),
    PRIMARY KEY(project,run), FOREIGN KEY(project,run) REFERENCES runs(project,id)
) STRICT;
CREATE TABLE usage_events (
    project TEXT NOT NULL, run TEXT NOT NULL, source TEXT NOT NULL, event_key TEXT NOT NULL,
    input_tokens INTEGER CHECK(input_tokens>=0), output_tokens INTEGER CHECK(output_tokens>=0),
    cached_tokens INTEGER CHECK(cached_tokens>=0), basis TEXT NOT NULL CHECK(basis IN ('delta','cumulative')),
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,run,source,event_key),
    FOREIGN KEY(project,run) REFERENCES runs(project,id)
) STRICT;
CREATE TABLE charges (
    project TEXT NOT NULL REFERENCES projects(id), id TEXT NOT NULL, run TEXT, source TEXT NOT NULL,
    amount_micros INTEGER CHECK(amount_micros>=0), currency TEXT NOT NULL CHECK(currency GLOB '[A-Z][A-Z][A-Z]'),
    basis TEXT NOT NULL CHECK(basis IN ('estimate','confirmed')), reconciliation_ref TEXT,
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,id), UNIQUE(project,source,reconciliation_ref),
    FOREIGN KEY(project,run) REFERENCES runs(project,id),
    CHECK(basis!='confirmed' OR (reconciliation_ref IS NOT NULL AND amount_micros IS NOT NULL))
) STRICT;

CREATE TABLE candidates (
    project TEXT NOT NULL REFERENCES projects(id), id TEXT NOT NULL,
    head_oid TEXT NOT NULL, candidate_oid TEXT NOT NULL, check_digest TEXT NOT NULL,
    policy_digest TEXT NOT NULL, manifest_digest TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('building','checking','eligible','approved','promoted','rejected','stale','inconclusive')),
    revision INTEGER NOT NULL DEFAULT 1, created_at INTEGER NOT NULL DEFAULT(unixepoch()),
    updated_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,id)
) STRICT;
CREATE TRIGGER immutable_candidate BEFORE UPDATE OF project,id,head_oid,candidate_oid,check_digest,policy_digest,manifest_digest
ON candidates BEGIN SELECT RAISE(ABORT,'immutable candidate manifest'); END;
CREATE TABLE candidate_runs (
    project TEXT NOT NULL, candidate TEXT NOT NULL, run TEXT NOT NULL, position INTEGER NOT NULL CHECK(position>=0),
    PRIMARY KEY(project,candidate,run), UNIQUE(project,candidate,position),
    FOREIGN KEY(project,candidate) REFERENCES candidates(project,id),
    FOREIGN KEY(project,run) REFERENCES runs(project,id)
) STRICT;
CREATE TABLE checks (
    project TEXT NOT NULL, id TEXT NOT NULL, candidate TEXT, run TEXT, command_id TEXT NOT NULL,
    input_digest TEXT NOT NULL, status TEXT NOT NULL CHECK(status IN ('passed','failed','inconclusive')),
    duration_ms INTEGER NOT NULL CHECK(duration_ms>=0), artifact TEXT,
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,id), CHECK((candidate IS NULL)<>(run IS NULL)),
    FOREIGN KEY(project,candidate) REFERENCES candidates(project,id), FOREIGN KEY(project,run) REFERENCES runs(project,id),
    FOREIGN KEY(project,artifact) REFERENCES artifacts(project,id)
) STRICT;
CREATE TABLE observations (
    project TEXT NOT NULL, id TEXT NOT NULL, check_id TEXT NOT NULL, observer_version TEXT NOT NULL,
    seed TEXT NOT NULL, input TEXT NOT NULL, output TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,id),
    FOREIGN KEY(project,check_id) REFERENCES checks(project,id)
) STRICT;
CREATE TABLE approvals (
    project TEXT NOT NULL, candidate TEXT NOT NULL, actor TEXT NOT NULL, evidence_digest TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,candidate,actor,evidence_digest),
    FOREIGN KEY(project,candidate) REFERENCES candidates(project,id)
) STRICT;
CREATE TRIGGER lock_candidate_inputs BEFORE INSERT ON candidate_runs
WHEN (SELECT state FROM candidates WHERE project=NEW.project AND id=NEW.candidate)!='building'
BEGIN SELECT RAISE(ABORT,'candidate inputs sealed'); END;
CREATE TRIGGER immutable_input BEFORE UPDATE ON candidate_runs
BEGIN SELECT RAISE(ABORT,'immutable candidate input'); END;
CREATE TRIGGER keep_input BEFORE DELETE ON candidate_runs
BEGIN SELECT RAISE(ABORT,'immutable candidate input'); END;
