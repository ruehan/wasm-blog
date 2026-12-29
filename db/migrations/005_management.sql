BEGIN;
ALTER TABLE galpi.entries
    ADD COLUMN trashed_at timestamptz,
    ADD COLUMN scheduled_revision integer,
    ADD COLUMN scheduled_at timestamptz,
    ADD FOREIGN KEY (id, scheduled_revision) REFERENCES galpi.revisions(entry_id, revision),
    ADD CHECK ((scheduled_revision IS NULL) = (scheduled_at IS NULL)),
    ADD CHECK (trashed_at IS NULL OR (published_revision IS NULL AND scheduled_revision IS NULL));

-- Prepare the immutable manifest at scheduling time. All readers see the same
-- revision after the deadline, even if no scheduled worker ever runs.
CREATE VIEW galpi.entry_state AS
    SELECT id,kind,slug,trashed_at,
        CASE WHEN scheduled_at <= now() THEN scheduled_revision ELSE published_revision END AS published,
        CASE WHEN scheduled_at <= now() THEN scheduled_at ELSE published_at END AS active_since,
        CASE WHEN scheduled_at > now() THEN scheduled_revision END AS scheduled,
        CASE WHEN scheduled_at > now() THEN floor(extract(epoch FROM scheduled_at)*1000)::float8 END AS due
    FROM galpi.entries;

CREATE OR REPLACE VIEW galpi.published_entries AS
    SELECT e.id, e.kind, e.slug, e.active_since AS published_at, r.revision, r.source,
           r.title, r.category, r.tags
    FROM galpi.entry_state e JOIN galpi.revisions r
      ON (e.id, e.published) = (r.entry_id, r.revision)
    WHERE e.trashed_at IS NULL;
COMMIT;
