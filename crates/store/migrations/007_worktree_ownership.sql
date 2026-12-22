-- An interrupted or rejected workspace stays owned until explicitly reconciled.
ALTER TABLE worktrees ADD COLUMN source_dirty INTEGER NOT NULL DEFAULT 0 CHECK(source_dirty IN (0,1));
ALTER TABLE worktrees ADD COLUMN identity TEXT;
ALTER TABLE worktrees ADD COLUMN phase TEXT NOT NULL DEFAULT 'held'
  CHECK(phase IN ('allocated','ready','sealing','frozen','held'));
ALTER TABLE worktrees ADD COLUMN reason TEXT;
