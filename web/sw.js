// The gateway build fingerprint changes when the shell or Wasm changes.
const version = "galpi-shell-__BUILD__";
const store = "galpi-pages-v1";
const core = ["/", "/language.js", "/host.js", "/scene.js", "/circuit.js", "/galpi.js", "/galpi_bg.wasm", "/manifest.webmanifest", "/galpi.svg"];
self.addEventListener("install", event => event.waitUntil((async () => {
  const cache = await caches.open(version);
  await cache.addAll(core);
  const pages = await caches.open(store);
  if (!await pages.match("/volume")) await volume(pages);
})()));
self.addEventListener("activate", event => event.waitUntil((async () => {
  for(const key of await caches.keys()){
    if(key.startsWith("galpi-shell-") && key!==version) await caches.delete(key);
  }
  await self.clients.claim();
})()));
// Each hash represents one complete length-prefixed file record. Keep the
// last complete volume until every changed record has arrived.
async function volume(cache) {
  const old = await cache.match("/volume");
  try {
    const index = await fetch("/volume-index");
    if(!index.ok) throw Error();
    const hashes = await index.json();
    const prior = JSON.parse(old?.headers.get("X-Galpi-Index") || "[]");
    if(old && JSON.stringify(prior)===JSON.stringify(hashes)) return old;
    const records = new Map();
    if(old && prior.length){
      const data = await old.clone().blob();
      let pos = 0;
      for(const [hash, length] of prior){
        records.set(hash,data.slice(pos,pos+length));
        pos+=length;
      }
    }
    const parts = await Promise.all(hashes.map(async ([hash,len])=>{
      if(records.has(hash)) return records.get(hash);
      const res = await fetch("/record/"+hash);
      const piece = await res.blob();
      if(!res.ok || piece.size!==len) throw Error();
      return piece;
    }));
    const result = new Response(new Blob(parts),{headers:{"X-Galpi-Index":JSON.stringify(hashes)}});
    await cache.put("/volume",result.clone());
    return result;
  }catch{
    return old || fetch("/volume");
  }
}
self.addEventListener("fetch", event=>{
  const request=event.request, url=new URL(request.url), path=url.pathname;
  if(request.method!=="GET" || url.origin!==location.origin || path.startsWith("/studio"))return;
  if(core.includes(path)){
    event.respondWith(caches.open(version).then(async c=>(await c.match(path)) || fetch(request)));
  }else if(path==="/volume"){
    event.respondWith(caches.open(store).then(volume).catch(()=>fetch(request)));
  }else if(request.mode==="navigate" || path.startsWith("/media/")){
    event.respondWith((async()=>{
      const cache=await caches.open(store);
      try{
        const res=await fetch(request);
        if(res.ok) await cache.put(path,res.clone()).catch(()=>{});
        else if(res.status===404) await cache.delete(path);
        return res;
      }catch{
        const saved=await cache.match(path);
        if(saved)return saved;
        if(request.mode==="navigate" && !path.startsWith("/read/"))return caches.match("/");
        return Response.error();
      }
    })());
  }
});
