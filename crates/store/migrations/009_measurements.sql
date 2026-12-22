-- Normalized, private observations only. No prompt, transcript or billed charge.
ALTER TABLE usage_events ADD COLUMN measurement TEXT
  CHECK(measurement IS NULL OR (length(measurement)<=4096 AND json_valid(measurement)));
