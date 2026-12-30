import { cpSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { render, snapshot } from "../gateway.mjs";

export function siteOrigin(env) {
  const host =
    (env.VERCEL_ENV === "production" && env.VERCEL_PROJECT_PRODUCTION_URL) ||
    env.VERCEL_URL;
  const url = new URL(
    env.GALPI_ORIGIN || (host ? "https://" + host : "http://127.0.0.1:4173"),
  );
  if (
    !["http:", "https:"].includes(url.protocol) ||
    (env.VERCEL && url.protocol !== "https:")
  )
    throw new Error("Set GALPI_ORIGIN to the public HTTPS origin");
  return url.origin;
}

// Use one immutable snapshot for the desktop, offline cache, reader and metadata.
export function exportSite(output, origin, content, live = false) {
  const records = new Map();
  const volume = snapshot(records, content);
  function save(url, data) {
    const path = decodeURIComponent(url.slice(1));
    if (
      path.split("/").some((part) => part.startsWith(".")) ||
      path.includes("\\") ||
      /^studio(\/|$)/i.test(path)
    )
      throw new Error("Reserved output path: " + url);
    const file = join(output, path, url.endsWith("/") ? "index.html" : "");
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, data, { flag: "wx" });
  }
  function page(url) {
    const { status, body, kind } = render("GET", origin, url, () => volume);
    if (status !== 200) throw new Error(url + " failed: " + status);
    // The local gateway uses directory-style image URLs. Static files have no trailing slash.
    const data =
      kind === 0
        ? body
            .toString()
            .replaceAll(/(src="\/media\/[^"]+\.(?:png|jpe?g))\/"/g, '$1"')
        : body;
    save(url, data);
    return data;
  }
  for (const path of [
    "/language.js", "/host.js",
    "/scene.js",
    "/circuit.js",
    "/galpi.js",
    "/galpi_bg.wasm",
    "/galpi.svg",
    "/sw.js",
    "/manifest.webmanifest",
  ])
    page(path);
  page("/garage/");
  cpSync(new URL("../dist/atlas", import.meta.url), join(output, "atlas"), {recursive:true});
  cpSync(new URL("../dist/motors", import.meta.url), join(output, "motors"), {
    recursive: true,
  });
  if (live) {
    for (const path of [
      "/",
      "/dev/",
      "/profile/",
      "/timeline/",
      "/gallery/",
      "/music/",
      "/projects/",
    ])
      page(path);
    return;
  }
  page("/feed.xml");
  save("/volume", volume);
  save(
    "/volume-index",
    JSON.stringify(Array.from(records, ([id, data]) => [id, data.length])),
  );
  for (const [id, data] of records) {
    save("/record/" + id, data);
    const end = 4 + data.readUInt32LE(0);
    const path = data.toString("utf8", 4, end);
    if (/\.(png|jpe?g)$/.test(path))
      save("/media/" + encodeURIComponent(path), data.subarray(end + 4));
  }
  const sitemap = page("/sitemap.xml").toString();
  for (const [, location] of sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)) {
    const path = location.slice(origin.length);
    const html = page(path);
    if (html.includes('property="og:image"'))
      page("/preview" + path + "card.png");
    if (html.includes("<noscript>")) page("/read" + path);
  }
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const output = fileURLToPath(new URL("../dist/site", import.meta.url));
  rmSync(output, { recursive: true, force: true });
  exportSite(
    output,
    siteOrigin(process.env),
    undefined,
    Boolean(process.env.DATABASE_URL),
  );
}
