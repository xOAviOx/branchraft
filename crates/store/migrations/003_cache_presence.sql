-- Keep historical digests when a backup is restored without its private cache.
ALTER TABLE artifacts ADD COLUMN present INTEGER NOT NULL DEFAULT 1 CHECK(present IN (0,1));
