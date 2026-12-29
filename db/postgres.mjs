import { neon } from "@neondatabase/serverless";

export function neonStore(url) {
  const sql = neon(url, { fullResults: true });
  return postgresStore((text, params) =>
    sql.query(text, params, {
      fetchOptions: { signal: AbortSignal.timeout(15000) },
    }),
  );
}

const latest = `SELECT DISTINCT ON (e.id) e.kind, e.slug, r.revision, e.published_revision AS published,
    floor(extract(epoch FROM r.saved_at)*1000)::float8 AS updated`;
const from = `FROM galpi.entries e JOIN galpi.revisions r ON r.entry_id=e.id`;
const order = "ORDER BY e.id, r.revision DESC";

export function postgresStore(query) {
  return {
    async mediaList(before) {
      return (
        await query(
          `SELECT id::text AS cursor, substr(original_key,8) AS name,
          display_name AS label, size_bytes::float8 AS size, mime FROM galpi.media
          WHERE original_key LIKE 'studio/%' AND ($1::bigint IS NULL OR id<$1)
          ORDER BY id DESC LIMIT 24`,
          [before],
        )
      ).rows;
    },
    async media(name) {
      return (
        await query(
          "SELECT mime, size_bytes::float8 AS size FROM galpi.media WHERE original_key=$1",
          ["studio/" + name],
        )
      ).rows[0];
    },
    async register(name, label, size, mime) {
      await query(
        `INSERT INTO galpi.media(original_key,display_name,size_bytes,mime)
        VALUES ($1,$2,$3,$4) ON CONFLICT(original_key) DO NOTHING`,
        ["studio/" + name, label, size, mime],
      );
    },
    async release({ kind, slug, revision, published }, files) {
      // The revision and previously observed publication must both match.
      // A failed insert rolls back the pointer change too.
      const result = await query(
        `WITH changed AS (
        UPDATE galpi.entries e SET published_revision=CASE WHEN $5 THEN $3::int END,
          published_at=CASE WHEN $5 THEN now() END
        WHERE kind=$1 AND slug=$2 AND published_revision IS NOT DISTINCT FROM $4::int
          AND $3::int=(SELECT max(revision) FROM galpi.revisions WHERE entry_id=e.id)
        RETURNING id,published_revision
      ), stored AS (
        INSERT INTO galpi.release_files(entry_id,revision,path,digest,bytes,blob_key,inline_image)
        SELECT c.id,c.published_revision,f.path,f.digest,f.bytes,f.blob_key,f.inline_image
        FROM changed c CROSS JOIN jsonb_to_recordset($6::jsonb)
          AS f(path text,digest text,bytes int,blob_key text,inline_image text)
        ON CONFLICT DO NOTHING
      ) SELECT published_revision AS published FROM changed`,
        [
          kind,
          slug,
          revision,
          published,
          files !== null,
          JSON.stringify(files ?? []),
        ],
      );
      return result.rows[0];
    },
    async manifest(withText = false) {
      return (
        await query(
          `SELECT DISTINCT ON (path) path,digest,bytes ${withText ? ", source" : ""}
        FROM galpi.visible_files ORDER BY path,digest`,
          [],
        )
      ).rows;
    },
    async visible(digest) {
      return (
        await query(
          "SELECT * FROM galpi.visible_files WHERE digest=$1 LIMIT 1",
          [digest],
        )
      ).rows[0];
    },
    async list() {
      return (
        await query(
          `SELECT * FROM (${latest} ${from} ${order}) drafts
        ORDER BY updated DESC, kind, slug`,
          [],
        )
      ).rows;
    },
    async get(kind, slug) {
      return (
        await query(
          `${latest}, r.source AS text, r.draft_files || COALESCE((
          SELECT jsonb_object_agg(a.filename, true) FROM galpi.attachments a
          WHERE a.entry_id=e.id AND a.revision=r.revision),'{}'::jsonb) AS files
        ${from} WHERE e.kind=$1 AND e.slug=$2 ${order}`,
          [kind, slug],
        )
      ).rows[0];
    },
    async save({ kind, slug, text, files, revision }) {
      // One statement per HTTP transaction. Concurrent writers race on the
      // unique entry or revision key. Never move the published pointer here.
      const names = Object.keys(files).filter((name) => files[name] === true);
      const inline = Object.fromEntries(
        Object.entries(files).filter(([, value]) => value !== true),
      );
      const target =
        revision === 0
          ? `INSERT INTO galpi.entries(kind,slug) SELECT $1,$2 FROM valid
           ON CONFLICT (kind,slug) DO NOTHING RETURNING id`
          : `SELECT id FROM galpi.entries e, valid WHERE kind=$1 AND slug=$2
           AND $3::int=(SELECT max(revision) FROM galpi.revisions WHERE entry_id=e.id)`;
      return (
        await query(
          `WITH requested AS (
          SELECT name,ord FROM jsonb_array_elements_text($6::jsonb) WITH ORDINALITY f(name,ord)
        ), matching AS (
          SELECT m.id, f.name, f.ord FROM requested f JOIN galpi.media m ON m.original_key='studio/'||f.name
        ), valid AS (
          SELECT 1 WHERE (SELECT count(*) FROM matching)=(SELECT count(*) FROM requested)
        ), target AS (${target}), saved AS (
        INSERT INTO galpi.revisions(entry_id, revision, source, draft_files)
        SELECT id, $3::int+1, $4, $5::jsonb FROM target
        ON CONFLICT (entry_id,revision) DO NOTHING
        RETURNING entry_id,revision, floor(extract(epoch FROM saved_at)*1000)::float8 AS updated
        ), linked AS (
          INSERT INTO galpi.attachments(entry_id,revision,filename,media_id,position)
          SELECT s.entry_id,s.revision,m.name,m.id,m.ord-1 FROM saved s CROSS JOIN matching m
        ) SELECT revision,updated FROM saved`,
          [
            kind,
            slug,
            revision,
            text,
            JSON.stringify(inline),
            JSON.stringify(names),
          ],
        )
      ).rows[0];
    },
    async expires(hash) {
      return (
        await query(
          `SELECT floor(extract(epoch FROM expires_at)*1000)::float8 AS expires
        FROM galpi.admin_sessions WHERE token_hash=decode($1,'hex') AND expires_at>now()`,
          [hash],
        )
      ).rows[0]?.expires;
    },
    async issue(hash, expires) {
      await query(
        `WITH expired AS (DELETE FROM galpi.admin_sessions WHERE expires_at<=now())
        INSERT INTO galpi.admin_sessions(token_hash,expires_at)
        VALUES (decode($1,'hex'),to_timestamp($2::float8/1000))`,
        [hash, expires],
      );
    },
    async revoke(hash) {
      await query(
        "DELETE FROM galpi.admin_sessions WHERE token_hash=decode($1,'hex')",
        [hash],
      );
    },
  };
}
