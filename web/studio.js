import init, { draft_preview } from "/galpi.js";
await init();
const $ = selector => document.querySelector(selector);
const source = $("#source"), slug = $("#slug"), kind = $("#kind"), preview = $("article");
const status = $("#status"), publish = $("#publish"), download = $("#download");
const today = new Date().toLocaleDateString("sv-SE");
const templates = {
  posts: "---\ndate: "+today+"\nsection: dev\ntag: Wasm\n---\n# 새 글\n\n## 첫 번째 절\n\n여기에서 글을 시작하세요.",
  gallery: "새 앨범\n앨범을 소개해 주세요.\ndate: "+today+"\n",
  music: JSON.stringify({title:"새 큐레이션", date:today, blocks:[{text:"선곡 이야기"},{text:"곡 이름",youtube:""}]}, null, 2),
};
const extensions = {posts:".md",gallery:".txt",music:".json"};
// Keep attachments with their draft. Nothing is uploaded to the HTTP server.
const drafts = new Map(), urls = new Map();
const db = await new Promise(resolve => {
  const request = indexedDB.open("galpi-studio",1);
  request.onupgradeneeded = () => request.result.createObjectStore("drafts");
  request.onsuccess = () => resolve(request.result);
  request.onerror = () => resolve(null);
});
for (const key of Object.keys(templates)) {
  const saved = db && await new Promise(resolve => {
    const req = db.transaction("drafts").objectStore("drafts").get(key);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => resolve(null);
  });
  drafts.set(key, saved || {text:templates[key],slug:"",files:{}});
}
function filename(){return slug.value+extensions[kind.value]}
function update(save=true){
  const key=kind.value, draft=drafts.get(key);
  draft.text=source.value;
  draft.slug=slug.value;
  for (const file of Object.keys(draft.files)) {
    if(!draft.text.includes("images/"+file)) delete draft.files[file];
  }
  if(save && db){
    const tx=db.transaction("drafts","readwrite");
    tx.objectStore("drafts").put(draft,key);
    tx.onabort=()=>{status.textContent="자동 저장 실패 · 내보내기로 원문을 보관하세요."};
  }
  try {
    const html=draft_preview(key,draft.slug||"draft",draft.text);
    const fragment=document.createElement("template");
    fragment.innerHTML=html;
    for(const img of fragment.content.querySelectorAll("img")){
      const file=img.getAttribute("src").split("/").at(-2);
      if(draft.files[file]){
        if(!urls.has(file)) urls.set(file,URL.createObjectURL(draft.files[file]));
        img.src=urls.get(file);
      }
    }
    preview.replaceChildren(fragment.content);
    publish.disabled=!draft.slug || !window.showDirectoryPicker;
    status.textContent=!draft.slug?"영문 파일 이름을 입력하세요.":key+"/"+filename()+" · "+(db?"자동 저장":"이 탭에서만 유지");
    if(!window.showDirectoryPicker) status.textContent+=" · 이 브라우저에서는 내보내기를 사용하세요.";
  }catch(error){
    publish.disabled=true;
    preview.textContent=String(error);
    status.textContent=db?"초안 자동 저장 · 원문을 확인하세요.":"자동 저장 불가";
  }
  download.disabled=!draft.text;
}
function load(){
  const draft=drafts.get(kind.value);
  source.value=draft.text;
  slug.value=draft.slug;
  $("#pick").hidden=kind.value==="music";
  update(false);
}
source.disabled=false;
kind.onchange=load;
slug.oninput=source.oninput=()=>update();
preview.onclick=e=>e.preventDefault();
load();
function attach(files){
  if(kind.value==="music") return;
  const key=kind.value, draft=drafts.get(key);
  for(const file of files){
    if(file.type!=="image/png"||file.size>8388608){status.textContent="8MB 이하 PNG만 추가할 수 있습니다.";continue;}
    const id=crypto.randomUUID()+".png";
    const name=file.name.slice(0,-4).replace(/[|\[\]\n\r]/g," ");
    draft.files[id]=file;
    const text=key==="gallery"?"\nimages/"+id+" | "+name+" | 설명\n":"\n\n!["+name+"](../images/"+id+")\n\n";
    const pos=key==="gallery" || source.selectionStart===0?source.value.length:source.selectionStart;
    source.setRangeText(text,pos,pos,"end");
    update();
  }
}
$("#pick input").onchange=e=>{attach(e.target.files);e.target.value=""};
document.ondragover=e=>e.preventDefault();
document.ondrop=e=>{e.preventDefault();attach(e.dataTransfer.files)};
function exportFile(name,blob){
  const a=document.createElement("a");
  a.download=name;a.href=URL.createObjectURL(blob);a.click();
  setTimeout(()=>URL.revokeObjectURL(a.href),2000);
}
download.onclick=()=>{
  const draft=drafts.get(kind.value);
  exportFile((draft.slug||"draft")+extensions[kind.value],new Blob([draft.text],{type:"text/plain"}));
  for(const [name,file] of Object.entries(draft.files)) exportFile(name,file);
};
async function checkNew(dir,name){
  try {
    await dir.getFileHandle(name);
    throw Error("기존 파일을 보호하려면 새 이름을 선택하세요.");
  } catch(e){if(e.name!=="NotFoundError") throw e;}
}
async function writeNew(dir,name,blob){
  await checkNew(dir,name);
  const file=await dir.getFileHandle(name,{create:true});
  const stream=await file.createWritable();
  await stream.write(blob);
  await stream.close();
}
publish.onclick=async()=>{
  if(!slug.value) return;
  const key=kind.value, name=filename(), {text,files}=structuredClone(drafts.get(key));
  publish.disabled=true;
  try{
    draft_preview(key,slug.value,text);
    const root=await window.showDirectoryPicker({mode:"readwrite"});
    if(root.name!=="content") throw Error("갈피 프로젝트의 content 폴더를 선택하세요.");
    const target=await root.getDirectoryHandle(key);
    await checkNew(target,name);
    if(!confirm("content/"+key+"/"+name+" 파일을 추가합니다. 로컬 사이트 방문자에게 공개됩니다.")) return;
    if(Object.keys(files).length){
      const images=await root.getDirectoryHandle("images",{create:true});
      for(const [id,file] of Object.entries(files)){
        if(!/^[a-f0-9-]{36}\.png$/.test(id)) throw Error("사진 이름을 확인하세요.");
        await writeNew(images,id,file);
      }
    }
    await writeNew(target,name,text);
    status.textContent=name+" 발행 완료 · 데스크톱을 새로고침하세요.";
  }catch(e){status.textContent=e.name==="AbortError"?"발행 취소":e.message;}
  finally{publish.disabled=false;}
};
