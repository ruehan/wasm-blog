import { createHmac, randomBytes, timingSafeEqual } from "node:crypto";
import { readFileSync } from "node:fs";
const hour = 3600_000;

const loginPage = readFileSync(
  new URL("./web/login.html", import.meta.url),
  "utf8",
);

class RequestError extends Error {
  constructor(status) {
    super("Studio request rejected");
    this.status = status;
  }
}

function reject(status) {
  throw new RequestError(status);
}

async function body(req, max) {
  if (Number(req.headers.get("content-length")) > max) reject(413);
  const chunks = [];
  let bytes = 0;
  for await (const part of req.body ?? []) {
    bytes += part.length;
    if (bytes > max) reject(413);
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
    d.revision >= 2147483647 ||
    d.text.includes("\0") ||
    !d.files ||
    typeof d.files !== "object" ||
    Array.isArray(d.files)
  )
    reject(400);
  if (Buffer.byteLength(d.text) > 1024 * 1024) reject(413);
  let total = 0;
  for (const [name, data] of Object.entries(d.files)) {
    if (
      d.kind === "music" ||
      !/^[a-f0-9-]{36}\.png$/.test(name) ||
      !d.text.includes("images/" + name) ||
      typeof data !== "string"
    )
      reject(400);
    const bytes = Buffer.from(data, "base64");
    total += bytes.length;
    if (total > 16 * 1024 * 1024 || bytes.length > 8 * 1024 * 1024) reject(413);
    if (
      bytes.toString("base64") !== data ||
      bytes.subarray(0, 8).toString("hex") !== "89504e470d0a1a0a"
    )
      reject(400);
  }
}

export function studioHandler(origin, key, store, postgres) {
  const secure = origin.protocol === "https:";
  const cookie = secure ? "__Secure-galpi_admin" : "galpi_admin_" + origin.port;
  const hash = (id) =>
    createHmac("sha256", key)
      .update(origin.origin + " " + id)
      .digest("hex");
  let failures = 0,
    retryAfter = 0;
  return async function handle(req, path) {
    const headers = new Headers({
      "Cache-Control": "private, no-store",
      "Referrer-Policy": "same-origin",
      "X-Content-Type-Options": "nosniff",
      "Content-Security-Policy":
        "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; img-src 'self' blob:",
    });
    const send = (status, value) => Response.json(value, { status, headers });
    const redirect = (location) => {
      headers.set("Location", location);
      return new Response(null, { status: 303, headers });
    };
    const setCookie = (id, age) =>
      headers.set(
        "Set-Cookie",
        cookie +
          "=" +
          id +
          "; HttpOnly; SameSite=Strict; Path=/studio/; Max-Age=" +
          age +
          (secure ? "; Secure" : ""),
      );
    try {
      const url = new URL(req.url);
      if (url.origin !== origin.origin) reject(404);
      const token = (req.headers.get("cookie") || "")
        .split(/;\s*/)
        .find((c) => c.startsWith(cookie + "="))
        ?.slice(cookie.length + 1);
      const id = /^[0-9a-f]{64}$/.test(token) ? hash(token) : null;
      if (req.method === "POST") {
        if (req.headers.get("origin") !== origin.origin) reject(403);
        if (path === "/studio/logout") {
          if (id) await store.revoke(id);
          setCookie("", 0);
          return redirect("/studio/");
        }
        if (path === "/studio/login") {
          if (Date.now() < retryAfter) return redirect("/studio/?error=wait");
          const form = new URLSearchParams(await body(req, 1024));
          const input = Buffer.from((form.get("key") || "").trim());
          if (input.length !== key.length || !timingSafeEqual(input, key)) {
            if (++failures >= 5) {
              retryAfter = Date.now() + 30000;
              failures = 0;
            }
            return redirect("/studio/?error=key");
          }
          failures = 0;
          if (id) await store.revoke(id);
          const next = randomBytes(32).toString("hex");
          await store.issue(hash(next), Date.now() + 8 * hour);
          setCookie(next, 28800);
          return redirect("/studio/");
        }
        if (!id) reject(401);
        if (path !== "/studio/drafts") reject(404);
        if (req.headers.get("content-type") !== "application/json") reject(415);
        const raw = await body(req, postgres ? 4000000 : 24 * 1024 * 1024);
        if (!((await store.expires(id)) > Date.now())) reject(401);
        let d;
        try {
          d = JSON.parse(raw);
        } catch {
          reject(400);
        }
        validate(d);
        const saved = await store.save(d);
        if (!saved) reject(409);
        return send(200, { kind: d.kind, slug: d.slug, ...saved });
      }
      if (req.method !== "GET") reject(405);
      const expires = id ? await store.expires(id) : undefined;
      const active = expires > Date.now();
      if (path === "/studio/session") return send(200, { active, expires });
      if (path === "/studio/" && !active) {
        const error = url.searchParams.get("error");
        const message =
          error === "wait"
            ? "30초 후 다시 시도하세요."
            : error === "key"
              ? "관리자 키를 확인하세요."
              : "";
        headers.set("Content-Type", "text/html; charset=utf-8");
        return new Response(loginPage.replace("<!--error-->", message), {
          headers,
        });
      }
      if (!active) reject(401);
      if (path === "/studio/drafts") return send(200, await store.list());
      const match =
        /^\/studio\/drafts\/(posts|music|gallery)\/([a-z0-9-]{1,72})$/.exec(
          path,
        );
      if (match) {
        const draft = await store.get(match[1], match[2]);
        if (!draft) reject(404);
        return send(200, draft);
      }
      if (!["/studio/", "/studio/editor.js", "/studio/surface"].includes(path))
        reject(404);
      headers.set("X-Galpi-Storage", postgres ? "Neon" : "SQLite");
      return { editor: true, headers };
    } catch (error) {
      const status = error instanceof RequestError ? error.status : 503;
      return send(status, { error: status });
    }
  };
}
