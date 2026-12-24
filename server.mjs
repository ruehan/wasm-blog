import { createServer } from "node:http";
import { readFileSync } from "node:fs";
const { instance } = await WebAssembly.instantiate(
  readFileSync(new URL("./dist/gateway.wasm", import.meta.url)),
);
const vm = instance.exports;
const mime = [
  "text/html; charset=utf-8",
  "text/javascript; charset=utf-8",
  "application/wasm",
];
createServer((req, res) => {
  const view = Buffer.from(vm.memory.buffer);
  const length = view.write(
    req.method + " " + req.url,
    vm.buffer(),
    4096,
    "utf8",
  );
  res.writeHead(vm.handle(length), {
    "Content-Type": mime[vm.mime()],
    "Cache-Control": "no-store",
  });
  res.end(view.subarray(vm.response(), vm.response() + vm.len()));
}).listen(Number(process.argv[2] ?? 4173), "127.0.0.1", function () {
  console.log("http://127.0.0.1:" + this.address().port + "/");
});
