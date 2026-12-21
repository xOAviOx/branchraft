-- Sanitized managed facts only. Never store PTY output or provider stderr.
ALTER TABLE runs ADD COLUMN fixture_output TEXT NOT NULL DEFAULT '[]'
  CHECK(json_valid(fixture_output) AND length(fixture_output)<=65536);
