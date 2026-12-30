const uiText = (ko, en) => globalThis.document?.documentElement?.lang === "en" ? en : ko;
// Browser device adapter. Layout, hit testing, shortcuts and drawing live in Rust.
import { wallpaper } from "/circuit.js";
import "/language.js";
import init, { Desktop, set_english } from "/galpi.js";
let boot = document.getElementById("boot");
function finishBoot() {
  const cover = boot;
  boot = null;
  if (reduced.matches || !cover.animate) return cover.remove();
  cover.animate([{opacity:1}, {opacity:0}], {duration:240, easing:"ease-out"})
    .finished.finally(() => cover.remove());
}
const [{ memory }, volume] = await Promise.all([
  init(),
  fetch("/volume").then((response) => {
    if (!response.ok) throw new Error("Volume unavailable");
    return response.arrayBuffer();
  }),
]).catch(error => {
  if (boot) boot.textContent = uiText("Galpi OS를 불러오지 못했습니다. 새로고침해 주세요.", "Galpi OS could not load. Please refresh.");
  throw error;
});
const root = document.querySelector("main");
let canvas = root.querySelector("canvas");
const overlay = root.querySelector("div");
// Native keyboard and IME bridge. The guest owns the text and its presentation.
const input = document.createElement("input");
input.tabIndex = -1;
input.autocomplete = "off";
input.setAttribute("aria-label", uiText("텍스트 입력", "Text input"));
input.style.cssText =
  "position:fixed;left:0;top:0;width:1px;opacity:0;pointer-events:none;font-size:16px";
root.append(input);
input.onpaste = (e) => {
  if (!os.music_editing()) return;
  e.preventDefault();
  for (const ch of e.clipboardData
    .getData("text/plain")
    .replace(/\r\n?/g, "\n"))
    os.key(ch, false);
  wake();
};
function commitInput() {
  if (!input.value) return;
  for (const ch of input.value) os.key(ch, false);
  input.value = "";
  wake();
}
input.oninput = (event) => {
  if (!event.isComposing) commitInput();
};
// Chromium can send the final input while isComposing is still true.
input.addEventListener("compositionend", commitInput);
input.onbeforeinput = (event) => {
  if (!event.isComposing && event.inputType === "deleteContentBackward") {
    event.preventDefault();
    os.key("Backspace", false);
    wake();
  }
};
function syncKeyboard() {
  if (os.accepts_text()) input.focus({ preventScroll: true });
  else input.blur();
}
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
set_english(document.documentElement.lang === "en");
const os = new Desktop(
  location.pathname,
  new Uint8Array(volume),
  reduced.matches,
);
os.visit_section(location.hash);
os.webgpu_api(Boolean(navigator.gpu));
const updateCircuit = wallpaper(root, os, wake);
let cpu = canvas.getContext("2d", { alpha: true }),
  gpu = null,
  scheduled = false,
  last = os.address();

// The guest owns the scene. Only new texture data and compact instance
// records cross the worker boundary, never a full RGBA frame.
let generation = -1,
  inFlight = 0,
  starting = true;
function submit(width, height) {
  const commands = os.gpu_commands(),
    surfaces = os.gpu_layers();
  const images = os.gpu_images();
  const [ptr, side, start, end, version] = os.gpu_masks();
  const bytes = new Uint8Array(memory.buffer);
  const mask = bytes.slice(ptr + start * side, ptr + end * side);
  const transfer = [commands.buffer, surfaces.buffer, mask.buffer];
  const uploads = [];
  for (let i = 0; i < images.length; i += 4) {
    const [key, address, w, h] = images.subarray(i, i + 4);
    const rgba = bytes.slice(address, address + w * h * 4);
    uploads.push([key, w, h, rgba]);
    transfer.push(rgba.buffer);
  }
  gpu.postMessage(
    {
      width,
      height,
      scale: width / os.logical_width(),
      blurSize: os.blur_size(),
      commands,
      surfaces,
      uploads,
      masks: [side, start, end, version, mask],
      reset: generation === -1,
    },
    transfer,
  );
  generation = 0;
  inFlight++;
}
function begin() {
  starting = false;
  resize();
  clock();
  wake();
}
function connect() {
  if (!navigator.gpu || !canvas.transferControlToOffscreen || !window.Worker) {
    begin();
    return;
  }
  let worker, timer;
  function fallback(error) {
    if (!starting && gpu !== worker) return;
    console.warn("Using Canvas 2D", error);
    clearTimeout(timer);
    worker?.terminate();
    if (starting) {
      begin();
      return;
    }
    gpu = null;
    inFlight = 0;
    const replacement = canvas.cloneNode();
    canvas.replaceWith(replacement);
    canvas = replacement;
    cpu = canvas.getContext("2d", { alpha: true });
    generation = -1;
    os.gpu_mode(false);
    wake();
  }
  try {
    const next = canvas.cloneNode();
    const target = next.transferControlToOffscreen();
    worker = new Worker("/scene.js", { name: "Galpi WebGPU" });
    worker.onerror = (e) => fallback(e.message);
    worker.onmessage = ({ data }) => {
      if (data.error) {
        fallback(data.error);
        return;
      }
      if (data.ready) {
        clearTimeout(timer);
        gpu = worker;
        canvas.replaceWith(next);
        canvas = next;
        cpu = null;
        os.gpu_mode(true);
        begin();
      } else if (data.done) {
        if (boot) finishBoot();
        inFlight--;
        if (os.pending()) wake();
      }
    };
    timer = setTimeout(() => fallback("GPU initialization timeout"), 3000);
    worker.postMessage({ canvas: target }, [target]);
  } catch (error) {
    fallback(error);
  }
}
function surfaceData(index, w, h) {
  const ptr = index === 0 ? os.pixels() : os.surface_pixels(index - 1);
  let data = new Uint8ClampedArray(memory.buffer, ptr, w * h * 4);
  if (index || os.circuit_state()) {
    // tiny-skia stores premultiplied RGBA. ImageData uses straight alpha.
    data = data.slice();
    for (let j = 3; j < data.length; j += 4) {
      const alpha = data[j];
      if (alpha === 255 || !alpha) continue;
      for (let k = j - 3; k < j; k++) data[k] = (data[k] * 255) / alpha;
    }
  }
  return data;
}
let cached = [];
function drawCPU(w, h, items, damage, fresh) {
  if (items.length === 1) {
    cached = [];
    const image = new ImageData(surfaceData(0, w, h), w, h);
    cpu.putImageData(image, 0, 0, ...(damage || [0, 0, w, h]));
    return;
  }
  if (fresh || cached.length !== items.length) {
    cached = items.map(([width, height], index) => {
      const layer = document.createElement("canvas");
      layer.width = width;
      layer.height = height;
      const data = surfaceData(index, width, height);
      layer
        .getContext("2d")
        .putImageData(new ImageData(data, width, height), 0, 0);
      return layer;
    });
  }
  cpu.clearRect(0, 0, w, h);
  for (const [i, [width, height, x, y, scale, opacity]] of items.entries()) {
    cpu.globalAlpha = opacity;
    cpu.drawImage(cached[i], x, y, width * scale, height * scale);
  }
  cpu.globalAlpha = 1;
}
function present() {
  const w = os.width(),
    h = os.height();
  if (gpu) {
    submit(w, h);
  } else {
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
      generation = -1;
    }
    const meta = os.surfaces();
    const items = [[w, h, 0, 0, 1, 1]];
    for (let i = 0; i < meta.length; i += 6)
      items.push(meta.subarray(i, i + 6));
    const next = os.surface_generation();
    const fresh = next !== generation;
    const damage = fresh
      ? [0, 0, w, h]
      : items.length === 1
        ? os.damage()
        : null;
    drawCPU(w, h, items, damage, fresh);
    generation = next;
  }
  const description = os.description();
  if (canvas.getAttribute("aria-label") !== description)
    canvas.setAttribute("aria-label", description);
}
function controls() {
  const count = os.count();
  while (overlay.childElementCount > count) overlay.lastChild.remove();
  for (let i = 0; i < count; i++) {
    let button = overlay.children[i];
    if (!button) {
      button = document.createElement("button");
      button.onfocus = () => {
        os.highlight(i);
        wake();
      };
      button.onblur = () => {
        os.highlight(-1);
        wake();
      };
      button.onclick = () => {
        os.activate(i);
        syncKeyboard();
        openLink();
        wake();
      };
      overlay.append(button);
    }
    button.setAttribute("aria-label", os.label(i));
    const shortcut = os.key_hint(i);
    if (shortcut) button.setAttribute("aria-keyshortcuts", shortcut);
    else button.removeAttribute("aria-keyshortcuts");
    const [x, y, w, h] = os.bounds(i);
    Object.assign(button.style, {
      left: x * 100 + "%",
      top: y * 100 + "%",
      width: w * 100 + "%",
      height: h * 100 + "%",
    });
  }
}
let saveTimer, toastTimer, toastId = 0;
const statusLine = root.querySelector('[role="status"]');
function syncToast() {
  const id = os.toast_id();
  if (id === toastId) return;
  toastId = id;
  clearTimeout(toastTimer);
  statusLine.textContent = id ? os.toast_text() : "";
  if (id) toastTimer = setTimeout(() => {
    os.dismiss_toast(id);
    wake();
  }, os.toast_delay());
}
function saveSession() {
  clearTimeout(saveTimer);
  if (display) os.save_session();
}
function draw(now) {
  scheduled = false;
  if (os.take_language_change()) {
    saveSession();
    window.switchGalpiLanguage();
    return;
  }
  if (starting || inFlight >= 2) return;
  if (os.frame(now)) {
    syncToast();
    mediaCommand();
    const level = os.brightness();
    const filter = level === 100 ? "" : `brightness(${level}%)`;
    if (canvas.style.filter !== filter) canvas.style.filter = filter;
    updateCircuit(filter);
    present();
    if (boot && !gpu) finishBoot();
    controls();
    updateEditor();
    updateGarage();
    updateAtlas();
    if (!os.pending() && !document.hidden) {
      clearTimeout(saveTimer);
      saveTimer = setTimeout(saveSession, 600);
    }
    if (last !== os.address()) {
      last = os.address();
      history.pushState(null, "", last);
    }
  }
  if (os.pending()) wake();
}
function wake() {
  if (!scheduled) {
    scheduled = true;
    requestAnimationFrame(draw);
  }
}
let display;
function resize(entry) {
  if (starting) return;
  const ratio = devicePixelRatio;
  const rect = entry?.contentRect ?? root.getBoundingClientRect();
  const width = Math.round(rect.width * ratio);
  const height = Math.round(rect.height * ratio);
  if (!width || !height) return;
  if (
    display?.width === width &&
    display.height === height &&
    display.ratio === ratio
  )
    return;
  display = { width, height, ratio };
  generation = -1;
  os.resize(width / ratio, height / ratio, ratio);
  wake();
}
// Changing monitors or browser zoom can change DPR without a CSS resize.
function watchDensity() {
  const query = matchMedia(`(resolution: ${devicePixelRatio}dppx)`);
  query.addEventListener(
    "change",
    () => {
      watchDensity();
      resize();
    },
    { once: true },
  );
}
function point(e) {
  const box = root.getBoundingClientRect();
  return [
    ((e.clientX - box.left) * os.logical_width()) / box.width,
    ((e.clientY - box.top) * os.logical_height()) / box.height,
  ];
}
root.onwheel = (e) => {
  clearTimeout(hoverTimer);
  os.wheel(...point(e), e.deltaY * (e.deltaMode === 1 ? 16 : 1));
  if (os.pending()) wake();
};
let copyTimer;
// Browser media adapter. Only files explicitly selected in this tab have URLs.
const localAudio = [];
let audio, audioURL;
function releaseAudio() {
  const previous = audio;
  audio = undefined;
  previous?.pause();
  if (audioURL) URL.revokeObjectURL(audioURL);
  audioURL = undefined;
}
function mediaCommand() {
  const cmd = os.media_command();
  if (!cmd) return;
  if (cmd === -4) {
    releaseAudio();
    localAudio.length = 0;
  } else if (cmd === -1) {
    const picker = document.createElement("input");
    picker.type = "file";
    picker.accept = "audio/*";
    picker.multiple = true;
    picker.onchange = () => {
      const files = Array.from(picker.files);
      localAudio.push(...files);
      os.media_files(JSON.stringify(files.map(f => f.name)));
      mediaCommand();
      wake();
    };
    picker.click();
  } else if (cmd === -2) audio?.pause();
  else if (cmd === -3 && audio) audio.play().catch(audio.onerror);
  else if (cmd > 0 && localAudio[cmd - 1]) {
    releaseAudio();
    const current = audio = new Audio();
    const report = state => {
      if (audio !== current) return;
      os.media_status(cmd - 1, state, current.currentTime, current.duration);
      mediaCommand();
      if (os.pending()) wake();
    };
    current.ontimeupdate = current.onplaying = current.onpause = () =>
      report(current.paused ? 0 : 1);
    current.onended = () => report(2);
    current.onerror = () => report(-1);
    current.src = audioURL = URL.createObjectURL(localAudio[cmd - 1]);
    current.play().catch(current.onerror);
  }
}
let codeTimer;
function openLink() {
  mediaCommand();
  const code = os.take_code();
  if(code){
    const manual = () => {os.reset_copy();os.code_result(false);window.prompt(uiText("코드 복사", "Copy code"),code);wake();};
    if(navigator.clipboard) navigator.clipboard.writeText(code).then(() => { os.code_result(true); wake(); }, manual);
    else manual();
    clearTimeout(codeTimer);
    codeTimer=setTimeout(()=>{os.reset_copy();wake();},1600);
  }
  const path = os.take_share();
  if (path) {
    const url = new URL(path, location.origin).href;
    const done = ok => {
      os.copy_result(path, ok);
      wake();
      clearTimeout(copyTimer);
      copyTimer = setTimeout(() => { os.copy_result("", false); wake(); }, 1700);
      if (!ok) window.prompt(uiText("링크 복사", "Copy link"), url);
    };
    if (navigator.clipboard) navigator.clipboard.writeText(url).then(() => done(true), () => done(false));
    else done(false);
  }
  const mix = os.take_mix_export();
  if (mix) {
    let file;
    try {
      file = URL.createObjectURL(new Blob([mix], { type: "application/json" }));
      const a = document.createElement("a");
      a.href = file;
      a.download = "curation.json";
      a.click();
      os.export_result(true);
    } catch {
      os.export_result(false);
    } finally {
      if (file) setTimeout(() => URL.revokeObjectURL(file), 1000);
      wake();
    }
  }
  const url = os.take_link();
  if (url) window.open(url, "_blank", "noopener,noreferrer");
}
let hold, held = false, hoverTimer;
function cancelHold() {
  clearTimeout(hold?.timer);
  hold = undefined;
}
root.oncontextmenu = (e) => {
  clearTimeout(hoverTimer);
  if (held || (hold && e.pointerType === "touch")) {
    e.preventDefault();
    return;
  }
  cancelHold();
  e.preventDefault();
  os.context_menu(...point(e));
  wake();
};
// Forward only raw contact geometry. Wasm resolves gestures and app focus.
const contacts = new Map();
let gesture;
function geometry() {
  const pts = [...contacts.values()];
  const mean = i => pts.reduce((n,p)=>n+p[i],0)/pts.length;
  const [a,b] = pts;
  return { x: mean(0), y: mean(1), distance: Math.hypot(a[0]-b[0],a[1]-b[1]) };
}
function endContact(e,cancel) {
  if(!contacts.delete(e.pointerId) || !gesture) return false;
  if (!cancel && contacts.size === 2 && gesture.count === 3) {
    os.swipe_desktop(gesture.last.x-gesture.x,gesture.last.y-gesture.y);
    wake();
  }
  gesture.count = 0;
  if(!contacts.size) gesture = undefined;
  return true;
}
root.onpointerdown = (e) => {
  clearTimeout(hoverTimer);
  if(e.pointerType==="touch"){
    // A compatibility mousedown after pointerup would blur the IME bridge.
    e.preventDefault();
    contacts.set(e.pointerId,point(e));
    root.setPointerCapture(e.pointerId);
    if(contacts.size>=2){
      cancelHold();
      os.pointer(3,0,0);
      const g=geometry();
      gesture={...g,last:g,count:contacts.size};
      wake();
      return;
    }
  }
  if (!e.isPrimary || e.button !== 0) return;
  root.setPointerCapture(e.pointerId);
  const p = point(e);
  held = false;
  cancelHold();
  if (e.pointerType === "touch") {
    hold = {
      x: e.clientX, y: e.clientY,
      timer: setTimeout(() => {
        held = os.desktop_hold(...p);
        if (held) wake();
      }, 550),
    };
  }
  if (e.pointerType === "touch") os.touch(0, ...p);
  else os.pointer(0, ...p);
  root.style.cursor = os.cursor(...p);
  wake();
};
root.onpointermove = (e) => {
  if(contacts.has(e.pointerId)){
    contacts.set(e.pointerId,point(e));
    if(gesture){
      if(gesture.count===contacts.size && contacts.size>=2){
        const g=geometry();
        if(contacts.size===2 && gesture.last.distance>1 && os.pinch(g.x,g.y,g.distance/gesture.last.distance))wake();
        gesture.last=g;
      }
      return;
    }
  }
  if (!e.isPrimary) return;
  const p = point(e);
  if (hold && Math.hypot(e.clientX - hold.x, e.clientY - hold.y) > 8) cancelHold();
  if (!held) os.pointer(1, ...p);
  if (e.pointerType !== "touch") {
    root.style.cursor = os.cursor(...p);
    clearTimeout(hoverTimer);
    if (!e.buttons) hoverTimer = setTimeout(() => {
      if (os.hover_hint(...p)) wake();
    }, 360);
  }
  if (os.pending()) wake();
};
root.onpointerup = (e) => {
  if(endContact(e,false)) return;
  if (!e.isPrimary || e.button !== 0) return;
  const p = point(e);
  cancelHold();
  if (!held) {
    if (e.pointerType === "touch") os.touch(2, ...p);
    else os.pointer(2, ...p);
  }
  held = false;
  root.style.cursor = os.cursor(...p);
  syncKeyboard();
  openLink();
  wake();
};
root.onpointerleave = () => {
  clearTimeout(hoverTimer);
  os.leave();
  wake();
};
root.onpointercancel = (e) => {
  clearTimeout(hoverTimer);
  endContact(e,true);
  cancelHold();
  held = false;
  os.pointer(3, 0, 0);
  root.style.cursor = "";
  wake();
};
root.ondblclick = (e) => {
  os.pointer(4, ...point(e));
  wake();
};
window.onkeydown = (e) => {
  clearTimeout(hoverTimer);
  if (e.key === "Alt" || e.key === "Shift") return;
  if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && (e.code === "KeyK" || (e.ctrlKey && e.code === "Space")) && !e.isComposing) {
    e.preventDefault();
    if (!e.repeat) os.toggle_search();
    syncKeyboard();
    wake();
    return;
  }
  if (e.metaKey || e.ctrlKey || e.isComposing || e.keyCode === 229) return;
  if (e.key === "Escape") root.style.cursor = "";
  const key = e.altKey && e.shiftKey && ["ArrowLeft", "ArrowRight"].includes(e.code)
    ? e.code.replace("Arrow", "Move")
    : e.altKey && e.code.startsWith("Bracket") ? (e.code==="BracketLeft"?"[":"]")
    : e.altKey ? e.code.replace(/^(Digit|Key)/, "") : e.key;
  if (os.key(key, e.altKey)) {
    e.preventDefault();
    syncKeyboard();
    wake();
  }
};
window.onpopstate = () => {
  os.navigate(location.pathname);
  os.visit_section(location.hash);
  last = os.address();
  wake();
};
function clock() {
  const d = new Date();
  os.clock(
    d.getFullYear(),
    d.getMonth() + 1,
    d.getDate(),
    d.getHours(),
    d.getMinutes(),
    d.getDay(),
  );
  wake();
  setTimeout(clock, 60010 - d.getSeconds() * 1000 - d.getMilliseconds());
}
const observer = new ResizeObserver(([entry]) => resize(entry));
observer.observe(root);
watchDensity();
// Some hosts change DPR without delivering resize or media query events.
// Read only the ratio while idle, avoiding a layout read or a redraw.
setInterval(() => {
  if (!document.hidden && display?.ratio !== devicePixelRatio) resize();
  if (!document.hidden && display) { const now = performance.now(); const slide=os.slideshow_tick(now); if (os.widget_sample(now) || slide) wake(); }
}, 1000);
connect();

setInterval(() => {
  if (!document.hidden && os.dashboard_tick()) wake();
}, 8000);
window.addEventListener("pagehide", saveSession);
document.addEventListener("visibilitychange", () => {
  if (document.hidden) saveSession();
});

if ("serviceWorker" in navigator) {
  navigator.serviceWorker.register("/sw.js").catch(() => {});
}

// This native input surface belongs to the Studio guest. Its position, mode,
// commands and lifetime come from the Wasm window manager.
let editorHost, editorAdapter, editorState, editorPID, studioActive=false;
const studioChannel = typeof BroadcastChannel === "function" ? new BroadcastChannel("galpi-studio") : null;
let studioVersion = 0, studioTimer;
function destroyEditor() {
  editorHost?.remove();
  editorAdapter?.destroy();
  editorHost = editorAdapter = editorState = null;
}
function endStudio(broadcast=false) {
  studioVersion++;
  clearTimeout(studioTimer);
  destroyEditor();
  studioActive=false;
  os.studio_session(false);
  if (location.pathname === "/studio/") {
    history.replaceState(null, "", os.address());
    last = os.address();
  }
  if (broadcast) studioChannel?.postMessage("logout");
  wake();
}
if (studioChannel) studioChannel.onmessage = () => endStudio();
function updateEditor() {
  if (!studioActive) return;
  const [x,y,w,h,kind,mode,dark,command,pid] = os.studio_surface();
  if (x === undefined) {
    if (editorHost) destroyEditor();
    return;
  }
  if (y === undefined) {
    if (editorHost) editorHost.hidden=true;
    return;
  }
  if (editorHost && editorPID!==pid) destroyEditor();
  if (!editorHost) {
    editorPID=pid;
    const host = document.createElement("div");
    host.setAttribute("role","region");
    host.setAttribute("aria-label",uiText("스튜디오 편집기", "Studio editor"));
    host.onpointerdown=()=>{os.open_studio();wake();};
    host.onfocusin=host.onpointerdown;
    host.onkeydown=e=>{
      if ((e.ctrlKey||e.metaKey) && e.code==="KeyS") {
        e.preventDefault();
        os.studio_save();
        wake();
      }
      if (!e.altKey || e.isComposing) e.stopPropagation();
    };
    editorHost = host;
    document.body.append(host);
    import("/studio/editor.js")
      .then(module=>module.mount(host, index=>{os.studio_kind(index);wake();}, endStudio))
      .then(adapter=>{
        if(host!==editorHost) return adapter.destroy();
        editorAdapter=adapter;
        adapter.render(...editorState);
      }).catch(()=>{
        if(host!==editorHost)return;
        host.replaceChildren();
        const retry=document.createElement("a");
        retry.href="/studio/";
        retry.textContent=uiText("스튜디오 다시 열기", "Reopen Studio");
        (host.shadowRoot||host).replaceChildren(retry);
      });
  }
  const box=root.getBoundingClientRect();
  const sx=box.width*display.ratio/display.width, sy=box.height*display.ratio/display.height;
  editorHost.hidden=false;
  Object.assign(editorHost.style,{position:"fixed",left:x*sx+"px",top:y*sy+"px",
    width:w*sx+"px",height:h*sy+"px",filter:canvas.style.filter});
  editorHost.toggleAttribute("dark",!!dark);
  editorState=[kind,mode,command||(!editorAdapter && editorState?.[2])||0];
  editorAdapter?.render(...editorState);
}
if (location.protocol === "https:" || location.hostname === "127.0.0.1") {
  let enter=location.pathname==="/studio/";
  async function syncStudio() {
    const version=++studioVersion;
    let session;
    try {
      const result=await fetch("/studio/session",{cache:"no-store"});
      if (result.ok) session=await result.json();
    } catch {
      if (version===studioVersion) setTimeout(syncStudio,30000);
      return;
    }
    if (version!==studioVersion) return;
    if (!session?.active) return endStudio();
    studioActive=true;
    os.studio_session(true);
    if (enter) {
      enter=false;
      os.open_studio();
      last=os.address();
    }
    clearTimeout(studioTimer);
    studioTimer=setTimeout(()=>endStudio(),Math.max(0,session.expires-Date.now()));
    wake();
  }
  window.addEventListener("pageshow",syncStudio);
  window.addEventListener("focus",syncStudio);
  syncStudio();
}

// The guest owns selection, view and process lifetime. Attach the GPU viewport
// only after the OS has actually revealed its window.
let garage;
function updateGarage() {
  const [x,y,w,h,pid,car,frame]=os.garage_surface();
  if (garage && (x===undefined || (pid && garage.pid!==pid))) {
    garage.adapter?.destroy();
    garage.host.remove();
    garage=null;
  }
  if (y===undefined) {
    if(garage) {
      garage.host.hidden=true;
      garage.adapter?.suspend();
    }
    return;
  }
  if (!garage) {
    const host=document.createElement("section");
    host.setAttribute("aria-label",uiText("개러지 뷰어", "Garage viewer"));
    const item=garage={host,pid};
    const send=(choose,index)=>{
      if(item!==garage)return;
      os.garage_event(choose,index);
      wake();
    };
    host.onpointerdown=()=>send(false,-2);
    host.onfocusin=host.onpointerdown;
    document.body.append(host);
    import("/motors/viewer.js").then(({mount})=>{
      if(item!==garage)return;
      item.adapter=mount(host,send);
      item.adapter.render(...item.view);
    }).catch(()=>{
      if(item!==garage)return;
      const link=document.createElement("a");
      link.href="/garage/";
      link.textContent=uiText("개러지 다시 열기", "Reopen Garage");
      (host.shadowRoot||host).replaceChildren(link);
    });
  }
  const box=root.getBoundingClientRect();
  const sx=box.width*display.ratio/display.width, sy=box.height*display.ratio/display.height;
  garage.host.hidden=false;
  Object.assign(garage.host.style,{position:"fixed",left:x*sx+"px",top:y*sy+"px",
    width:w*sx+"px",height:h*sy+"px",filter:canvas.style.filter});
  garage.view=[car,frame];
  garage.adapter?.render(car,frame);
}

let atlas;
function updateAtlas() {
  const [x,y,w,h,dark]=os.map_surface();
  if(x===undefined) {
    atlas?.adapter?.destroy();
    atlas?.host.remove();
    atlas=null;
    return;
  }
  if(!w) {
    if(atlas) {
      atlas.host.hidden=true;
      atlas.adapter?.pause();
    }
    return;
  }
  if(!atlas) {
    const host=document.createElement("section");
    host.setAttribute("aria-label",uiText("사진 지도", "Photo map"));
    const item=atlas={host};
    const act=(a,p=-1)=>{if(atlas===item){os.map_action(a,p);wake();}};
    host.onpointerdown=()=>act(-2);
    host.onkeydown=e=>{if(e.key!=="Escape"&&!e.altKey)e.stopPropagation();};
    document.body.append(host);
    import("/atlas/atlas.js").then(({mount})=>{
      if(atlas!==item)return;
      item.adapter=mount(host,JSON.parse(os.map_data()),(a,p)=>os.map_image(a,p),act);
    }).catch(()=>{
      if(atlas!==item)return;
      const back=document.createElement("button");
      back.style.cssText="position:static;pointer-events:auto;padding:12px;border-radius:12px;background:white;color:#183248";
      back.textContent=uiText("지도를 불러오지 못했습니다 · 돌아가기", "Map unavailable · Go back");
      back.onclick=()=>act(-1);
      (host.shadowRoot||host).replaceChildren(back);
    });
  }
  const box=root.getBoundingClientRect();
  const sx=box.width*display.ratio/display.width,sy=box.height*display.ratio/display.height;
  atlas.host.hidden=false;
  atlas.host.toggleAttribute("dark",!!dark);
  Object.assign(atlas.host.style,{position:"fixed",left:x*sx+"px",top:y*sy+"px",width:w*sx+"px",height:h*sy+"px",filter:canvas.style.filter});
}
