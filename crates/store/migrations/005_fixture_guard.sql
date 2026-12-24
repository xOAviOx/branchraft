-- NULL means unknown. A zero digest means the daemon has not armed this launch.
ALTER TABLE operations ADD COLUMN fixture_guard BLOB
    CHECK(fixture_guard IS NULL OR length(fixture_guard)=32);
