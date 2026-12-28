import { createServer } from "node:http";
import { readFileSync, readdirSync } from "node:fs";
const { instance } = await WebAssembly.instantiate(
  readFileSync(new URL("./dist/gateway.wasm", import.meta.url)),
);
const vm = instance.exports;
const mime = [
  "text/html; charset=utf-8",
  "text/javascript; charset=utf-8",
  "application/wasm",
  "application/octet-stream",
  "application/rss+xml; charset=utf-8",
  "image/png",
];
// Copy only public files. No request path ever reaches the filesystem.
function snapshot() {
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
createServer((req, res) => {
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
  res.end(
    Buffer.from(new Uint8Array(vm.memory.buffer, vm.response(), vm.len())),
  );
}).listen(Number(process.argv[2] ?? 4173), "127.0.0.1", function () {
  console.log("http://127.0.0.1:" + this.address().port + "/");
});
