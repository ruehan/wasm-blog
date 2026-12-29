import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { PGlite } from "@electric-sql/pglite";
import { postgresStore } from "../db/postgres.mjs";
import { studioHandler } from "../studio-api.mjs";

test("scheduled publication pins a snapshot, restore copies attachments, trash removes every public route", async (t) => {
  const db = new PGlite();
  t.after(() => db.close());
  for (const file of readdirSync("db/migrations").sort())
    await db.exec(readFileSync("db/migrations/" + file, "utf8"));
  const store = postgresStore(db.query.bind(db));
  const origin = new URL("https://example.org");
  const handle = studioHandler(origin, Buffer.from("test"), store, true, {});
  let cookie = "";
  async function call(path, data, status = 200) {
    const r = await handle(
      new Request(new URL("/studio/" + path, origin), {
        method: data ? "POST" : "GET",
        headers: {
          origin: origin.origin,
          cookie,
          "content-type": "application/json",
        },
        body: !data
          ? undefined
          : typeof data === "string"
            ? data
            : JSON.stringify(data),
      }),
      "/studio/" + path,
    );
    assert.equal(r.status, status, path + " " + JSON.stringify(data));
    return status === 303 ? r : await r.json();
  }
  await call("catalog", null, 401);
  await call("history/posts/a", null, 401);
  await call("manage", {}, 401);
  cookie = (await call("login", "key=test", 303)).headers
    .get("set-cookie")
    .split(";")[0];
  const doc = { kind: "posts", slug: "a" };
  const save = (revision, text, files = {}) =>
    call("drafts", { ...doc, text, revision, files });
  const state = async () => (await call("catalog"))[0];
  const current = async () => (await store.manifest(true))[0]?.source;
  const publish = async (opts = {}, status = 200) =>
    call("publication", { ...(await state()), visible: true, ...opts }, status);
  const change = async (action, options = {}, status = 200) =>
    call("manage", { ...(await state()), action, ...options }, status);
  const at = Date.now() + 3600000;
  await save(0, "# First");
  await publish({ at: 1 }, 400);
  await publish({ at });
  assert.equal(await current(), undefined);
  assert.equal((await state()).due, at);
  await change("cancel");
  await publish();
  await save(1, "# Next");
  await publish({ at });
  assert.equal(await current(), "# First");
  const scheduled = await state();
  assert.equal(scheduled.scheduled, 2);
  await save(2, "# Later");
  await change("cancel", { revision: 2 }, 409);
  assert.equal((await state()).scheduled, 2);
  await db.exec(
    "UPDATE galpi.entries SET scheduled_at=now()-interval '1 second'",
  );
  assert.equal(await current(), "# Next");
  assert.equal((await state()).published, 2);
  await change("cancel", {}, 409);
  await publish({ at });
  await change("cancel");
  assert.equal(await current(), "# Next");
  const name = "12345678-1234-1234-1234-123456789012.jpg";
  await store.register(name, "photo.jpg", 100, "image/jpeg");
  await save(3, "# Photos\n![](../images/" + name + ")", { [name]: true });
  await save(4, "# No photos");
  await change("restoreVersion", { target: 4 });
  const draft = await call("drafts/posts/a");
  assert.equal(draft.revision, 6);
  assert.equal(draft.title, "Photos");
  assert.deepEqual(draft.files, { [name]: true });
  assert.equal(await current(), "# Next");
  assert.equal((await call("history/posts/a"))[0].photos, 1);
  assert.equal((await call("history/posts/a/5")).text, "# No photos");
  await change("restoreVersion", { target: 4, revision: 5 }, 409);
  await change("restoreVersion", { target: 1 });
  await publish({ at });
  await change("trash");
  assert.equal((await state()).trashed, true);
  assert.equal((await state()).scheduled, null);
  assert.deepEqual(await call("drafts"), []);
  await call("drafts/posts/a", null, 404);
  await call(
    "drafts",
    { ...doc, revision: 7, text: "# conflict", files: {} },
    409,
  );
  assert.equal(await current(), undefined);
  await change("recover");
  assert.equal((await state()).published, null);
  assert.equal((await call("drafts/posts/a")).revision, 7);
  assert.equal(await current(), undefined);
  await publish();
  assert.equal(await current(), "# First");
});
