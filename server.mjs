import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { readFileSync, readdirSync } from "node:fs";
const digest = bytes => createHash("sha256").update(bytes).digest("hex");
const gateway = readFileSync(new URL("./dist/gateway.wasm", import.meta.url));
const build = digest(gateway);
const { instance } = await WebAssembly.instantiate(gateway);
let records = new Map();
const vm = instance.exports;
const mime = [
  "text/html; charset=utf-8",
  "text/javascript; charset=utf-8",
  "application/wasm",
  "application/octet-stream",
  "application/rss+xml; charset=utf-8",
  "image/png",
  "application/xml; charset=utf-8",
  "application/manifest+json",
  "image/svg+xml",
];
// Copy only public files. No request path ever reaches the filesystem.
function snapshot(index) {
  const root = new URL("./content/", import.meta.url);
  const chunks = [];
  function append(bytes) {
    const size = Buffer.alloc(4);
    size.writeUInt32LE(bytes.length);
    chunks.push(size, bytes);
  }
  function visit(dir, prefix) {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (entry.name.startsWith(".")) continue;
      const path = prefix + entry.name;
      const file = new URL(encodeURIComponent(entry.name), dir);
      if (entry.isDirectory()) visit(new URL(file.href + "/"), path + "/");
      else if (
        entry.isFile() &&
        (path === "profile.json" ||
          /^music\/[^/]+\.json$/.test(path) ||
          /\.(md|png)$/.test(path) ||
          /^gallery\/.+\.(txt|jpe?g|png)$/i.test(path))
      ) {
        append(Buffer.from(path));
        append(readFileSync(file));
        if (index) {
          const record = Buffer.concat(chunks.slice(-4));
          index.set(digest(record), record);
        }
      }
    }
  }
  try {
    visit(root, "");
  } catch (error) {
    if (error.code !== "ENOENT" || error.syscall !== "scandir" || chunks.length)
      throw error;
  }
  return Buffer.concat(chunks);
}

const origin = new URL(process.env.GALPI_ORIGIN || "http://127.0.0.1:" + Number(process.argv[2] ?? 4173));
if (!["http:", "https:"].includes(origin.protocol)) throw new Error("Invalid GALPI_ORIGIN");
const admin = process.env.GALPI_STUDIO === "1" && origin.hostname === "127.0.0.1"
  ? (await import("./admin.mjs")).studio(origin) : null;
createServer(async (req, res) => {
  const path = req.url.split("?")[0];
  if (path.startsWith("/studio")) {
    if (!admin) return res.writeHead(404).end();
    if (await admin(req,res,path) !== true) return;
  }
  if (req.method === "GET" && (path === "/volume-index" || path.startsWith("/record/"))) {
    if (path === "/volume-index") {
      const index = new Map();
      try { snapshot(index); } catch { res.writeHead(503).end(); return; }
      records = index;
      res.writeHead(200, {"Content-Type":"application/json","Cache-Control":"no-store"});
      res.end(JSON.stringify(Array.from(index, ([id,b])=>[id,b.length])));
    } else {
      const data = records.get(path.slice(8));
      res.writeHead(data ? 200 : 404, {"Content-Type":"application/octet-stream","Cache-Control":"no-store"});
      res.end(data);
    }
    return;
  }
  const view = Buffer.from(vm.memory.buffer);
  const length = view.write(
    req.method + " " + origin.origin + " " + req.url,
    vm.buffer(),
    4096,
    "utf8",
  );
  if (vm.needs_volume(length)) {
    try {
      const data = snapshot();
      const start = vm.mount(data.length);
      Buffer.from(vm.memory.buffer).set(data, start);
    } catch {
      res.writeHead(503).end();
      return;
    }
  }
  const status = vm.handle(length);
  res.writeHead(status, {
    "Content-Type": mime[vm.mime()],
    "Cache-Control": "no-store",
  });
  const bytes = Buffer.from(new Uint8Array(vm.memory.buffer, vm.response(), vm.len()));
  res.end(path === "/sw.js" ? bytes.toString().replace("__BUILD__",build) : bytes);
}).listen(Number(process.argv[2] ?? 4173), "127.0.0.1", function () {
  console.log("http://127.0.0.1:" + this.address().port + "/");
});
