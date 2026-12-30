import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
const gateway = readFileSync(new URL("./dist/gateway.wasm", import.meta.url));
const build = digest(gateway);
const { instance } = await WebAssembly.instantiate(gateway);
const vm = instance.exports;
export const mime = [
  "text/html; charset=utf-8",
  "text/javascript; charset=utf-8",
  "application/wasm",
  "application/octet-stream",
  "application/rss+xml; charset=utf-8",
  "image/png",
  "application/xml; charset=utf-8",
  "application/manifest+json",
  "image/svg+xml",
  "image/jpeg",
];
// Copy only public files. No request path ever reaches the filesystem.
export function snapshot(index, root = new URL("./content/", import.meta.url)) {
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
        (path === "profile.json" || path === "profile.en.json" ||
          /^music\/[^/]+\.json$/.test(path) ||
          /\.(md|png)$/.test(path) ||
          /^images\/.+\.jpe?g$/.test(path) ||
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

export function render(method, origin, url, volume = snapshot) {
  const view = Buffer.from(vm.memory.buffer);
  const length = view.write(
    method + " " + origin + " " + url,
    vm.buffer(),
    4096,
    "utf8",
  );
  if (vm.needs_volume(length)) {
    try {
      const data = volume();
      const start = vm.mount(data.length);
      Buffer.from(vm.memory.buffer).set(data, start);
    } catch {
      return { status: 503, kind: 0 };
    }
  }
  const status = vm.handle(length);
  const bytes = Buffer.from(
    new Uint8Array(vm.memory.buffer, vm.response(), vm.len()),
  );
  const body =
    url.split("?")[0] === "/sw.js"
      ? bytes.toString().replace("__BUILD__", build)
      : bytes;
  return { status, kind: vm.mime(), body };
}

export function previewDraft({ kind, slug, text }) {
  const bytes = Buffer.from(JSON.stringify([kind, slug, text]));
  const start = vm.mount(bytes.length);
  Buffer.from(vm.memory.buffer).set(bytes, start);
  const status = vm.preview_draft();
  return {
    status,
    html: Buffer.from(vm.memory.buffer, vm.response(), vm.len()).toString(),
  };
}
