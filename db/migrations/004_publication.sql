BEGIN;
-- One immutable file manifest per released revision. Only the current pointer
-- can make it visible. Text remains in revisions, never copied from the editor.
CREATE TABLE galpi.release_files (
    entry_id bigint NOT NULL,
    revision integer NOT NULL,
    path text NOT NULL,
    digest text NOT NULL CHECK (digest ~ '^[a-f0-9]{64}$'),
    bytes integer NOT NULL CHECK (bytes > 0),
    blob_key text,
    inline_image text,
    PRIMARY KEY (entry_id, revision, path),
    FOREIGN KEY (entry_id,revision) REFERENCES galpi.revisions ON DELETE CASCADE,
    CHECK (num_nonnulls(blob_key,inline_image) = CASE WHEN path LIKE 'images/%' THEN 1 ELSE 0 END)
);
CREATE INDEX release_digest ON galpi.release_files(digest);
CREATE VIEW galpi.visible_files AS
    SELECT f.path,f.digest,f.bytes,f.blob_key,f.inline_image,
           CASE WHEN f.path NOT LIKE 'images/%' THEN p.source END AS source
    FROM galpi.release_files f JOIN galpi.published_entries p
      ON (f.entry_id,f.revision)=(p.id,p.revision);
COMMIT;
