-- An exited fixture has no frozen Git commit. Preserve identities, evidence and live claims.
CREATE TABLE runs_v4 (
    project TEXT NOT NULL, id TEXT NOT NULL, task TEXT NOT NULL, attempt INTEGER NOT NULL CHECK(attempt>0),
    agent TEXT NOT NULL, parent TEXT, generation INTEGER NOT NULL CHECK(generation BETWEEN 1 AND 4294967295),
    mode TEXT NOT NULL CHECK(mode IN ('interactive','managed')), provider TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('preparing','starting','running','waiting','stopping','frozen','failed','cancelled','interrupted','exited')),
    session_ref TEXT, base_oid TEXT NOT NULL, frozen_oid TEXT,
    revision INTEGER NOT NULL DEFAULT 1, created_at INTEGER NOT NULL DEFAULT(unixepoch()), updated_at INTEGER NOT NULL DEFAULT(unixepoch()),
    PRIMARY KEY(project,id), UNIQUE(project,task,attempt),
    FOREIGN KEY(project,agent) REFERENCES agents(project,id),
    FOREIGN KEY(project,task) REFERENCES tasks(project,id),
    FOREIGN KEY(project,parent) REFERENCES runs(project,id)
) STRICT;
INSERT INTO runs_v4 (project,id,task,attempt,agent,parent,generation,mode,provider,state,session_ref,base_oid,frozen_oid,revision,created_at,updated_at)
SELECT project,id,task,attempt,agent,parent,generation,mode,provider,state,session_ref,base_oid,frozen_oid,revision,created_at,updated_at FROM runs;
DROP TABLE runs;
ALTER TABLE runs_v4 RENAME TO runs;
CREATE UNIQUE INDEX one_live_job ON runs(project,agent)
    WHERE state IN ('preparing','starting','running','waiting','stopping');
CREATE INDEX runs_by_task ON runs(project,task,generation);
