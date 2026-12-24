// Browser device adapter. Layout, hit testing, shortcuts and drawing live in Rust.
import init, { Desktop } from "/galpi.js";
const [{ memory }, volume] = await Promise.all([
  init(),
  fetch("/volume").then((response) => {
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
input.style.cssText =
  "position:fixed;left:0;top:0;width:1px;opacity:0;pointer-events:none;font-size:16px";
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
  location.pathname,
  new Uint8Array(volume),
  reduced.matches,
);
let cpu = canvas.getContext("2d", { alpha: false }),
  gpu = null,
  scheduled = false,
  last = os.active();

// Wasm supplies premultiplied RGBA surfaces, damage and transforms. The
// adapters only upload changed pixels and composite in the requested order.
const shader = `
struct Placement { rect: vec4f, opacity: f32 }
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var linearSampler: sampler;
@group(0) @binding(2) var<uniform> placement: Placement;
struct Vertex { @builtin(position) position: vec4f, @location(0) uv: vec2f }
@vertex fn vertex(@builtin(vertex_index) i:u32) -> Vertex {
  let uv = vec2f(f32(i & 1u), f32(i >> 1u));
  let p = placement.rect.xy + uv * placement.rect.zw;
  return Vertex(vec4f(p.x*2.-1., 1.-p.y*2., 0., 1.), uv);
}
@fragment fn fragment(v:Vertex) -> @location(0) vec4f {
  return textureSample(image,linearSampler,v.uv)*placement.opacity;
}`;
function compositor(device, ctx, format) {
  const module = device.createShaderModule({ code: shader });
  const blend = {
    srcFactor: "one",
    dstFactor: "one-minus-src-alpha",
    operation: "add",
  };
  const pipeline = device.createRenderPipeline({
    layout: "auto",
    vertex: { module, entryPoint: "vertex" },
    fragment: {
      module,
      entryPoint: "fragment",
      targets: [{ format, blend: { color: blend, alpha: blend } }],
    },
    primitive: { topology: "triangle-strip" },
  });
  const sampler = device.createSampler({
    minFilter: "linear",
    magFilter: "linear",
  });
  const layers = [];
  function trim(length) {
    while (layers.length > length) {
      const l = layers.pop();
      l.texture.destroy();
      l.params.destroy();
    }
  }
  return (w, h, items, damage, fresh) => {
    trim(items.length);
    const encoder = device.createCommandEncoder();
    const pass = encoder.beginRenderPass({
      colorAttachments: [
        {
          view: ctx.getCurrentTexture().createView(),
          loadOp: "clear",
          storeOp: "store",
          clearValue: { r: 0, g: 0, b: 0, a: 1 },
        },
      ],
    });
    pass.setPipeline(pipeline);
    for (const [i, [width, height, x, y, scale, opacity]] of items.entries()) {
      if (
        layers[i] &&
        (layers[i].width !== width || layers[i].height !== height)
      )
        trim(i);
      const allocate = !layers[i];
      if (allocate) {
        const texture = device.createTexture({
          size: [width, height],
          format: "rgba8unorm",
          usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST,
        });
        const params = device.createBuffer({
          size: 32,
          usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
        });
        const group = device.createBindGroup({
          layout: pipeline.getBindGroupLayout(0),
          entries: [
            { binding: 0, resource: texture.createView() },
            { binding: 1, resource: sampler },
            { binding: 2, resource: { buffer: params } },
          ],
        });
        layers.push({ width, height, texture, params, group });
      }
      const { texture, params, group } = layers[i];
      if (allocate || fresh || (i === 0 && damage)) {
        const [left, top, dw, dh] =
          allocate || i !== 0
            ? [0, 0, width, height]
            : damage || [0, 0, width, height];
        const pixels = surfaceData(i, width, height);
        device.queue.writeTexture(
          { texture, origin: [left, top] },
          pixels,
          { offset: 4 * (top * width + left), bytesPerRow: 4 * width },
          [dw, dh],
        );
      }
      device.queue.writeBuffer(
        params,
        0,
        new Float32Array([
          x / w,
          y / h,
          (width * scale) / w,
          (height * scale) / h,
          opacity,
        ]),
      );
      pass.setBindGroup(0, group);
      pass.draw(4);
    }
    pass.end();
    device.queue.submit([encoder.finish()]);
  };
}
let generation = -1;
async function connect() {
  const adapter = await navigator.gpu?.requestAdapter();
  if (!adapter) return;
  const device = await adapter.requestDevice();
  const next = canvas.cloneNode();
  const ctx = next.getContext("webgpu");
  if (!ctx) return;
  device.pushErrorScope("validation");
  const format = navigator.gpu.getPreferredCanvasFormat();
  ctx.configure({ device, format, alphaMode: "opaque" });
  const drawGPU = compositor(device, ctx, format);
  if (await device.popErrorScope()) {
    device.destroy();
    return;
  }
  gpu = drawGPU;
  cached = [];
  function fallback() {
    if (gpu !== drawGPU) return;
    gpu = null;
    const next = canvas.cloneNode();
    canvas.replaceWith(next);
    canvas = next;
    cpu = canvas.getContext("2d", { alpha: false });
    generation = -1;
    present();
  }
  device.lost.then(fallback);
  device.onuncapturederror = fallback;
  canvas.replaceWith(next);
  canvas = next;
  generation = -1;
  present();
}
function surfaceData(index, w, h) {
  const ptr = index === 0 ? os.pixels() : os.surface_pixels(index - 1);
  return new Uint8ClampedArray(memory.buffer, ptr, w * h * 4);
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
      let data = surfaceData(index, width, height);
      if (index) {
        // ImageData takes straight alpha, while tiny-skia stores premultiplied colors.
        data = data.slice();
        for (let j = 3; j < data.length; j += 4) {
          const alpha = data[j];
          if (alpha === 255 || alpha === 0) continue;
          for (let k = j - 3; k < j; k++) data[k] = (data[k] * 255) / alpha;
        }
      }
      layer
        .getContext("2d")
        .putImageData(new ImageData(data, width, height), 0, 0);
      return layer;
    });
  }
  for (const [i, [width, height, x, y, scale, opacity]] of items.entries()) {
    cpu.globalAlpha = opacity;
    cpu.drawImage(cached[i], x, y, width * scale, height * scale);
  }
  cpu.globalAlpha = 1;
}
function present() {
  const w = os.width(),
    h = os.height();
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
    generation = -1;
  }
  const meta = os.surfaces();
  const items = [[w, h, 0, 0, 1, 1]];
  for (let i = 0; i < meta.length; i += 6) items.push(meta.subarray(i, i + 6));
  const next = os.surface_generation();
  const fresh = next !== generation;
  const damage = fresh ? [0, 0, w, h] : items.length === 1 ? os.damage() : null;
  (gpu || drawCPU)(w, h, items, damage, fresh);
  generation = next;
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
let display;
function resize(entry) {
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
}, 1000);
resize();
clock();
connect().catch(() => {
  /* The canvas device remains available. */
});
