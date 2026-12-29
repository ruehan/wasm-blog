import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { randomBytes } from "node:crypto";
import { PGlite } from "@electric-sql/pglite";
import { cloudStudio } from "../api/studio.mjs";
import { postgresStore } from "../db/postgres.mjs";

test("Vercel Studio is disabled without explicit credentials", async () => {
  const response = await cloudStudio({})(
    new Request("https://example.org/studio/"),
  );
  assert.equal(response.status, 404);
});

test("cloud Studio sessions, atomic saves and published revisions across instances", async (t) => {
  const db = new PGlite();
  t.after(() => db.close());
  for (const migration of [
    "001_studio",
    "002_draft_files",
    "003_media",
    "004_publication",
    "005_management",
  ])
    await db.exec(
      readFileSync(
        new URL("../db/migrations/" + migration + ".sql", import.meta.url),
        "utf8",
      ),
    );
  const connect = () => postgresStore(db.query.bind(db));
  const origin = "https://galpi.example.org";
  const env = {
    GALPI_ORIGIN: origin,
    GALPI_STUDIO: "1",
    GALPI_ADMIN_KEY: randomBytes(32).toString("base64url"),
    DATABASE_URL: "test",
  };
  let handle = cloudStudio(env, connect),
    cookie = "";
  const request = (path, body, from = origin) =>
    handle(
      new Request(origin + path, {
        method: body === undefined ? "GET" : "POST",
        body,
        headers: { origin: from, cookie, "content-type": "application/json" },
      }),
    );
  const login = async () => {
    const res = await request("/studio/login", "key=" + env.GALPI_ADMIN_KEY);
    assert.equal(res.status, 303);
    const header = res.headers.get("set-cookie");
    assert.match(
      header,
      /HttpOnly; SameSite=Strict; Path=\/studio\/; Max-Age=28800; Secure/,
    );
    cookie = header.split(";")[0];
  };
  assert.equal((await request("/studio/drafts")).status, 401);
  assert.equal(
    (
      await request(
        "/studio/login",
        "key=" + env.GALPI_ADMIN_KEY,
        "https://other.example.org",
      )
    ).status,
    403,
  );
  await login();
  const editor = await request("/studio/editor.js");
  assert.equal(
    await editor.text(),
    readFileSync(new URL("../web/studio.js", import.meta.url), "utf8"),
  );
  handle = cloudStudio(env, connect);
  assert.equal(
    (await (await request("/api/studio?route=session")).json()).active,
    true,
  );
  for (const path of [
    "/studio/",
    "/studio/editor.js",
    "/studio/compose.js",
    "/studio/surface",
  ]) {
    const res = await request(path);
    assert.equal(res.status, 200);
    assert.match(res.headers.get("cache-control"), /no-store/);
    assert.ok((await res.text()).length > 100);
  }
  const name = "00000000-0000-0000-0000-000000000000.png";
  const draft = {
    kind: "posts",
    slug: "hello",
    text: "# 첫 글\n![](images/" + name + ")",
    files: { [name]: "iVBORw0KGgo=" },
    revision: 0,
  };
  const save = (patch = {}) =>
    request("/studio/drafts", JSON.stringify({ ...draft, ...patch }));
  assert.equal((await save({ revision: 2 })).status, 409);
  assert.equal((await save()).status, 200);
  assert.equal((await save()).status, 409);
  await db.exec(
    "UPDATE galpi.entries SET published_at=now(),published_revision=1",
  );
  const results = await Promise.all(
    ["one", "two"].map((text) => save({ revision: 1, text, files: {} })),
  );
  assert.deepEqual(results.map((r) => r.status).sort(), [200, 409]);
  const restored = await (
    await request("/api/studio?route=drafts/posts/hello")
  ).json();
  assert.equal(restored.revision, 2);
  assert.ok(["one", "two"].includes(restored.text));
  assert.deepEqual(restored.files, {});
  const published = (await db.query("SELECT * FROM galpi.published_entries"))
    .rows[0];
  assert.equal(published.source, draft.text);
  assert.ok(!("draft_files" in published));
  assert.equal(
    (await save({ kind: "music", text: "{", files: {} })).status,
    200,
  );
  assert.equal((await save({ kind: "gallery" })).status, 200);
  assert.deepEqual(
    (await (await request("/studio/drafts/gallery/hello")).json()).files,
    draft.files,
  );
  const list = await (await request("/studio/drafts")).json();
  assert.equal(list.length, 3);
  assert.ok(
    list.every(
      (r) => typeof r.updated === "number" && !("files" in r) && !("text" in r),
    ),
  );
  assert.equal(
    (await request("/studio/drafts", "x".repeat(4000001))).status,
    413,
  );
  const photo = "00000000-1234-4567-8989-012345678abc.jpg";
  const meta = { name: photo, label: "풍경.jpg", size: 10 * 1024 * 1024 };
  const prepare = () => request("/studio/media/prepare", JSON.stringify(meta));
  const finish = () => request("/studio/media/finish", JSON.stringify(meta));
  assert.equal((await prepare()).status, 404);
  let uploaded = false;
  const path = "studio/" + photo;
  const storage = () => ({
    info: async (key) =>
      uploaded
        ? { pathname: key, size: meta.size, contentType: "image/jpeg" }
        : null,
    prepare: async (key, mime, size) => {
      assert.equal(key, path);
      assert.equal(mime, "image/jpeg");
      assert.equal(size, meta.size);
      return "https://example.org/upload";
    },
    read: async (key) => (key === path ? new Blob(["photo"]).stream() : null),
  });
  handle = cloudStudio(env, connect, storage);
  const file = "/studio/media/" + photo;
  const album = {
    kind: "gallery",
    slug: "travel",
    text: "images/" + photo,
    files: { [photo]: true },
  };
  assert.equal((await request(file)).status, 404);
  assert.equal((await save(album)).status, 409);
  assert.equal((await prepare()).status, 200);
  assert.equal((await finish()).status, 409);
  uploaded = true;
  assert.equal((await finish()).status, 200);
  assert.deepEqual(await (await prepare()).json(), { ready: true });
  const items = await (await request("/studio/media")).json();
  assert.equal(items.length, 1);
  assert.equal(items[0].label, meta.label);
  assert.deepEqual(
    await (await request("/studio/media?before=" + items[0].cursor)).json(),
    [],
  );
  assert.equal((await save(album)).status, 200);
  assert.equal((await save({ ...album, revision: 1 })).status, 200);
  assert.deepEqual(
    (await (await request("/studio/drafts/gallery/travel")).json()).files,
    album.files,
  );
  assert.equal(
    (await db.query("SELECT * FROM galpi.attachments")).rows.length,
    2,
  );
  assert.deepEqual(
    (
      await db.query(
        "SELECT draft_files FROM galpi.revisions WHERE source=$1",
        [album.text],
      )
    ).rows.map((r) => r.draft_files),
    [{}, {}],
  );
  assert.equal((await request("/studio/media/../admin.key")).status, 404);
  assert.equal(await (await request(file)).text(), "photo");
  assert.equal(
    (
      await request(
        "/studio/media/prepare",
        JSON.stringify({ ...meta, size: 33554433 }),
      )
    ).status,
    413,
  );
  const activeCookie = cookie;
  cookie = "";
  assert.equal((await request(file)).status, 401);
  assert.equal((await prepare()).status, 401);
  cookie = activeCookie;
  const first = handle;
  handle = cloudStudio(
    { ...env, GALPI_ADMIN_KEY: randomBytes(32).toString("base64url") },
    connect,
  );
  assert.equal((await request("/studio/drafts")).status, 401);
  handle = first;
  assert.equal((await request("/studio/logout", "")).status, 303);
  assert.equal((await request("/studio/drafts")).status, 401);
  await login();
  await db.exec(
    "UPDATE galpi.admin_sessions SET created_at=now()-interval '2 hours', expires_at=now()-interval '1 hour'",
  );
  assert.equal((await request("/studio/drafts")).status, 401);
});

test("Neon HTTP driver binds draft data and parses numeric results", async (t) => {
  const { neonConfig } = await import("@neondatabase/serverless");
  const { neonStore } = await import("../db/postgres.mjs");
  const previous = neonConfig.fetchFunction;
  t.after(() => {
    neonConfig.fetchFunction = previous;
  });
  neonConfig.fetchFunction = async (_url, options) => {
    const data = JSON.parse(options.body);
    assert.equal(data.params[1], "draft");
    assert.equal(data.params[3], "draft-value");
    assert.ok(!data.query.includes("draft-value"));
    return Response.json({
      fields: [
        { name: "revision", dataTypeID: 23 },
        { name: "updated", dataTypeID: 701 },
      ],
      rows: [["1", "123"]],
    });
  };
  const store = neonStore(
    "postgresql://test:test@ep-example.example.org/db?sslmode=require",
  );
  assert.deepEqual(
    await store.save({
      kind: "posts",
      slug: "draft",
      text: "draft-value",
      revision: 0,
      files: {},
    }),
    { revision: 1, updated: 123 },
  );
});

test("password login rejects the stored record and invalidates sessions on rotation", async () => {
  const { passwordRecord } = await import("../studio-password.mjs");
  const password = "cloud+writer&01";
  await assert.rejects(passwordRecord("short"));
  const record = await passwordRecord(password);
  assert.notEqual(record, await passwordRecord(password));
  const origin = "https://galpi.example.org";
  const sessions = new Map();
  const handler = (credential) =>
    cloudStudio(
      {
        GALPI_STUDIO: "1",
        DATABASE_URL: "test",
        GALPI_ORIGIN: origin,
        GALPI_ADMIN_KEY: credential,
      },
      () => ({
        issue: (id, expires) => sessions.set(id, expires),
        expires: (id) => sessions.get(id),
      }),
      () => null,
    );
  const login = (key, credential = record) =>
    handler(credential)(
      new Request(origin + "/studio/login", {
        method: "POST",
        headers: { origin },
        body: new URLSearchParams({ key }),
      }),
    );
  for (const value of [password, "scrypt-v1:bad"])
    assert.equal((await login(password, value)).status, 404);
  for (const value of [password + "x", record])
    assert.equal((await login(value)).headers.get("set-cookie"), null);
  const cookie = (await login(password)).headers
    .get("set-cookie")
    .split(";")[0];
  const active = async (credential) =>
    (
      await (
        await handler(credential)(
          new Request(origin + "/studio/session", { headers: { cookie } }),
        )
      ).json()
    ).active;
  assert.equal(await active(record), true);
  assert.equal(await active(await passwordRecord(password + "x")), false);
});
