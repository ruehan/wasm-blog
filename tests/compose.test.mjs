import test from "node:test";
import assert from "node:assert/strict";
import { parseDraft, serializeDraft } from "../web/compose.js";

test("album reordering preserves locations by file and removes orphaned metadata", () => {
  const src =
    '겨울\n바다\ndate: 2026-12-01\nimages/a.jpg | A | 해변 | 저녁\nimages/b.jpg | B | 산\nplace: {"file":"images/a.jpg","label":"부산"}';
  const album = parseDraft("gallery", src);
  album.photos.reverse();
  const parsed = parseDraft("gallery", serializeDraft("gallery", album));
  assert.equal(parsed.photos[0].name, "B");
  assert.equal(parsed.photos[1].caption, "해변 | 저녁");
  assert.equal(parsed.places.get("images/a.jpg").label, "부산");
  parsed.photos.pop();
  assert.doesNotMatch(serializeDraft("gallery", parsed), /place:|images\/a/);
  assert.throws(() => parseDraft("gallery", src + "\nplace: not-json"));
});

test("post fields preserve additional front matter and markdown", () => {
  const source =
    "---\nsection: dev\nseries: Wasm\ntag: Rust\n---\n# 첫 글\n\n## 절\n\n![그림](../images/a.png)";
  const draft = parseDraft("posts", source);
  assert.equal(serializeDraft("posts", draft), source);
  assert.throws(() => parseDraft("posts", "머리말\n# 본문"));
});

test("music blocks retain text and links when reordered", () => {
  const data = {
    title: "겨울",
    blocks: [
      { text: "노래", youtube: "https://youtu.be/abcdefghijk" },
      { text: "글\n다음 줄" },
    ],
  };
  const draft = parseDraft("music", JSON.stringify(data));
  draft.blocks.reverse();
  assert.deepEqual(
    JSON.parse(serializeDraft("music", draft)).blocks,
    data.blocks.reverse(),
  );
});
