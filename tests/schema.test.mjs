import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { PGlite } from "@electric-sql/pglite";

test("drafts and private originals stay out of the published views", async (t) => {
  const db = new PGlite();
  t.after(() => db.close());
  await db.exec(
    readFileSync(
      new URL("../db/migrations/001_studio.sql", import.meta.url),
      "utf8",
    ),
  );
  const published = async () =>
    (await db.query("SELECT source FROM galpi.published_entries")).rows;
  const media = async () =>
    (await db.query("SELECT * FROM galpi.published_media")).rows;
  await db.exec(`
    INSERT INTO galpi.entries(kind,slug) VALUES ('posts','first'),('gallery','first'),('music','first');
    INSERT INTO galpi.revisions(entry_id,revision,source) VALUES (1,1,'original'),(2,1,'album'),(3,1,'{');
    INSERT INTO galpi.media(original_key,public_key,mime,size_bytes)
      VALUES ('private/a','web/a','image/png',42),('private/b',NULL,'image/jpeg',33);
    INSERT INTO galpi.attachments(entry_id,revision,filename,media_id,position)
      VALUES (1,1,'a.png',1,0),(1,1,'b.jpg',2,1);
  `);
  assert.deepEqual(await published(), []);
  assert.deepEqual(await media(), []);
  await db.exec(`
    UPDATE galpi.entries SET published_revision=1,published_at=now() WHERE id=1;
    INSERT INTO galpi.revisions(entry_id,revision,source) VALUES (1,2,'editing');
  `);
  assert.deepEqual(await published(), [{ source: "original" }]);
  const files = await media();
  assert.equal(files.length, 1);
  assert.equal(files[0].public_key, "web/a");
  assert.ok(!("original_key" in files[0]) && !("exif" in files[0]));
  await assert.rejects(
    db.exec(
      "UPDATE galpi.entries SET published_revision=2,published_at=now() WHERE id=2",
    ),
    { code: "23503" },
  );
  await assert.rejects(
    db.exec(
      "INSERT INTO galpi.revisions(entry_id,revision,source) VALUES (1,2,'collision')",
    ),
    { code: "23505" },
  );
  await db.exec("UPDATE galpi.entries SET published_revision=2 WHERE id=1");
  assert.deepEqual(await published(), [{ source: "editing" }]);
  assert.deepEqual(await media(), []);
  await db.exec(
    "UPDATE galpi.entries SET published_revision=NULL,published_at=NULL",
  );
  assert.deepEqual(await published(), []);
  assert.equal(
    (await db.query("SELECT * FROM galpi.revisions")).rows.length,
    4,
  );
});
