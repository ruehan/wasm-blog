// Browser device adapter. Layout, hit testing, shortcuts and drawing live in Rust.
import init, { Desktop } from "/galpi.js";
const [{ memory }, volume] = await Promise.all([
  init(),
  fetch("/volume").then(response => {
    if (!response.ok) throw new Error("Volume unavailable");
    return response.arrayBuffer();
  }),
]);
const root = document.querySelector("main");
let canvas = root.querySelector("canvas");
const overlay = root.querySelector("div");
// Native keyboard and IME bridge. The guest owns the text and its presentation.
const input = document.createElement("input");
input.tabIndex = -1;
input.autocomplete = "off";
input.setAttribute("aria-label", "텍스트 입력");
input.style.cssText = "position:fixed;left:0;top:0;width:1px;opacity:0;pointer-events:none;font-size:16px";
root.append(input);
input.oninput = (event) => {
  if (event.isComposing) return;
  for (const ch of input.value) os.key(ch, false);
  input.value = "";
  wake();
};
input.oncompositionend = () => {
  if (input.value) input.oninput({ isComposing: false });
};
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
const os = new Desktop(
  location.pathname, new Uint8Array(volume),
  reduced.matches,
);
let cpu = canvas.getContext("2d", { alpha: false }),
  gpu = null,
  scheduled = false,
  last = os.active();

// Present the same RGBA buffer through WebGPU when available. A lost device
// can be replaced without resetting the guest or the user's window layout.
async function connect() {
  const adapter = await navigator.gpu?.requestAdapter();
  if (!adapter) return;
  const device = await adapter.requestDevice();
  const next = canvas.cloneNode();
  const ctx = next.getContext("webgpu");
  if (!ctx) return;
  ctx.configure({
    device,
    format: "rgba8unorm",
    alphaMode: "opaque",
    usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_DST,
  });
  gpu = { device, ctx };
  device.lost.then(() => {
    gpu = null;
    const fallback = canvas.cloneNode();
    canvas.replaceWith(fallback);
    canvas = fallback;
    cpu = canvas.getContext("2d", { alpha: false });
    present();
  });
  canvas.replaceWith(next);
  canvas = next;
  present();
}
function present() {
  const w = os.width(),
    h = os.height();
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  const data = new Uint8ClampedArray(memory.buffer, os.pixels(), w * h * 4);
  if (gpu) {
    gpu.device.queue.writeTexture(
      { texture: gpu.ctx.getCurrentTexture() },
      data,
      { bytesPerRow: w * 4 },
      [w, h],
    );
  } else cpu.putImageData(new ImageData(data, w, h), 0, 0);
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
        openLink();
        wake();
      };
      overlay.append(button);
    }
    button.setAttribute("aria-label", os.label(i));
    const [x, y, w, h] = os.bounds(i);
    Object.assign(button.style, {
      left: x * 100 + "%",
      top: y * 100 + "%",
      width: w * 100 + "%",
      height: h * 100 + "%",
    });
  }
}
function draw(now) {
  scheduled = false;
  if (os.frame(now)) {
    present();
    controls();
    if (last !== os.active()) {
      last = os.active();
      history.pushState(null, "", os.address());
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
function resize() {
  os.resize(root.clientWidth, root.clientHeight, devicePixelRatio);
  wake();
}
function point(e) {
  const box = root.getBoundingClientRect();
  return [
    ((e.clientX - box.left) * os.logical_width()) / box.width,
    ((e.clientY - box.top) * os.logical_height()) / box.height,
  ];
}
root.onwheel = (e) => {
  os.wheel(...point(e), e.deltaY * (e.deltaMode === 1 ? 16 : 1));
  wake();
};
function openLink() {
  const url = os.take_link();
  if (url) window.open(url, "_blank", "noopener,noreferrer");
}
root.oncontextmenu = (e) => {
  e.preventDefault();
  os.context_menu(...point(e));
  wake();
};
root.onpointerdown = (e) => {
  if (!e.isPrimary || e.button !== 0) return;
  root.setPointerCapture(e.pointerId);
  os.pointer(0, ...point(e));
  wake();
};
root.onpointermove = (e) => {
  if (!e.isPrimary) return;
  const p = point(e);
  root.style.cursor = os.cursor(...p);
  os.pointer(1, ...p);
  wake();
};
root.onpointerup = (e) => {
  if (!e.isPrimary || e.button !== 0) return;
  os.pointer(2, ...point(e));
  syncKeyboard();
  openLink();
  wake();
};
root.onpointerleave = () => {
  os.leave();
  wake();
};
root.onpointercancel = () => {
  os.pointer(3, 0, 0);
  wake();
};
root.ondblclick = (e) => {
  os.pointer(4, ...point(e));
  wake();
};
window.onkeydown = (e) => {
  if (e.metaKey || e.ctrlKey || e.isComposing || e.keyCode === 229) return;
  if (os.key(e.altKey ? e.code.replace(/^(Digit|Key)/, "") : e.key, e.altKey)) {
    e.preventDefault();
    syncKeyboard();
    wake();
  }
};
window.onpopstate = () => {
  os.navigate(location.pathname);
  last = os.active();
  wake();
};
function clock() {
  const d = new Date();
  os.clock(d.getFullYear(), d.getMonth() + 1, d.getDate(), d.getHours(), d.getMinutes(), d.getDay());
  wake();
  setTimeout(clock, 60010 - d.getSeconds() * 1000 - d.getMilliseconds());
}
new ResizeObserver(resize).observe(root);
window.onresize = resize;
resize();
clock();
connect().catch(() => {
  /* The canvas device remains available. */
});
