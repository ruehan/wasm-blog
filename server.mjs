import { Readable } from "node:stream";
import { createServer } from "node:http";
import { mime, render, snapshot } from "./gateway.mjs";

let records = new Map();
const origin = new URL(
  process.env.GALPI_ORIGIN ||
    "http://127.0.0.1:" + Number(process.argv[2] ?? 4173),
);
if (!["http:", "https:"].includes(origin.protocol))
  throw new Error("Invalid GALPI_ORIGIN");
if (
  process.env.GALPI_STORAGE &&
  !["sqlite", "neon"].includes(process.env.GALPI_STORAGE)
)
  throw new Error("GALPI_STORAGE must be sqlite or neon");
const store =
  process.env.GALPI_STORAGE === "neon"
    ? (await import("./db/postgres.mjs")).neonStore(process.env.DATABASE_URL)
    : null;
const blobs = store
  ? (await import("./db/media.mjs")).privateBlobs(
      process.env.BLOB_READ_WRITE_TOKEN,
    )
  : null;
const live = store ? await import("./api/public.mjs") : null;
const serve = live?.publicSite(store, blobs, origin.origin);
const admin =
  process.env.GALPI_STUDIO === "1" && origin.hostname === "127.0.0.1"
    ? (await import("./admin.mjs")).studio(origin, undefined, store, blobs)
    : null;
createServer(async (req, res) => {
  const path = req.url.split("?")[0];
  if (live?.livePath(path)) {
    const response = await serve(path, req.method);
    res.writeHead(response.status, Object.fromEntries(response.headers));
    if (response.body)
      Readable.fromWeb(response.body)
        .on("error", () => res.destroy())
        .pipe(res);
    else res.end();
    return;
  }
  if (path.startsWith("/studio")) {
    if (!admin) return res.writeHead(404).end();
    if ((await admin(req, res, path)) !== true) return;
  }
  if (
    req.method === "GET" &&
    (path === "/volume-index" || path.startsWith("/record/"))
  ) {
    if (path === "/volume-index") {
      const index = new Map();
      try {
        snapshot(index);
      } catch {
        res.writeHead(503).end();
        return;
      }
      records = index;
      res.writeHead(200, {
        "Content-Type": "application/json",
        "Cache-Control": "no-store",
      });
      res.end(JSON.stringify(Array.from(index, ([id, b]) => [id, b.length])));
    } else {
      const data = records.get(path.slice(8));
      res.writeHead(data ? 200 : 404, {
        "Content-Type": "application/octet-stream",
        "Cache-Control": "no-store",
      });
      res.end(data);
    }
    return;
  }
  const { status, kind, body } = render(req.method, origin.origin, req.url);
  res.writeHead(status, {
    "Content-Type": mime[kind],
    "Cache-Control": "no-store",
  });
  res.end(body);
}).listen(Number(process.argv[2] ?? 4173), "127.0.0.1", function () {
  console.log("http://127.0.0.1:" + this.address().port + "/");
});
