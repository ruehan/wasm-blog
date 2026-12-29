BEGIN;
CREATE SCHEMA galpi;
REVOKE ALL ON SCHEMA galpi FROM PUBLIC;

-- A null publication pointer means the entry is private. Draft saves never
-- move the pointer, even when editing a previously published entry.
CREATE TABLE galpi.entries (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    kind text NOT NULL CHECK (kind IN ('posts', 'gallery', 'music')),
    slug text NOT NULL CHECK (slug ~ '^[a-z0-9-]{1,72}$'),
    published_revision integer,
    published_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (kind, slug),
    CHECK ((published_revision IS NULL) = (published_at IS NULL))
);

-- Append the expected revision + 1. A concurrent save hits the primary key.
-- Keep original Markdown, album text or music JSON even for incomplete drafts.
CREATE TABLE galpi.revisions (
    entry_id bigint NOT NULL REFERENCES galpi.entries ON DELETE CASCADE,
    revision integer NOT NULL CHECK (revision > 0),
    source text NOT NULL CHECK (octet_length(source) BETWEEN 1 AND 1048576),
    title text,
    category text,
    tags text[] NOT NULL DEFAULT '{}',
    saved_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (entry_id, revision)
);
ALTER TABLE galpi.entries ADD FOREIGN KEY (id, published_revision)
    REFERENCES galpi.revisions(entry_id, revision);
CREATE INDEX publication_order ON galpi.entries (published_at DESC)
    WHERE published_revision IS NOT NULL;

-- Private original object and optional public derivative, never signed URLs.
CREATE TABLE galpi.media (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    original_key text NOT NULL UNIQUE CHECK (original_key <> ''),
    public_key text UNIQUE CHECK (public_key <> ''),
    mime text NOT NULL CHECK (mime IN ('image/png', 'image/jpeg')),
    size_bytes bigint NOT NULL CHECK (size_bytes > 0),
    exif jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(exif) = 'object'),
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE galpi.attachments (
    entry_id bigint NOT NULL,
    revision integer NOT NULL,
    filename text NOT NULL CHECK (filename <> ''),
    media_id bigint NOT NULL REFERENCES galpi.media,
    position integer NOT NULL CHECK (position >= 0),
    description text NOT NULL DEFAULT '',
    PRIMARY KEY (entry_id, revision, filename),
    UNIQUE (entry_id, revision, position),
    FOREIGN KEY (entry_id, revision) REFERENCES galpi.revisions ON DELETE CASCADE
);
CREATE INDEX media_usage ON galpi.attachments (media_id);

CREATE VIEW galpi.published_entries AS
    SELECT e.id, e.kind, e.slug, e.published_at, r.revision, r.source,
           r.title, r.category, r.tags
    FROM galpi.entries e JOIN galpi.revisions r
      ON (e.id, e.published_revision) = (r.entry_id, r.revision);

CREATE VIEW galpi.published_media AS
    SELECT p.id AS entry_id, a.filename, a.position, a.description, m.public_key, m.mime
    FROM galpi.published_entries p JOIN galpi.attachments a
      ON (p.id, p.revision) = (a.entry_id, a.revision)
    JOIN galpi.media m ON m.id = a.media_id
    WHERE m.public_key IS NOT NULL;

CREATE TABLE galpi.admin_sessions (
    token_hash bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL CHECK (expires_at > created_at)
);
CREATE INDEX session_expiry ON galpi.admin_sessions (expires_at);
COMMIT;
