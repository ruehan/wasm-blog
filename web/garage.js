import css from "./garage.css";
import { stage } from "./garage-scene.js";

const paths = {
  cube: "M3 7 12 2 21 7 12 12Z M3 7V17L12 22 21 17V7 M12 12V22",
  photo: "M3 4H21V20H3Z M3 16L9 10 14 15 17 12 21 16 M16 8H17",
  folder: "M2 6V4H9L12 7H22V20H2Z M12 10V17 M8.5 13.5H15.5",
  expand: "M4 10V4H10 M14 4H20V10 M20 14V20H14 M10 20H4V14",
  left: "M15 5L8 12 15 19",
  right: "M9 5L16 12 9 19",
  down: "M6 9L12 15 18 9",
  play: "M6 4V20L19 12Z",
  pause: "M8 5V19M16 5V19",
  minus: "M5 12H19",
  plus: "M5 12H19M12 5V19",
  reset: "M4 4V10H10 M4 10A8.5 8.5 0 1 1 5 17",
};
function icon(key) {
  return (
    '<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="' +
    paths[key] +
    '"/></svg>'
  );
}
function btn(id, title, key, extra = "", cls = "") {
  return (
    '<button id="' +
    id +
    '" class="' +
    cls +
    '" title="' +
    title +
    '" aria-label="' +
    title +
    '">' +
    icon(key) +
    extra +
    "</button>"
  );
}

export function mount(host, send) {
  const root = host.attachShadow({ mode: "open" });
  root.innerHTML =
    "<style>" +
    css +
    "</style><article>" +
    '<header><div class="identity"><div class="row"><button id="choose" aria-label="차량 선택" aria-expanded="false"><strong>개러지</strong>' +
    icon("down") +
    "</button><em hidden></em></div><small></small></div>" +
    "<nav>" +
    btn("orbit", "3D 보기", "cube", "3D 보기") +
    btn("photos", "렌더 사진", "photo", "렌더 사진") +
    "</nav>" +
    '<button id="files" title="GLB 또는 glTF와 렌더 사진을 함께 선택 · 이 기기에서만 미리보기" aria-label="내 파일 열기">' +
    icon("folder") +
    '<span>내 파일 열기</span></button><input type="file" multiple hidden accept=".glb,.gltf,.bin,.png,.jpg,.jpeg,.webp,.avif"></header>' +
    '<section><canvas aria-label="드래그로 회전하고 휠이나 두 손가락으로 확대" tabindex="0"></canvas><img id="photo" hidden draggable="false">' +
    btn("prev", "이전 사진", "left", "", "arrow") +
    btn("next", "다음 사진", "right", "", "arrow") +
    '<a id="original" target="_blank" rel="noopener" hidden>원본 보기</a>' +
    btn("expand", "전체 화면", "expand") +
    '<div class="tools">' +
    btn("spin", "자동 회전", "play", "자동 회전") +
    btn("out", "축소", "minus") +
    btn("in", "확대", "plus") +
    btn("reset", "시점 초기화", "reset") +
    "</div>" +
    '<output>차량을 불러오는 중…</output><div id="cars" aria-label="모델 목록" hidden></div></section>' +
    '<footer><div id="hint"></div><div id="strip"></div><div id="counter"></div></footer></article>';
  const $ = (s) => root.querySelector(s),
    canvas = $("canvas"),
    photo = $("#photo"),
    choose = $("#choose"),
    listPanel = $("#cars"),
    strip = $("#strip"),
    area = $("section"),
    output = $("output");
  const press = (el, v) => el.setAttribute("aria-pressed", v);
  const note = (text) => {
    output.textContent = text;
    output.hidden = !text;
  };
  let cars = [],
    current,
    frame = -2,
    carId = -1,
    view = [0, -1],
    viewer,
    load,
    loaded = false,
    dead = false,
    suspended = true,
    spin = false,
    lastPhoto = 0;
  const urls = [],
    controller = new AbortController();
  const local = (file) => {
    const link = URL.createObjectURL(file);
    urls.push(link);
    return link;
  };
  const chooseFrame = (i) => send(false, i);
  const change = (d) => {
    const n = current?.photos.length;
    if (n) chooseFrame(frame < 0 ? (d > 0 ? 0 : n - 1) : (frame + d + n) % n);
  };
  function spinning(v) {
    spin = v;
    viewer?.spin(v);
    press($("#spin"), v);
    $("#spin").innerHTML =
      icon(v ? "pause" : "play") + (v ? "회전 정지" : "자동 회전");
  }
  function toggleList(open) {
    listPanel.hidden = !open;
    choose.setAttribute("aria-expanded", String(open));
    viewer?.visible(!open && frame < 0);
    if (open) listPanel.children[carId]?.focus();
  }
  function setOptions() {
    listPanel.replaceChildren(
      ...cars.map((car, index) => {
        const button = document.createElement("button");
        if (car.photos.length) {
          const image = new Image();
          image.src = car.photos[0].thumb;
          image.alt = "";
          image.loading = "lazy";
          button.append(image);
        }
        const text = document.createElement("div");
        text.textContent = car.name;
        const desc = document.createElement("small");
        desc.textContent =
          (car.local ? "로컬 · " : car.demo ? "데모 · " : "") +
          "3D  /  렌더 " +
          car.photos.length +
          "장";
        text.append(desc);
        button.append(text);
        button.onclick = () => {
          toggleList(false);
          send(true, index);
          choose.focus();
        };
        return button;
      }),
    );
    $("#choose svg").toggleAttribute("hidden", cars.length < 2);
    choose.disabled = cars.length < 2;
  }
  function header(car) {
    $("strong").textContent = car.name;
    $("small").textContent = car.description;
    $("em").hidden = !car.local && !car.demo;
    $("em").textContent = car.local ? "로컬 미리보기" : "데모";
    $("#photos").disabled = !car.photos.length;
    strip.replaceChildren(
      ...car.photos.map(({ thumb }, i) => {
        const b = document.createElement("button"),
          img = new Image();
        img.src = thumb;
        img.alt = "렌더 사진 " + (i + 1);
        img.loading = "lazy";
        b.append(img);
        b.onclick = () => chooseFrame(i);
        return b;
      }),
    );
  }
  async function model(car) {
    const request = (load = new AbortController());
    try {
      viewer ??= stage(canvas, spinning);
      viewer.visible(!host.hidden);
      await viewer.show(car, request.signal);
      if (request.signal.aborted) return;
      loaded = true;
      if (frame < 0) note("");
    } catch {
      if (!request.signal.aborted) {
        load = null;
        if (frame < 0)
          note(
            "3D를 열 수 없습니다. WebGL 2 지원 여부와 모델의 텍스처·버퍼 파일을 확인하세요.",
          );
      }
    }
  }
  let zoom = 1,
    dx = 0,
    dy = 0;
  const fingers = new Map();
  function transform(next) {
    zoom = Math.max(1, Math.min(8, next));
    const clamp = (v, max) => Math.max(-max, Math.min(max, v));
    dx = clamp(dx, (area.clientWidth * (zoom - 1)) / 2);
    dy = clamp(dy, (area.clientHeight * (zoom - 1)) / 2);
    photo.style.transform =
      "translate(" + dx + "px," + dy + "px) scale(" + zoom + ")";
  }
  photo.onwheel = (e) => {
    e.preventDefault();
    transform(zoom * Math.exp(-e.deltaY * 0.002));
  };
  photo.ondblclick = () => transform(zoom > 1 ? 1 : 2);
  photo.onpointerdown = (e) => {
    photo.setPointerCapture(e.pointerId);
    fingers.set(e.pointerId, { x: e.clientX, y: e.clientY, start: e.clientX });
  };
  photo.onpointermove = (e) => {
    const point = fingers.get(e.pointerId);
    if (!point) return;
    const other = [...fingers.values()].find((p) => p !== point);
    if (other) {
      const len = (x, y) => Math.hypot(other.x - x, other.y - y);
      transform(
        (zoom * len(e.clientX, e.clientY)) / Math.max(1, len(point.x, point.y)),
      );
      point.start = other.start = NaN;
    } else {
      dx += e.clientX - point.x;
      dy += e.clientY - point.y;
      transform(zoom);
    }
    point.x = e.clientX;
    point.y = e.clientY;
  };
  photo.onpointerup = (e) => {
    const p = fingers.get(e.pointerId);
    fingers.delete(e.pointerId);
    if (p && zoom === 1 && Math.abs(e.clientX - p.start) > 45)
      change(e.clientX < p.start ? -1 : 1);
  };
  photo.onpointercancel = (e) => fingers.delete(e.pointerId);
  function render(index, n) {
    view = [index, n];
    if (dead || host.hidden || !cars.length) return;
    const car = cars[index] || cars[0];
    if (!suspended && current === car && frame === n) return;
    if (!suspended || current !== car) toggleList(false);
    suspended = false;
    if (car !== current) {
      load?.abort();
      load = null;
      loaded = false;
      current = car;
      carId = cars.indexOf(car);
      for (const [i, b] of [...listPanel.children].entries())
        press(b, i === carId);
      lastPhoto = 0;
      header(car);
      spinning(false);
    }
    frame = n;
    const still = car.photos[n];
    const isPhoto = !!still;
    press($("#orbit"), !isPhoto);
    press($("#photos"), isPhoto);
    canvas.hidden = $("#spin").hidden = isPhoto;
    photo.hidden = $("#original").hidden = !isPhoto;
    $("#prev").hidden = $("#next").hidden = !isPhoto || car.photos.length < 2;
    area.classList.toggle("still", isPhoto);
    viewer?.visible(!isPhoto && listPanel.hidden);
    for (const [i, b] of [...strip.children].entries()) press(b, i === n);
    $("#counter").textContent =
      (isPhoto ? n + 1 + " / " : "") +
      car.photos.length +
      (isPhoto ? "" : "장");
    if (isPhoto) {
      fingers.clear();
      lastPhoto = n;
      transform(1);
      strip.children[n]?.scrollIntoView({
        block: "nearest",
        inline: "nearest",
      });
      note("원본을 불러오는 중…");
      $("#original").href = still.src;
      photo.alt = car.name + " · 렌더 " + (n + 1);
      photo.onload = () => {
        note("");
        $("#hint").textContent =
          photo.naturalWidth + " × " + photo.naturalHeight + " px";
      };
      photo.onerror = () => note("렌더 사진을 열 수 없습니다.");
      photo.src = still.src;
    } else {
      photo.onload = photo.onerror = null;
      photo.removeAttribute("src");
      $("#hint").textContent = "드래그로 회전  ·  휠 또는 두 손가락으로 확대";
      note(loaded ? "" : "3D 모델을 불러오는 중…");
      if (!load) model(car);
    }
  }
  choose.onclick = () => toggleList(listPanel.hidden);
  $("#orbit").onclick = () => {
    toggleList(false);
    if (frame < 0 && !loaded && !load && current) model(current);
    else chooseFrame(-1);
  };
  $("#photos").onclick = () => {
    toggleList(false);
    chooseFrame(lastPhoto);
  };
  $("#prev").onclick = () => change(-1);
  $("#next").onclick = () => change(1);
  $("#spin").onclick = () => spinning(!spin);
  $("#in").onclick = () =>
    frame < 0 ? viewer?.zoom(0.8) : transform(zoom * 1.4);
  $("#out").onclick = () =>
    frame < 0 ? viewer?.zoom(1.25) : transform(zoom / 1.4);
  $("#reset").onclick = () => {
    spinning(false);
    frame < 0 ? viewer?.reset() : transform(1);
  };
  $("#expand").onclick = async () => {
    try {
      if (root.fullscreenElement) await document.exitFullscreen();
      else await $("article").requestFullscreen();
    } catch {
      note("이 브라우저에서는 창 최대화를 사용하세요.");
    }
  };
  host.onkeydown = (e) => {
    if (!listPanel.hidden && e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      toggleList(false);
      choose.focus();
      return;
    }
    if (!listPanel.hidden) {
      e.stopPropagation();
      return;
    }
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      e.preventDefault();
      e.stopPropagation();
      change(e.key === "ArrowLeft" ? -1 : 1);
    } else if (e.key === "Enter" || e.key === " ") e.stopPropagation();
  };
  const input = $("input");
  $("#files").onclick = () => input.click();
  input.onchange = async () => {
    const list = Array.from(input.files);
    input.value = "";
    const models = list.filter((f) => /\.(glb|gltf)$/i.test(f.name));
    if (models.length !== 1)
      return note("차량 모델 한 개와 해당 렌더 사진을 함께 선택하세요.");
    const file = models[0],
      textures = new Set();
    try {
      if (/\.gltf$/i.test(file.name)) {
        const doc = JSON.parse(await file.text());
        for (const img of doc.images || [])
          if (img.uri)
            textures.add(decodeURIComponent(img.uri.split("/").pop()));
      }
      if (dead) return;
      const refs = new Map(list.map((f) => [f.name, local(f)]));
      const photos = list
        .filter(
          (f) =>
            /\.(png|jpe?g|webp|avif)$/i.test(f.name) && !textures.has(f.name),
        )
        .sort((a, b) =>
          a.name.localeCompare(b.name, undefined, { numeric: true }),
        )
        .map((f) => ({ src: refs.get(f.name), thumb: refs.get(f.name) }));
      cars.push({
        name: file.name.replace(/\.[^.]+$/, ""),
        description: "현재 창에서만 표시 · 서버에 업로드되지 않음",
        model: refs.get(file.name),
        files: [],
        local: refs,
        photos,
      });
      setOptions();
      send(true, cars.length - 1);
    } catch {
      note("glTF와 연결된 파일을 확인하세요.");
    }
  };
  $("#files").disabled = true;
  fetch("/motors/catalog.json", {
    signal: controller.signal,
    cache: "no-cache",
  })
    .then((r) => r.json())
    .then((catalog) => {
      if (dead) return;
      cars = catalog;
      setOptions();
      if (cars.length) render(...view);
      else note("내 파일 열기에서 모델과 렌더 사진을 함께 선택하세요.");
    })
    .catch(() => note("차량 목록을 불러올 수 없습니다."))
    .finally(() => ($("#files").disabled = false));
  return {
    render,
    suspend() {
      if (!suspended) {
        if (root.fullscreenElement) document.exitFullscreen().catch(() => {});
        viewer?.visible(false);
        suspended = true;
      }
    },
    destroy() {
      dead = true;
      controller.abort();
      load?.abort();
      viewer?.destroy();
      urls.forEach((url) => URL.revokeObjectURL(url));
    },
  };
}
