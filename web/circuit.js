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
out vec4 outputColor;
void main(){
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

function renderer(canvas) {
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
  return {
    resize(os, state) {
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
      canvas.style.background =
        state & 2
          ? "radial-gradient(#2c4857,#0e1827)"
          : "radial-gradient(#dbe8e9,#fafaf6 78%)";
    },
    draw(dt) {
      const poses = race.tick(dt);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      for (const [i, { vao, count }] of parts.entries()) {
        if (i) gl.uniform4fv(pose, poses, (i - 1) * 4, 4);
        else gl.uniform4f(pose, 0, 0, 1, 0);
        gl.bindVertexArray(vao);
        gl.drawArrays(gl.TRIANGLES, 0, count);
      }
    },
    free() {
      race.free();
    },
  };
}
export function wallpaper(root, os, wake) {
  let scene,
    layer,
    failed = false,
    frame = 0,
    last = 0,
    key = "",
    fps = 0;
  const pause = () => {
    cancelAnimationFrame(frame);
    frame = last = 0;
  };
  function fallback(e) {
    console.warn("Static circuit", e);
    pause();
    failed = true;
    scene?.free();
    scene = null;
    layer?.remove();
    os.circuit_ready(false);
    wake();
  }
  function tick(now) {
    frame = 0;
    if (!fps || document.hidden) return;
    if (!last || now - last >= 1000 / fps - 0.6) {
      scene.draw(last ? (now - last) / 1000 : 0);
      last = now;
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
      if (layer) layer.style.display = "none";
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
        root.append(layer);
        scene = renderer(layer);
        layer.addEventListener("webglcontextlost", fallback);
        os.circuit_ready(true);
      }
      layer.style.display = "block";
      layer.style.filter = filter;
      const next = [
        state & 2,
        os.width(),
        os.height(),
        os.logical_width(),
      ].join(",");
      if (next !== key) {
        scene.resize(os, state);
        scene.draw(0);
        key = next;
      }
      fps = state >> 2;
      if (!fps) pause();
      else if (!frame && !document.hidden) frame = requestAnimationFrame(tick);
    } catch (error) {
      fallback(error);
    }
  };
}
