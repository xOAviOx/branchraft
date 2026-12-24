-- Durable identities, optimistic state, replay log and request receipts.
CREATE TABLE migrations (
    version INTEGER PRIMARY KEY, checksum BLOB NOT NULL CHECK(length(checksum)=32),
    applied_at INTEGER NOT NULL DEFAULT(unixepoch())
) STRICT;

CREATE TABLE projects (
    id TEXT PRIMARY KEY, common_dir TEXT NOT NULL, device TEXT NOT NULL, baseline_oid TEXT NOT NULL,
    integration_ref TEXT NOT NULL, created_at INTEGER NOT NULL DEFAULT(unixepoch()),
    cursor INTEGER NOT NULL DEFAULT 0 CHECK(cursor>=0), floor INTEGER NOT NULL DEFAULT 0 CHECK(floor BETWEEN 0 AND cursor),
    UNIQUE(device,common_dir)
) STRICT;

CREATE TABLE workspaces (
    project TEXT NOT NULL REFERENCES projects(id), id TEXT NOT NULL, root TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,id), UNIQUE(project,root)
) STRICT;

CREATE TABLE profiles (
    project TEXT NOT NULL REFERENCES projects(id), id TEXT NOT NULL, binary TEXT NOT NULL,
    version TEXT NOT NULL, model TEXT NOT NULL, capabilities TEXT NOT NULL CHECK(json_valid(capabilities)),
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,id)
) STRICT;
CREATE TABLE agents (
    project TEXT NOT NULL REFERENCES projects(id), id TEXT NOT NULL, display_name TEXT NOT NULL,
    role TEXT NOT NULL, pin_rank INTEGER, profile TEXT,
    revision INTEGER NOT NULL DEFAULT 1, created_at INTEGER NOT NULL DEFAULT(unixepoch()),
    updated_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,id),
    FOREIGN KEY(project,profile) REFERENCES profiles(project,id)
) STRICT;

CREATE TABLE plans (
    project TEXT NOT NULL REFERENCES projects(id), id TEXT NOT NULL, revision INTEGER NOT NULL CHECK(revision>0),
    approval_digest TEXT, created_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,id,revision)
) STRICT;
CREATE TABLE tasks (
    project TEXT NOT NULL REFERENCES projects(id), id TEXT NOT NULL, plan TEXT, plan_revision INTEGER,
    outcome TEXT NOT NULL, class TEXT, scope TEXT, requirements TEXT, limits_json TEXT, ready_at INTEGER,
    state TEXT NOT NULL CHECK(state IN ('draft','approved','queued','assigned','checking','review','accepted','blocked','cancelled','failed')),
    revision INTEGER NOT NULL CHECK(revision BETWEEN 1 AND 4294967295),
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), updated_at INTEGER NOT NULL DEFAULT(unixepoch()),
    PRIMARY KEY(project,id), CHECK((plan IS NULL)=(plan_revision IS NULL)),
    FOREIGN KEY(project,plan,plan_revision) REFERENCES plans(project,id,revision)
) STRICT;
CREATE INDEX tasks_ready ON tasks(project,state,ready_at);
CREATE TABLE task_edges (
    project TEXT NOT NULL, task TEXT NOT NULL, needs TEXT NOT NULL, CHECK(task<>needs),
    PRIMARY KEY(project,task,needs), FOREIGN KEY(project,task) REFERENCES tasks(project,id),
    FOREIGN KEY(project,needs) REFERENCES tasks(project,id)
) STRICT;

CREATE TABLE runs (
    project TEXT NOT NULL, id TEXT NOT NULL, task TEXT NOT NULL, attempt INTEGER NOT NULL CHECK(attempt>0),
    agent TEXT NOT NULL, parent TEXT, generation INTEGER NOT NULL CHECK(generation BETWEEN 1 AND 4294967295),
    mode TEXT NOT NULL CHECK(mode IN ('interactive','managed')), provider TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('preparing','starting','running','waiting','stopping','frozen','failed','cancelled','interrupted')),
    session_ref TEXT, base_oid TEXT NOT NULL, frozen_oid TEXT,
    revision INTEGER NOT NULL DEFAULT 1, created_at INTEGER NOT NULL DEFAULT(unixepoch()), updated_at INTEGER NOT NULL DEFAULT(unixepoch()),
    PRIMARY KEY(project,id), UNIQUE(project,task,attempt),
    FOREIGN KEY(project,agent) REFERENCES agents(project,id),
    FOREIGN KEY(project,task) REFERENCES tasks(project,id),
    FOREIGN KEY(project,parent) REFERENCES runs(project,id)
) STRICT;
CREATE UNIQUE INDEX one_live_job ON runs(project,agent)
    WHERE state IN ('preparing','starting','running','waiting','stopping');
CREATE INDEX runs_by_task ON runs(project,task,generation);

CREATE TABLE worktrees (
    project TEXT NOT NULL, run TEXT NOT NULL, path TEXT NOT NULL UNIQUE, owner_token TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,run),
    FOREIGN KEY(project,run) REFERENCES runs(project,id)
) STRICT;

CREATE TABLE claims (
    project TEXT NOT NULL, run TEXT NOT NULL, scope TEXT NOT NULL, mode TEXT NOT NULL CHECK(mode IN ('read','write')),
    generation INTEGER NOT NULL, heartbeat INTEGER NOT NULL DEFAULT(unixepoch()), release_evidence TEXT,
    PRIMARY KEY(project,run,scope), FOREIGN KEY(project,run) REFERENCES runs(project,id)
) STRICT;
CREATE UNIQUE INDEX exclusive_writes ON claims(project,scope) WHERE release_evidence IS NULL AND mode='write';
CREATE INDEX claims_live ON claims(project,run) WHERE release_evidence IS NULL;

CREATE TABLE operations (
    project TEXT NOT NULL REFERENCES projects(id), principal TEXT NOT NULL, op_key TEXT NOT NULL,
    digest BLOB NOT NULL CHECK(length(digest)=32), result TEXT NOT NULL CHECK(json_valid(result)),
    state TEXT NOT NULL CHECK(state IN ('pending','uncertain','complete','aborted')),
    run TEXT, expected_oid TEXT, proposed_oid TEXT, resolution BLOB,
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), updated_at INTEGER NOT NULL DEFAULT(unixepoch()),
    PRIMARY KEY(project,principal,op_key), FOREIGN KEY(project,run) REFERENCES runs(project,id)
) STRICT;
CREATE UNIQUE INDEX one_start ON operations(project,run) WHERE run IS NOT NULL;
CREATE INDEX pending_operations ON operations(project,state) WHERE state IN ('pending','uncertain');
CREATE TABLE events (
    project TEXT NOT NULL REFERENCES projects(id), seq INTEGER NOT NULL CHECK(seq>0),
    subject TEXT NOT NULL, revision INTEGER NOT NULL CHECK(revision>0),
    payload TEXT NOT NULL CHECK(json_valid(payload)), created_at INTEGER NOT NULL DEFAULT(unixepoch()),
    PRIMARY KEY(project,seq)
) STRICT;

CREATE TABLE facts (
    project TEXT NOT NULL REFERENCES projects(id), id TEXT NOT NULL, scope TEXT NOT NULL,
    logical_key TEXT NOT NULL, created_at INTEGER NOT NULL DEFAULT(unixepoch()),
    PRIMARY KEY(project,id), UNIQUE(project,scope,logical_key)
) STRICT;
CREATE TABLE fact_revisions (
    project TEXT NOT NULL, fact TEXT NOT NULL, revision INTEGER NOT NULL CHECK(revision BETWEEN 1 AND 4294967295),
    predecessor INTEGER, status TEXT NOT NULL CHECK(status IN ('proposed','approved','rejected','expired','superseded')),
    content TEXT NOT NULL, source TEXT NOT NULL, policy_digest BLOB NOT NULL, actor TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT(unixepoch()), PRIMARY KEY(project,fact,revision),
    FOREIGN KEY(project,fact) REFERENCES facts(project,id),
    FOREIGN KEY(project,fact,predecessor) REFERENCES fact_revisions(project,fact,revision),
    CHECK(predecessor IS NULL OR predecessor<revision)
) STRICT;
CREATE UNIQUE INDEX one_approval ON fact_revisions(project,fact) WHERE status='approved';
CREATE TRIGGER immutable_decision BEFORE UPDATE OF project,fact,revision,predecessor,content,source,policy_digest,actor,created_at
ON fact_revisions BEGIN SELECT RAISE(ABORT,'immutable decision revision'); END;
CREATE TABLE run_context (
    project TEXT NOT NULL, run TEXT NOT NULL, fact TEXT NOT NULL, revision INTEGER NOT NULL,
    PRIMARY KEY(project,run,fact), FOREIGN KEY(project,run) REFERENCES runs(project,id),
    FOREIGN KEY(project,fact,revision) REFERENCES fact_revisions(project,fact,revision)
) STRICT;
