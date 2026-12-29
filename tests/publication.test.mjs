import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { PGlite } from "@electric-sql/pglite";
import sharp from "sharp";
import { cloudStudio } from "../api/studio.mjs";
import { digest, record } from "../publication.mjs";
import { publicSite } from "../api/public.mjs";
import { postgresStore } from "../db/postgres.mjs";

test("publish, revise and withdraw without rebuilding or disclosing originals", async (t) => {
  const db = new PGlite();
  t.after(() => db.close());
  for (const file of [
    "001_studio",
    "002_draft_files",
    "003_media",
    "004_publication",
    "005_management",
  ])
    await db.exec(
      readFileSync(
        new URL("../db/migrations/" + file + ".sql", import.meta.url),
        "utf8",
      ),
    );
  const store = postgresStore(db.query.bind(db));
  const origin = "https://galpi.example.org",
    key = "x".repeat(43);
  const objects = new Map();
  const blobs = {
    read: async (name) =>
      objects.has(name) ? new Blob([objects.get(name)]).stream() : null,
    derivative: async (name, bytes) => objects.set(name, bytes),
  };
  const serve = publicSite(store, blobs, origin);
  const admin = cloudStudio(
    {
      GALPI_STUDIO: "1",
      GALPI_ORIGIN: origin,
      GALPI_ADMIN_KEY: key,
      DATABASE_URL: "test",
    },
    () => store,
    () => blobs,
  );
  let cookie = "";
  const post = (path, data) =>
    admin(
      new Request(origin + "/studio/" + path, {
        method: "POST",
        headers: { origin, cookie, "content-type": "application/json" },
        body: typeof data === "string" ? data : JSON.stringify(data),
      }),
    );
  const release = (changes = {}) =>
    post("publication", {
      kind: "posts",
      slug: "first",
      revision: 1,
      published: null,
      visible: true,
      ...changes,
    });
  assert.equal((await release()).status, 401);
  cookie = (await post("login", "key=" + key)).headers
    .get("set-cookie")
    .split(";")[0];
  const draft = {
    kind: "posts",
    slug: "first",
    text: "# Hello\n\narticle",
    revision: 0,
    files: {},
  };
  await store.save(draft);
  assert.equal((await serve("/posts/first/")).status, 404);
  assert.equal((await release()).status, 200);
  assert.equal((await release()).status, 409);
  const text = async (path) => (await serve(path)).text();
  for (const url of [
    "/posts/first/",
    "/read/posts/first/",
    "/feed.xml",
    "/volume",
  ])
    assert.match(await text(url), /Hello/);
  assert.match(await text("/sitemap.xml"), /posts\/first/);
  assert.equal((await serve("/preview/posts/first/card.png")).status, 200);
  const first = digest(record("posts/first.md", Buffer.from(draft.text)));
  const published = await (await serve("/volume-index")).json();
  assert.ok(published.some(([hash]) => hash === first));
  assert.match(await text("/record/" + first), /Hello/);
  await store.save({ ...draft, revision: 1, text: "# Second" });
  assert.match(await text("/volume"), /Hello/);
  assert.equal((await release({ published: 1 })).status, 409);
  assert.equal((await release({ revision: 2, published: 1 })).status, 200);
  assert.equal((await serve("/record/" + first)).status, 404);
  assert.match(await text("/volume"), /Second/);
  assert.equal(
    (await release({ revision: 2, published: 2, visible: false })).status,
    200,
  );
  assert.equal((await serve("/posts/first/")).status, 404);
  assert.doesNotMatch(await text("/volume"), /Second/);
  assert.equal((await store.get("posts", "first")).revision, 2);
  const music = { ...draft, kind: "music", text: "{" };
  await store.save(music);
  assert.equal((await release({ kind: "music" })).status, 422);
  await store.save({
    ...music,
    revision: 1,
    text: JSON.stringify({
      title: "Music",
      blocks: [{ text: "Song", youtube: "https://youtu.be/abcdefghijk" }],
    }),
  });
  assert.equal((await release({ kind: "music", revision: 2 })).status, 200);
  assert.match(await text("/music/first/"), /Music/);
  const name = "00000000-0000-0000-0000-000000000000.jpg";
  const img = await sharp({
    create: { width: 30, height: 60, channels: 3, background: "red" },
  })
    .withMetadata({ orientation: 6 })
    .jpeg()
    .toBuffer();
  objects.set("studio/" + name, img);
  await store.register(name, "Private name", img.length, "image/jpeg");
  const album = {
    ...draft,
    kind: "gallery",
    text:
      "Trip\nDescription\nimages/" +
      name +
      " | View | Beach\nplace: " +
      JSON.stringify({
        file: "images/" + name,
        mode: "city",
        lat: 37.566,
        lng: 126.9784,
        label: "Seoul",
        country: "KR",
        taken: "",
      }),
    files: { [name]: true },
  };
  await store.save(album);
  const media = "/media/images/" + name + "/";
  assert.equal((await serve(media)).status, 404);
  assert.equal((await release({ kind: "gallery" })).status, 200);
  const publicImage = Buffer.from(await (await serve(media)).arrayBuffer());
  const info = await sharp(publicImage).metadata();
  assert.equal(info.exif, undefined);
  assert.equal(info.width, 60);
  assert.match(await text("/gallery/first/"), /Trip/);
  assert.match(await text("/volume"), /"label":"Seoul"/);
  const index = await (await serve("/volume-index")).json();
  const parts = [];
  for (const [hash, size] of index) {
    const data = Buffer.from(
      await (await serve("/record/" + hash)).arrayBuffer(),
    );
    assert.equal(size, data.length);
    parts.push(data);
  }
  assert.deepEqual(
    Buffer.concat(parts),
    Buffer.from(await (await serve("/volume")).arrayBuffer()),
  );
  assert.equal(
    (await release({ kind: "gallery", visible: false, published: 1 })).status,
    200,
  );
  assert.equal((await serve(media)).status, 404);
  assert.equal((await serve("/studio/surface")).status, 404);
});
