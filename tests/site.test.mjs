import { test } from "node:test";
import assert from "node:assert/strict";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { exportSite, siteOrigin } from "../scripts/export-site.mjs";

test("use the deployment origin for previews and the production domain for releases", () => {
  const env = {
    VERCEL: "1",
    VERCEL_URL: "branch.example.org",
    VERCEL_PROJECT_PRODUCTION_URL: "blog.example.org",
  };
  assert.equal(siteOrigin(env), "https://branch.example.org");
  assert.equal(
    siteOrigin({ ...env, VERCEL_ENV: "production" }),
    "https://blog.example.org",
  );
  assert.equal(
    siteOrigin({ ...env, GALPI_ORIGIN: "https://example.org/" }),
    "https://example.org",
  );
  assert.throws(() => siteOrigin({ VERCEL: "1" }));
});

test("static site preserves public URLs and offline files without exposing Studio", (t) => {
  const root = mkdtempSync(join(tmpdir(), "galpi-site-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const content = join(root, "content");
  const output = join(root, "site");
  mkdirSync(join(content, "images"), { recursive: true });
  writeFileSync(join(content, "images/photo.jpg"), "jpeg");
  const read = (path) => readFileSync(join(output, path));
  mkdirSync(join(content, "posts"), { recursive: true });
  writeFileSync(join(content, ".secret.md"), "private");
  writeFileSync(
    join(content, "posts/first.md"),
    "# Hello\n\n본문\n\n![test](../a.png)",
  );
  writeFileSync(join(content, "a.png"), "image");
  exportSite(output, "https://example.org", pathToFileURL(content + "/"));
  const live = join(root, "live");
  exportSite(live, "https://example.org", pathToFileURL(content + "/"), true);
  assert.ok(existsSync(join(live, "index.html")));
  const shell = read("index.html").toString();
  for (const url of ["/galpi_bg.wasm", "/volume"]) {
    assert.ok(shell.includes(`rel="preload" href="${url}" as="fetch"`));
  }
  assert.match(shell, /id="boot" role="status"/);
  // Keep full-size source PNGs out of the initial desktop download.
  const wasm = read("galpi_bg.wasm");
  for (const name of ["alpine", "coast", "opal"]) {
    const png = readFileSync(new URL(`../assets/${name}.png`, import.meta.url));
    assert.equal(wasm.includes(png), false);
  }
  for (const dir of [output, live]) {
    assert.ok(existsSync(join(dir, "garage/index.html")));
    assert.ok(existsSync(join(dir, "motors/viewer.js")));
    const models = JSON.parse(readFileSync(join(dir, "motors/catalog.json")));
    assert.ok(
      models.some((car) => car.viewer === "/motors/gmr-001/viewer.html"),
    );
    assert.ok(
      models.some((car) => car.viewer === "/motors/rally-japan/viewer.html"),
    );
    const elantra = "/motors/elantra-n-tcr/viewer.html";
    assert.ok(models.some((car) => car.viewer === elantra));
    for (const car of models) {
      assert.ok(car.photos.length);
      assert.ok(existsSync(join(dir, car.cover)));
      if (car.viewer) {
        const viewer = readFileSync(join(dir, car.viewer), "utf8");
        assert.doesNotMatch(viewer, /\.blend["']|offline\.html/i);
        const gmr = car.viewer === "/motors/gmr-001/viewer.html";
        if (car.viewer === elantra) {
          const entries = ["831", "105", "33"];
          for (const number of entries) {
            assert.ok(viewer.includes(`data-car="${number}"`));
            assert.ok(car.files.includes(`/motors/elantra-n-tcr/web/${number}.bin`));
          }
          assert.deepEqual(
            car.photos.map(({ src }) => src),
            entries.flatMap((number) =>
              ["Front", "Side", "Rear", "High"].map(
                (angle) => `/motors/elantra-n-tcr/web/${number}-${angle}.webp`,
              ),
            ),
          );
        } else {
          assert.equal(car.photos.length, gmr ? 8 : 4);
        }
        if (gmr) {
          for (const prefix of ["LM", "S"]) {
            for (const angle of ["Front", "Side", "Rear", "High"]) {
              const key = prefix + "-" + angle;
              assert.ok(
                car.photos.some((photo) =>
                  photo.src.endsWith("/" + key + ".png"),
                ),
              );
              assert.ok(
                car.files.includes("/motors/gmr-001/web/" + key + ".jpg"),
              );
            }
          }
          assert.match(viewer, /id="season"/);
          assert.match(viewer, /id="lemans"/);
        }
        assert.equal(car.views.length, car.photos.length);
        const environment = car.viewer === elantra ? "track.bin" : "Park.bin";
        assert.ok(existsSync(join(dir, car.viewer.replace("viewer.html", "web/" + environment))));
        for (const path of car.files) assert.ok(existsSync(join(dir, path)));
      }
      assert.ok(existsSync(join(dir, car.model)));
      for (const { src, thumb } of car.photos) {
        assert.ok(existsSync(join(dir, src)));
        assert.ok(existsSync(join(dir, thumb)));
      }
    }
  }
  for (const path of [
    "volume",
    "volume-index",
    "read",
    "feed.xml",
    "sitemap.xml",
    "posts",
    "record",
    "preview",
    "media",
  ])
    assert.ok(
      !existsSync(join(live, path)),
      path + " must reach the live handler",
    );
  assert.match(
    read("posts/first/index.html").toString(),
    /https:\/\/example.org\/preview\/posts\/first\/card.png/,
  );
  assert.match(read("read/posts/first/index.html").toString(), /<h1>Hello/);
  assert.ok(read("read/posts/first/index.html").includes('src="/media/a.png"'));
  assert.equal(read("preview/posts/first/card.png")[0], 137);
  assert.equal(read("media/images/photo.jpg").toString(), "jpeg");
  assert.equal(read("media/a.png").toString(), "image");
  assert.match(read("feed.xml").toString(), /Hello/);
  assert.doesNotMatch(read("sw.js").toString(), /__BUILD__/);
  const records = JSON.parse(read("volume-index")).map(([id]) =>
    read("record/" + id),
  );
  assert.deepEqual(Buffer.concat(records), read("volume"));
  assert.ok(!read("volume").includes("private"));
  for (const path of ["studio", ".galpi", "gateway.wasm", "server.mjs"])
    assert.ok(!existsSync(join(output, path)));
});
