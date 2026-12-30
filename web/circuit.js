// WebGL device adapter. The guest supplies scene geometry and car poses.
// The desktop above it stays resident even while the vehicles move.
import { Circuit } from "/galpi.js";

const vertex = `#version 300 es
layout(location=0) in vec3 position;
layout(location=1) in float rgb;
layout(location=2) in float material;
uniform vec4 pose;
uniform vec4 layoutInfo;
uniform vec2 viewport;
out vec3 world;
flat out vec4 tint;
flat out float grass;
void main() {
  mat2 rotation = mat2(pose.z, pose.w, -pose.w, pose.z);
  world = vec3(rotation * position.xy + pose.xy, position.z);
  vec2 p = world.xy - vec2(600.,375.);
  if (layoutInfo.w > .5) p = vec2(-p.y,p.x);
  vec2 screen = layoutInfo.yz + layoutInfo.x * vec2(p.x,p.y*.76-world.z*.65);
  gl_Position=vec4((screen/viewport*2.-1.)*vec2(1.,-1.),-(p.y*.65+world.z*.76)/950.,1.);
  int n=int(rgb);
  vec3 base=vec3(n>>16,(n>>8)&255,n&255)/255.;
  grass = material==2. ? 1. : 0.;
  tint=vec4(base*(material>0.?min(material,1.):1.),material<0.?-material:1.);
}`;
const fragment = `#version 300 es
precision highp float;
in vec3 world;
flat in vec4 tint;
flat in float grass;
uniform float dusk;
uniform highp sampler2D roadDepth;
uniform bool moving;
out vec4 outputColor;
void main(){
  if(moving && gl_FragCoord.z > texelFetch(roadDepth,ivec2(gl_FragCoord.xy),0).r+.000001) discard;
  vec3 c=tint.rgb;
  if(grass>.5){
    vec2 uv=mat2(.973,.23,-.23,.973)*world.xy;
    c*=.98+.045*mod(floor(uv.y/63.),2.);
    vec2 blade=mod(uv,vec2(23.,29.))-vec2(11.,14.);
    float mark=abs(blade.y-abs(blade.x)*.65);
    c*=1.-.10*(1.-smoothstep(.12,1.1,mark))*(1.-smoothstep(1.,2.5,abs(blade.x)));
  }
  c*=1.045-.086*world.x/1200.;
  if(dusk>.0){
    vec2 delta=mod(world.xy,vec2(225.,160.))-vec2(113.,80.);
    float glow=exp(-dot(delta,delta)/3600.);
    c=mix(c,c*vec3(.24,.36,.52)+glow*vec3(.19,.134,.074),dusk);
  }
  outputColor=vec4(c,tint.a);
}`;

function renderer(canvas, base, os, wake) {
  const gl = canvas.getContext("webgl2", {
    alpha: true,
    antialias: true,
    powerPreference: "low-power",
  });
  if (!gl) throw Error("WebGL 2 unavailable");
  const program = gl.createProgram();
  for (const [type, source] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, fragment],
  ]) {
    const shader = gl.createShader(type);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS))
      throw Error(gl.getShaderInfoLog(shader));
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS))
    throw Error(gl.getProgramInfoLog(program));
  gl.useProgram(program);
  const location = (name) => gl.getUniformLocation(program, name);
  const pose = location("pose"),
    layout = location("layoutInfo"),
    viewport = location("viewport"),
    dusk = location("dusk");
  const race = Circuit.create();
  const parts = [0, 1, 2, 3].map((id) => {
    const vertices = race.mesh(id);
    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.STATIC_DRAW);
    for (const [index, size, offset] of [
      [0, 3, 0],
      [1, 1, 12],
      [2, 1, 16],
    ]) {
      gl.vertexAttribPointer(index, size, gl.FLOAT, false, 20, offset);
      gl.enableVertexAttribArray(index);
    }
    return { vao, count: vertices.length / 5 };
  });
  gl.enable(gl.DEPTH_TEST);
  gl.depthFunc(gl.LEQUAL);
  gl.enable(gl.BLEND);
  gl.blendFuncSeparate(
    gl.SRC_ALPHA,
    gl.ONE_MINUS_SRC_ALPHA,
    gl.ONE,
    gl.ONE_MINUS_SRC_ALPHA,
  );
  const moving = location("moving");
  const depthBuffer = gl.createFramebuffer();
  function depthTexture(w, h) {
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, w, h);
    return texture;
  }
  // Never sample the attachment currently being written.
  const placeholder = depthTexture(1, 1);
  let depth;
  function scenery() {
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.bindVertexArray(parts[0].vao);
    gl.drawArrays(gl.TRIANGLES, 0, parts[0].count);
  }
  const timer = gl.getExtension("EXT_disjoint_timer_query_webgl2");
  let query,
    gpu = -1;
  let following = false;
  const triangles = parts.slice(1).reduce((n, p) => n + p.count / 3, 0);
  return {
    get gpu() {
      return timer ? gpu : -2;
    },
    get triangles() {
      return triangles + (following ? parts[0].count / 3 : 0);
    },
    get tracking() {
      return following;
    },
    get calls() {
      return following ? 4 : 3;
    },
    resize(state) {
      const ratio = Math.min(
        1,
        Math.sqrt(3600000 / (os.width() * os.height())),
      );
      canvas.width = Math.round(os.width() * ratio);
      canvas.height = Math.round(os.height() * ratio);
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.uniform2f(viewport, os.logical_width(), os.logical_height());
      gl.uniform4fv(layout, os.circuit_layout());
      gl.uniform1f(dusk, state & 2 ? 1 : 0);
      const sky =
        state & 2
          ? "radial-gradient(#2c4857,#0e1827)"
          : "radial-gradient(#dbe8e9,#fafaf6 78%)";

      base.style.background = `radial-gradient(ellipse at 48% 47%, rgb(37 119 142 / var(--cover, 0)), rgb(9 33 57 / var(--cover, 0)) 76%), ${sky}`;

      // Cache antialiased colour in the compositor and depth on the GPU.
      // The cars still pass behind bridges, without a full-frame blit.
      base.width = canvas.width;
      base.height = canvas.height;
      gl.uniform1i(moving, 0);
      gl.uniform4f(pose, 0, 0, 1, 0);
      scenery();
      base.getContext("2d").drawImage(canvas, 0, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, depthBuffer);
      if (depth) gl.deleteTexture(depth);
      depth = depthTexture(canvas.width, canvas.height);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.DEPTH_ATTACHMENT,
        gl.TEXTURE_2D,
        depth,
        0,
      );
      gl.drawBuffers([gl.NONE]);
      gl.readBuffer(gl.NONE);
      if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE)
        throw Error("Circuit depth cache unavailable");
      gl.bindTexture(gl.TEXTURE_2D, placeholder);
      scenery();
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.bindTexture(gl.TEXTURE_2D, depth);
      gl.uniform1i(moving, following ? 0 : 1);
      if (following) canvas.style.background = base.style.background;
    },
    draw(dt, sample = false) {
      const start = performance.now();
      const poses = race.tick(dt);
      const view = os.circuit_camera(poses, dt);
      const simulation = performance.now() - start;
      const tracking = view.length > 0;
      if (tracking !== following) {
        following = tracking;
        base.style.visibility = tracking ? "hidden" : "visible";
        canvas.style.background = tracking ? base.style.background : "";
        gl.uniform1i(moving, tracking ? 0 : 1);
        if (!tracking) {
          gl.uniform4fv(layout, os.circuit_layout());
          wake();
        }
      }
      if (tracking) gl.uniform4fv(layout, view);
      if (query && gl.getQueryParameter(query, gl.QUERY_RESULT_AVAILABLE)) {
        gpu = gl.getParameter(timer.GPU_DISJOINT_EXT)
          ? -1
          : gl.getQueryParameter(query, gl.QUERY_RESULT) / 1e6;
        gl.deleteQuery(query);
        query = null;
      }
      const measure = timer && sample && !query;
      if (measure) {
        query = gl.createQuery();
        gl.beginQuery(timer.TIME_ELAPSED_EXT, query);
      }
      if (tracking) {
        gl.uniform4f(pose, 0, 0, 1, 0);
        scenery();
      } else gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      for (let i = 1; i < parts.length; i++) {
        gl.uniform4fv(pose, poses, (i - 1) * 4, 4);
        gl.bindVertexArray(parts[i].vao);
        gl.drawArrays(gl.TRIANGLES, 0, parts[i].count);
      }
      if (measure) gl.endQuery(timer.TIME_ELAPSED_EXT);
      return simulation;
    },
    free() {
      race.free();
    },
  };
}
export function wallpaper(root, os, wake) {
  let scene,
    layer,
    base,
    due = 0,
    elapsed = 0,
    frames = 0,
    cpu = 0,
    failed = false,
    frame = 0,
    last = 0,
    key = "",
    fps = 0;
  const pause = () => {
    cancelAnimationFrame(frame);
    if (frame || last) os.circuit_sample(0, 0, -1, 0, 0);
    frame = last = due = elapsed = frames = cpu = 0;
  };
  function fallback(e) {
    console.warn("Static circuit", e);
    pause();
    failed = true;
    scene?.free();
    scene = null;
    root.style.removeProperty("--cover");
    layer?.remove();
    base?.remove();
    os.circuit_ready(false);
    wake();
  }
  function tick(now) {
    frame = 0;
    if (!fps || document.hidden) return;
    const step = 1000 / fps;
    if (!last || now + 0.6 >= due) {
      const dt = last ? now - last : 0;
      try {
        cpu += scene.draw(dt / 1000, frames === 1);
      } catch (error) {
        fallback(error);
        return;
      }
      if (dt) {
        frames++;
        elapsed += dt;
        if (elapsed >= 990) {
          os.circuit_sample(
            (frames * 1000) / elapsed,
            cpu / frames,
            scene.gpu,
            scene.calls,
            scene.triangles,
          );
          elapsed = frames = cpu = 0;
        }
      }
      last = now;
      // Carry the fractional deadline through late callbacks.
      due = !due || now - due >= step ? now + step : due + step;
    }
    frame = requestAnimationFrame(tick);
  }
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) pause();
    else if (fps && !frame) frame = requestAnimationFrame(tick);
  });
  return (filter) => {
    const state = os.circuit_state();
    if (failed) return;
    if (!state) {
      if (layer) base.style.display = layer.style.display = "none";
      root.style.removeProperty("--cover");
      fps = 0;
      key = "";
      pause();
      return;
    }
    try {
      if (!scene) {
        layer = document.createElement("canvas");
        layer.setAttribute("aria-hidden", "true");
        layer.style.cssText =
          "position:absolute;inset:0;z-index:-1;pointer-events:none";
        root.style.isolation = "isolate";
        base = document.createElement("canvas");
        base.setAttribute("role", "presentation");
        base.style.cssText =
          "position:absolute;inset:0;z-index:-2;pointer-events:none";
        root.append(base, layer);
        scene = renderer(layer, base, os, wake);
        layer.addEventListener("webglcontextlost", fallback);
        os.circuit_ready(true);
      }
      const shade = os.startup_shade();
      if (shade || root.style.getPropertyValue("--cover")) {
        if (shade) root.style.setProperty("--cover", shade);
        else root.style.removeProperty("--cover");
      }
      base.style.display = layer.style.display = "block";
      base.style.filter = layer.style.filter = filter;
      const next = [
        state & 2,
        os.width(),
        os.height(),
        os.logical_width(),
        os.logical_height(),
      ].join(",");
      if (next !== key) {
        scene.resize(state);
        scene.draw(0);
        key = next;
      } else if (!(state >> 2) && scene.tracking) scene.draw(0);
      if (fps !== state >> 2) {
        due = elapsed = frames = cpu = 0;
        fps = state >> 2;
      }
      if (!fps) pause();
      else if (!frame && !document.hidden) frame = requestAnimationFrame(tick);
    } catch (error) {
      fallback(error);
    }
  };
}
