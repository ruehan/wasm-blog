import { test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { studio } from "../admin.mjs";

test("private studio sessions and durable draft revisions", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "galpi-test-"));
  const root = pathToFileURL(dir + "/");
  let handler;
  const server = createServer(async (req, res) => {
    if ((await handler(req, res, req.url)) === true) res.end("editor");
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(() => {
    server.close();
    rmSync(dir, { recursive: true, force: true });
  });
  const origin = new URL("http://127.0.0.1:" + server.address().port);
  handler = studio(origin, root);
  let cookie = "";
  const request = (path, body, from = origin.origin) =>
    fetch(origin + "studio/" + path, {
      method: body === undefined ? "GET" : "POST",
      redirect: "manual",
      body,
      headers: {
        Origin: from,
        Cookie: cookie,
        "Content-Type": "application/json",
      },
    });
  async function login() {
    const key = readFileSync(new URL("admin.key", root), "utf8").trim();
    const logged = await request("login", "key=" + key);
    assert.equal(logged.status, 303);
    const header = logged.headers.get("set-cookie");
    assert.match(header, /HttpOnly; SameSite=Strict; Path=\/studio\//);
    cookie = header.split(";")[0];
  }
  assert.equal((await request("drafts")).status, 401);
  assert.equal((await request("editor.js")).status, 401);
  assert.equal((await request("surface")).status, 401);
  assert.equal(
    (await request("login", "key=wrong")).headers.get("set-cookie"),
    null,
  );
  await login();
  assert.equal(await (await request("")).text(), "editor");
  assert.equal(await (await request("surface")).text(), "editor");
  assert.deepEqual(await (await request("drafts")).json(), []);
  const draft = {
    kind: "posts",
    slug: "hello",
    revision: 0,
    text: "# 첫 글",
    files: {},
  };
  const save = (changes = {}, from) =>
    request("drafts", JSON.stringify({ ...draft, ...changes }), from);
  assert.equal((await save({}, "https://example.org")).status, 403);
  assert.equal((await save({ slug: "../x" })).status, 400);
  assert.equal((await save({ files: { "file.png": "bad" } })).status, 400);
  assert.equal((await (await save()).json()).revision, 1);
  assert.equal((await save()).status, 409);
  assert.equal((await save({ revision: 1, text: "수정" })).status, 200);
  assert.equal((await save({ revision: 1, text: "충돌" })).status, 409);
  assert.equal((await save({ kind: "music", text: "{" })).status, 200);
  assert.equal((await save({ kind: "gallery", text: "앨범" })).status, 200);
  const list = await (await request("drafts")).json();
  assert.equal(list.length, 3);
  assert(list.every((entry) => !("files" in entry) && !("text" in entry)));
  handler = studio(origin, root);
  assert.equal((await request("drafts")).status, 401);
  await login();
  const restored = await (await request("drafts/posts/hello")).json();
  assert.equal(restored.text, "수정");
  assert.equal(restored.revision, 2);
  assert.equal((await request("logout", "")).status, 303);
  assert.equal((await request("drafts/posts/hello")).status, 401);
  assert.equal((await save()).status, 401);
});
