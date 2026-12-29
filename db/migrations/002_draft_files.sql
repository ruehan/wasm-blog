BEGIN;
-- Transitional private PNG payload for Studio. Never part of published_entries.
ALTER TABLE galpi.revisions ADD COLUMN draft_files jsonb NOT NULL DEFAULT '{}'
    CHECK (jsonb_typeof(draft_files) = 'object');
COMMIT;
