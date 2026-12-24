// Development transport on loopback. The same import-free module runs on both sides.
import {readFileSync} from "node:fs";
import {createServer} from "node:http";
const page = readFileSync(new URL("./galpi-os.html", import.meta.url));
const base64 = page.toString().match(/const binary = "([^"]+)";/)[1];
const module = new WebAssembly.Module(Buffer.from(base64, "base64"));
const vm = new WebAssembly.Instance(module).exports;
const bytes = Buffer.from(vm.memory.buffer);
const copy = (pos, data, max) => {
  const n = bytes.write(data, pos, max, "utf8");
  bytes[pos+n] = 0;
};
const string = pos => bytes.toString("utf8",pos,bytes.indexOf(0,pos));
page.copy(bytes,vm.document());
const server = createServer((req,res)=>{
  copy(vm.method(),req.method,31);
  copy(vm.buffer(),req.url,2048);
  const status=vm.handle(page.length);
  const payload=Buffer.from(bytes.subarray(vm.response(),vm.response()+vm.length()));
  res.writeHead(status,{"Content-Type":string(vm.mime()),"Cache-Control":"no-store"});
  res.end(payload);
});
server.listen(Number(process.argv[2] ?? 0),"127.0.0.1",()=>{
  console.log("http://127.0.0.1:"+server.address().port+"/");
});
