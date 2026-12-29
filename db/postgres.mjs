import { neon } from "@neondatabase/serverless";

export function neonStore(url) {
  const sql = neon(url, { fullResults: true });
  return postgresStore((text, params) =>
    sql.query(text, params, {
      fetchOptions: { signal: AbortSignal.timeout(15000) },
    }),
  );
}

const latest = `SELECT DISTINCT ON (e.id) e.kind, e.slug, r.revision,
    floor(extract(epoch FROM r.saved_at)*1000)::float8 AS updated`;
const from = `FROM galpi.entries e JOIN galpi.revisions r ON r.entry_id=e.id`;
const order = "ORDER BY e.id, r.revision DESC";

export function postgresStore(query) {
  return {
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
          `${latest}, r.source AS text, r.draft_files AS files
        ${from} WHERE e.kind=$1 AND e.slug=$2 ${order}`,
          [kind, slug],
        )
      ).rows[0];
    },
    async save({ kind, slug, text, files, revision }) {
      // One statement per HTTP transaction. Concurrent writers race on the
      // unique entry or revision key. Never move the published pointer here.
      const target =
        revision === 0
          ? `INSERT INTO galpi.entries(kind,slug) VALUES ($1,$2)
           ON CONFLICT (kind,slug) DO NOTHING RETURNING id`
          : `SELECT id FROM galpi.entries e WHERE kind=$1 AND slug=$2
           AND $3::int=(SELECT max(revision) FROM galpi.revisions WHERE entry_id=e.id)`;
      return (
        await query(
          `WITH target AS (${target})
        INSERT INTO galpi.revisions(entry_id, revision, source, draft_files)
        SELECT id, $3::int+1, $4, $5::jsonb FROM target
        ON CONFLICT (entry_id,revision) DO NOTHING
        RETURNING revision, floor(extract(epoch FROM saved_at)*1000)::float8 AS updated`,
          [kind, slug, revision, text, JSON.stringify(files)],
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
