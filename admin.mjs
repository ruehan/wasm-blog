import { randomBytes } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { Readable } from "node:stream";
import { studioHandler } from "./studio-api.mjs";

function sqliteStore(root) {
  const db = new DatabaseSync(new URL("studio.sqlite", root));
  db.exec(`CREATE TABLE IF NOT EXISTS drafts (
    kind TEXT NOT NULL, slug TEXT NOT NULL, text TEXT NOT NULL, files TEXT NOT NULL,
    revision INTEGER NOT NULL, updated INTEGER NOT NULL, PRIMARY KEY(kind,slug)
  ) STRICT`);
  const list = db.prepare(
    "SELECT kind,slug,revision,updated FROM drafts ORDER BY updated DESC,kind,slug",
  );
  const get = db.prepare("SELECT * FROM drafts WHERE kind=? AND slug=?");
  const create = db.prepare("INSERT OR IGNORE INTO drafts VALUES(?,?,?,?,1,?)");
  const update = db.prepare(
    "UPDATE drafts SET text=?,files=?,updated=?,revision=revision+1 WHERE kind=? AND slug=? AND revision=?",
  );
  const sessions = new Map();
  return {
    list: () => list.all(),
    get(kind, slug) {
      const d = get.get(kind, slug);
      if (d) d.files = JSON.parse(d.files);
      return d;
    },
    save({ kind, slug, text, revision, files }) {
      const json = JSON.stringify(files),
        updated = Date.now();
      const result =
        revision === 0
          ? create.run(kind, slug, text, json, updated)
          : update.run(text, json, updated, kind, slug, revision);
      if (result.changes) return { revision: revision + 1, updated };
    },
    expires: (hash) => sessions.get(hash),
    issue(hash, expires) {
      for (const [id, time] of sessions)
        if (time <= Date.now()) sessions.delete(id);
      sessions.set(hash, expires);
    },
    revoke: (hash) => sessions.delete(hash),
  };
}

export function studio(
  origin,
  root = new URL("./.galpi/", import.meta.url),
  store,
  blobs,
) {
  if (origin.hostname !== "127.0.0.1") throw Error("Studio requires loopback");
  mkdirSync(root, { recursive: true, mode: 0o700 });
  const keyPath = new URL("admin.key", root);
  try {
    writeFileSync(keyPath, randomBytes(32).toString("base64url") + "\n", {
      flag: "wx",
      mode: 0o600,
    });
  } catch (error) {
    if (error.code !== "EEXIST") throw error;
  }
  const key = Buffer.from(readFileSync(keyPath, "utf8").trim());
  if (key.length < 32) throw Error("Invalid Galpi admin key");
  const handle = studioHandler(
    origin,
    key,
    store ?? sqliteStore(root),
    Boolean(store),
    store && blobs,
  );
  return async (req, res, path) => {
    if (req.headers.host !== origin.host) return res.writeHead(404).end();
    if (!["GET", "POST"].includes(req.method)) return res.writeHead(405).end();
    const response = await handle(
      new Request(origin.origin + req.url, {
        method: req.method,
        headers: req.headers,
        body: req.method === "POST" ? Readable.toWeb(req) : undefined,
        duplex: "half",
      }),
      path,
    );
    for (const [name, value] of response.headers) res.setHeader(name, value);
    if (response.editor) return true;
    res.writeHead(response.status);
    if (response.body)
      Readable.fromWeb(response.body)
        .on("error", () => res.destroy())
        .pipe(res);
    else res.end();
  };
}
