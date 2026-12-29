import { neon } from "@neondatabase/serverless";

export function neonStore(url) {
  const sql = neon(url, { fullResults: true });
  return postgresStore((text, params) =>
    sql.query(text, params, {
      fetchOptions: { signal: AbortSignal.timeout(15000) },
    }),
  );
}

const latest = `SELECT DISTINCT ON (e.id) e.kind, e.slug, r.revision, e.published,e.scheduled,e.due, e.trashed_at IS NOT NULL AS trashed,
    coalesce(r.title, left(split_part(r.source,E'\n',1),120)) AS title,
    floor(extract(epoch FROM r.saved_at)*1000)::float8 AS updated`;
const from = `FROM galpi.entry_state e JOIN galpi.revisions r ON r.entry_id=e.id`;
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
    async release(
      {
        kind,
        slug,
        revision,
        published,
        due = null,
        scheduled = null,
        at = null,
      },
      files,
    ) {
      // Keep the current public pointer on schedule. Store files against the
      // selected revision, which may not be the currently visible revision.
      return (
        await query(
          `WITH changed AS (
        UPDATE galpi.entries e SET
          published_revision=CASE WHEN $9::float8 IS NOT NULL THEN s.published WHEN $5 THEN $3::int END,
          published_at=CASE WHEN $9::float8 IS NOT NULL THEN s.active_since WHEN $5 THEN now() END,
          scheduled_revision=CASE WHEN $9::float8 IS NOT NULL THEN $3::int END,
          scheduled_at=to_timestamp($9::float8/1000)
        FROM galpi.entry_state s
        WHERE e.id=s.id AND s.kind=$1 AND s.slug=$2 AND e.trashed_at IS NULL
          AND s.published IS NOT DISTINCT FROM $4::int
          AND s.scheduled IS NOT DISTINCT FROM $7::int AND s.due IS NOT DISTINCT FROM $8::float8
          AND ($9::float8 IS NULL OR to_timestamp($9::float8/1000)>now())
          AND $3::int=(SELECT max(revision) FROM galpi.revisions WHERE entry_id=e.id)
          AND e.xmin=(SELECT xmin FROM galpi.entries WHERE id=s.id)
        RETURNING e.id,e.published_revision,e.scheduled_revision
      ), stored AS (
        INSERT INTO galpi.release_files(entry_id,revision,path,digest,bytes,blob_key,inline_image)
        SELECT c.id,$3::int,f.path,f.digest,f.bytes,f.blob_key,f.inline_image
        FROM changed c CROSS JOIN jsonb_to_recordset($6::jsonb)
          AS f(path text,digest text,bytes int,blob_key text,inline_image text)
        ON CONFLICT DO NOTHING
      ) SELECT published_revision AS published, scheduled_revision AS scheduled FROM changed`,
          [
            kind,
            slug,
            revision,
            published,
            files !== null,
            JSON.stringify(files ?? []),
            scheduled,
            due,
            at,
          ],
        )
      ).rows[0];
    },
    async history(kind, slug, revision) {
      if (revision)
        return (
          await query(
            `SELECT r.revision,r.source AS text
        ${from} WHERE e.kind=$1 AND e.slug=$2 AND r.revision=$3`,
            [kind, slug, revision],
          )
        ).rows[0];
      return (
        await query(
          `SELECT r.revision, floor(extract(epoch FROM r.saved_at)*1000)::float8 AS updated,
        (SELECT count(*)::int FROM galpi.attachments WHERE entry_id=e.id AND revision=r.revision)
        + (SELECT count(*)::int FROM jsonb_object_keys(r.draft_files)) AS photos
        ${from} WHERE e.kind=$1 AND e.slug=$2 ORDER BY r.revision DESC`,
          [kind, slug],
        )
      ).rows;
    },
    async manage({
      kind,
      slug,
      revision,
      action,
      target,
      published,
      scheduled,
      due,
    }) {
      if (action === "restoreVersion") {
        return (
          await query(
            `WITH copied AS (
          INSERT INTO galpi.revisions(entry_id,revision,source,title,category,tags,draft_files)
          SELECT e.id,$3::int+1,r.source,r.title,r.category,r.tags,r.draft_files
          FROM galpi.entries e JOIN galpi.revisions r ON r.entry_id=e.id
          WHERE e.kind=$1 AND e.slug=$2 AND e.trashed_at IS NULL AND r.revision=$4
            AND $3::int=(SELECT max(revision) FROM galpi.revisions WHERE entry_id=e.id)
          ON CONFLICT DO NOTHING RETURNING entry_id,revision
        ), photos AS (
          INSERT INTO galpi.attachments(entry_id,revision,filename,media_id,position,description)
          SELECT c.entry_id,c.revision,a.filename,a.media_id,a.position,a.description
          FROM copied c JOIN galpi.attachments a ON a.entry_id=c.entry_id AND a.revision=$4
        ) SELECT revision FROM copied`,
            [kind, slug, revision, target],
          )
        ).rows[0];
      }
      return (
        await query(
          `UPDATE galpi.entries e SET
        trashed_at=CASE WHEN $4='trash' THEN now() END,
        published_revision=CASE WHEN $4='cancel' THEN s.published END,
        published_at=CASE WHEN $4='cancel' THEN s.active_since END,
        scheduled_revision=NULL,scheduled_at=NULL
        FROM galpi.entry_state s WHERE s.id=e.id AND s.kind=$1 AND s.slug=$2
        AND (e.trashed_at IS NOT NULL)=($4='recover')
        AND ($4<>'cancel' OR s.scheduled IS NOT NULL)
        AND s.published IS NOT DISTINCT FROM $5::int
        AND s.scheduled IS NOT DISTINCT FROM $6::int AND s.due IS NOT DISTINCT FROM $7::float8
        AND $3::int=(SELECT max(revision) FROM galpi.revisions WHERE entry_id=e.id)
        AND e.xmin=(SELECT xmin FROM galpi.entries WHERE id=s.id)
        RETURNING $3::int AS revision`,
          [kind, slug, revision, action, published, scheduled, due],
        )
      ).rows[0];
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
    async list(includeTrash = false) {
      return (
        await query(
          `SELECT * FROM (${latest} ${from} ${order}) drafts WHERE $1::boolean OR NOT trashed
        ORDER BY updated DESC, kind, slug`,
          [includeTrash],
        )
      ).rows;
    },
    async get(kind, slug) {
      return (
        await query(
          `${latest}, r.source AS text, r.draft_files || COALESCE((
          SELECT jsonb_object_agg(a.filename, true) FROM galpi.attachments a
          WHERE a.entry_id=e.id AND a.revision=r.revision),'{}'::jsonb) AS files
        ${from} WHERE e.kind=$1 AND e.slug=$2 AND e.trashed_at IS NULL ${order}`,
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
          : `SELECT id FROM galpi.entries e, valid WHERE trashed_at IS NULL AND kind=$1 AND slug=$2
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
        INSERT INTO galpi.revisions(entry_id, revision, source, draft_files,title)
        SELECT id, $3::int+1, $4, $5::jsonb,$7 FROM target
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
            titleFor(kind, text),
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

function titleFor(kind, text) {
  if (kind === "music") {
    try {
      const title = JSON.parse(text)?.title;
      return typeof title === "string" ? title.trim().slice(0, 120) : "";
    } catch {
      return "";
    }
  }
  return (
    (kind === "posts" ? text.match(/^# +(.+)$/m)?.[1] : text.split("\n", 1)[0])
      ?.trim()
      .slice(0, 120) ?? ""
  );
}
