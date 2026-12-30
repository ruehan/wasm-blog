import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

const source = readFileSync(new URL("../web/language.js", import.meta.url), "utf8");
function visit(locale, storage, href = "https://example.org/profile/?tab=art#top") {
  const document = { documentElement: {}, querySelector: () => null };
  const window = {};
  const location = { href, replace(next) { this.href = next; } };
  runInNewContext(source, {
    document, window, location, URL, localStorage: storage,
    navigator: { languages: [locale] },
  });
  return { lang: document.documentElement.lang, toggle: window.switchGalpiLanguage, location };
}

test("first visit follows browser language, explicit choice persists across pages", () => {
  const data = new Map();
  const storage = { getItem: key => data.get(key), setItem: (key, value) => data.set(key, value) };
  assert.equal(visit("en-US", storage).lang, "en");
  assert.equal(visit("ja", storage).lang, "en");
  const page = visit("ko-KR", storage);
  assert.equal(page.lang, "ko");
  assert.equal(data.size, 0);
  page.toggle();
  assert.equal(page.location.href, "https://example.org/profile/?tab=art#top");
  assert.equal(visit("ko", storage, "https://example.org/studio/").lang, "en");
  assert.equal(visit("ko", storage, "https://example.org/?lang=ko").lang, "ko");
  assert.equal(visit("ko", storage).lang, "en");
});

test("language switch works with disabled storage", () => {
  const page = visit("ko", undefined);
  page.toggle();
  assert.equal(visit("ko", undefined, page.location.href).lang, "en");
});
