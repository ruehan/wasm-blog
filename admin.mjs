// Private, single-owner authoring on the loopback transport.
import { randomBytes, timingSafeEqual } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";

const hour = 3600_000;
const limit = 24 * 1024 * 1024;
const loginPage = readFileSync(
  new URL("./web/login.html", import.meta.url),
  "utf8",
);

function reject(status) {
  throw Object.assign(new Error("Studio request rejected"), { status });
}

async function body(req, max) {
  if (Number(req.headers["content-length"]) > max) reject(413);
  const chunks = [];
  let bytes = 0;
  for await (const part of req.iterator({ destroyOnReturn: false })) {
    bytes += part.length;
    if (bytes > max) {
      req.resume();
      reject(413);
    }
    chunks.push(part);
  }
  return Buffer.concat(chunks).toString("utf8");
}

function validate(d) {
  if (
    !d ||
    !["posts", "music", "gallery"].includes(d.kind) ||
    typeof d.slug !== "string" ||
    !/^[a-z0-9-]{1,72}$/.test(d.slug) ||
    typeof d.text !== "string" ||
    !d.text.trim() ||
    !Number.isSafeInteger(d.revision) ||
    d.revision < 0 ||
    !d.files ||
    typeof d.files !== "object" ||
    Array.isArray(d.files)
  )
    reject(400);
  if (Buffer.byteLength(d.text) > 1024 * 1024) reject(413);
  for (const [name, data] of Object.entries(d.files)) {
    if (
      d.kind === "music" ||
      !/^[a-f0-9-]{36}\.png$/.test(name) ||
      !d.text.includes("images/" + name) ||
      typeof data !== "string"
    )
      reject(400);
    const bytes = Buffer.from(data, "base64");
    if (bytes.length > 8 * 1024 * 1024) reject(413);
    if (
      bytes.toString("base64") !== data ||
      bytes.subarray(0, 8).toString("hex") !== "89504e470d0a1a0a"
    )
      reject(400);
  }
}

export function studio(origin, root = new URL("./.galpi/", import.meta.url)) {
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
  const cookie = "galpi_admin_" + origin.port;
  const sessions = new Map();
  let failures = 0,
    retryAfter = 0;
  return async function handle(req, res, path) {
    const send = (code, value) => {
      res.writeHead(code, {
        "Content-Type": "application/json; charset=utf-8",
      });
      res.end(JSON.stringify(value));
    };
    const redirect = (to) => res.writeHead(303, { Location: to }).end();
    res.setHeader("Cache-Control", "no-store");
    res.setHeader("Referrer-Policy", "same-origin");
    res.setHeader("X-Content-Type-Options", "nosniff");
    res.setHeader(
      "Content-Security-Policy",
      "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; img-src 'self' blob:",
    );
    try {
      if (req.headers.host !== origin.host || origin.hostname !== "127.0.0.1")
        reject(404);
      const now = Date.now();
      for (const [id, expires] of sessions)
        if (expires <= now) sessions.delete(id);
      const token = (req.headers.cookie || "")
        .split(/;\s*/)
        .find((c) => c.startsWith(cookie + "="))
        ?.slice(cookie.length + 1);
      const active = sessions.has(token);
      const setCookie = (id, age) =>
        res.setHeader(
          "Set-Cookie",
          cookie +
            "=" +
            id +
            "; HttpOnly; SameSite=Strict; Path=/studio/; Max-Age=" +
            age,
        );
      if (req.method === "POST") {
        if (req.headers.origin !== origin.origin) reject(403);
        if (path === "/studio/login") {
          if (now < retryAfter) return redirect("/studio/?error=wait");
          const form = new URLSearchParams(await body(req, 1024));
          const input = Buffer.from((form.get("key") || "").trim());
          if (input.length !== key.length || !timingSafeEqual(input, key)) {
            if (++failures >= 5) {
              retryAfter = now + 30000;
              failures = 0;
            }
            return redirect("/studio/?error=key");
          }
          failures = 0;
          sessions.delete(token);
          const id = randomBytes(32).toString("hex");
          sessions.set(id, Date.now() + 8 * hour);
          setCookie(id, 28800);
          return redirect("/studio/");
        }
        if (path === "/studio/logout") {
          sessions.delete(token);
          setCookie("", 0);
          return redirect("/studio/");
        }
        if (!active) reject(401);
        if (path !== "/studio/drafts") reject(404);
        if (req.headers["content-type"] !== "application/json") reject(415);
        const raw = await body(req, limit);
        if (!(sessions.get(token) > Date.now())) reject(401);
        let d;
        try {
          d = JSON.parse(raw);
        } catch {
          reject(400);
        }
        validate(d);
        const { kind, slug, text, revision } = d,
          files = JSON.stringify(d.files),
          updated = Date.now();
        const result =
          revision === 0
            ? create.run(kind, slug, text, files, updated)
            : update.run(text, files, updated, kind, slug, revision);
        if (!result.changes) reject(409);
        return send(200, { kind, slug, revision: revision + 1, updated });
      }
      if (req.method !== "GET") reject(405);
      if (path === "/studio/session")
        return send(200, { active, expires: sessions.get(token) });
      if (path === "/studio/" && !active) {
        const error = new URL(req.url, origin).searchParams.get("error");
        const message =
          error === "wait"
            ? "30초 후 다시 시도하세요."
            : error === "key"
              ? "관리자 키를 확인하세요."
              : "";
        res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
        return res.end(loginPage.replace("<!--error-->", message));
      }
      if (!active) reject(401);
      if (path === "/studio/drafts") return send(200, list.all());
      const match =
        /^\/studio\/drafts\/(posts|music|gallery)\/([a-z0-9-]{1,72})$/.exec(
          path,
        );
      if (match) {
        const draft = get.get(match[1], match[2]);
        if (!draft) reject(404);
        draft.files = JSON.parse(draft.files);
        return send(200, draft);
      }
      if (
        path !== "/studio/" &&
        path !== "/studio/editor.js" &&
        path !== "/studio/surface"
      )
        reject(404);
      return true; // Serve the authenticated editor from the Wasm gateway.
    } catch (error) {
      send(error.status || 500, { error: error.status || 500 });
    }
  };
}
