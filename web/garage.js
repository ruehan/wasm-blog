const uiText = (ko, en) => globalThis.document?.documentElement?.lang === "en" ? en : ko;
import css from "./garage.css";
import { collection, sceneViewer } from "./collection.js";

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
    uiText('<header><div class="identity"><div class="row"><button id="choose" aria-label="차량 목록">', "<header><div class=\"identity\"><div class=\"row\"><button id=\"choose\" aria-label=\"Cars\">") +
    icon("left") +
    uiText("<strong>개러지</strong>", "<strong>Garage</strong>") +
    "</button><em hidden></em></div><small></small></div>" +
    uiText('<h1>차량 앨범</h1><nav>', "<h1>Car collection</h1><nav>") +
    btn("orbit", uiText("3D 보기", "3D view"), "cube", uiText("3D 보기", "3D view")) +
    btn("photos", uiText("렌더 사진", "Renders"), "photo", uiText("렌더 사진", "Renders")) +
    "</nav>" +
    uiText('<button id="files" title="GLB 또는 glTF와 렌더 사진을 함께 선택 · 이 기기에서만 미리보기" aria-label="내 파일 열기">', "<button id=\"files\" title=\"Select a GLB or glTF with renders for a local preview\" aria-label=\"Open files\">") +
    icon("folder") +
    uiText('<span>내 파일 열기</span></button><input type="file" multiple hidden accept=".glb,.gltf,.bin,.png,.jpg,.jpeg,.webp,.avif"></header>', "<span>Open files</span></button><input type=\"file\" multiple hidden accept=\".glb,.gltf,.bin,.png,.jpg,.jpeg,.webp,.avif\"></header>") +
    uiText('<section><canvas aria-label="드래그로 회전하고 휠이나 두 손가락으로 확대" tabindex="0"></canvas><img id="photo" hidden draggable="false">', "<section><canvas aria-label=\"Drag to orbit, scroll or pinch to zoom\" tabindex=\"0\"></canvas><img id=\"photo\" hidden draggable=\"false\">") +
    btn("prev", uiText("이전 사진", "Previous photo"), "left", "", "arrow") +
    btn("next", uiText("다음 사진", "Next photo"), "right", "", "arrow") +
    uiText('<a id="original" target="_blank" rel="noopener" hidden>원본 보기</a>', "<a id=\"original\" target=\"_blank\" rel=\"noopener\" hidden>View original</a>") +
    btn("expand", uiText("전체 화면", "Full screen"), "expand") +
    '<div class="tools">' +
    btn("spin", uiText("자동 회전", "Auto rotate"), "play", uiText("자동 회전", "Auto rotate")) +
    btn("out", uiText("축소", "Zoom out"), "minus") +
    btn("in", uiText("확대", "Zoom in"), "plus") +
    btn("reset", uiText("시점 초기화", "Reset view"), "reset") +
    "</div>" +
    uiText('<div id="cars" aria-label="모델 목록" hidden></div><output>차량을 불러오는 중…</output></section>', "<div id=\"cars\" aria-label=\"Models\" hidden></div><output>Loading cars…</output></section>") +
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
    exhibit,
    view = [-1, -1],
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
      icon(v ? "pause" : "play") + (v ? uiText("회전 정지", "Stop rotation") : uiText("자동 회전", "Auto rotate"));
  }
  const article = $("article");
  function setOptions() {
    collection(listPanel, cars, (id, n) => {
      send(true, id);
      if (n >= 0) chooseFrame(n);
    });
  }
  function header(car) {
    $("strong").textContent = car.name;
    $("small").textContent = car.description;
    $("em").hidden = !car.local && !car.demo;
    $("em").textContent = car.local ? uiText("로컬 미리보기", "Local preview") : uiText("데모", "Demo");
    $("#photos").disabled = !car.photos.length;
    strip.replaceChildren(
      ...car.photos.map(({ thumb }, i) => {
        const b = document.createElement("button"),
          img = new Image();
        img.src = thumb;
        img.alt = uiText("렌더 사진 ", "Render ") + (i + 1);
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
      const { stage } = await import("./garage-scene.js");
      if (request.signal.aborted) return;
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
            uiText("3D를 열 수 없습니다. WebGL 2 지원 여부와 모델의 텍스처·버퍼 파일을 확인하세요.", "Unable to open 3D view. Check WebGL 2 support and the texture and buffer files."),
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
    const car = cars[index] ?? null;
    if (!suspended && current === car && frame === n) return;
    suspended = false;
    const changed = car !== current;
    frame = n;
    if (changed) {
      load?.abort();
      load = null;
      loaded = false;
      exhibit?.destroy();
      exhibit = null;
      spinning(false);
      viewer?.visible(false);
      photo.onload = photo.onerror = null;
      photo.removeAttribute("src");
      current = car;
      lastPhoto = 0;
      article.hidden = !!car?.viewer;
      article.classList.toggle("shelf", !car);
      listPanel.hidden = !!car;
      note("");
      if (car?.viewer) exhibit = sceneViewer(root, car, n, send);
      else if (car) header(car);
    }
    if (!car || exhibit) return;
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
      (isPhoto ? "" : uiText("장", " photos"));
    if (isPhoto) {
      fingers.clear();
      lastPhoto = n;
      transform(1);
      strip.children[n]?.scrollIntoView({
        block: "nearest",
        inline: "nearest",
      });
      note(uiText("원본을 불러오는 중…", "Loading original…"));
      $("#original").href = still.src;
      photo.alt = car.name + uiText(" · 렌더 ", " · Render ") + (n + 1);
      photo.onload = () => {
        note("");
        $("#hint").textContent =
          photo.naturalWidth + " × " + photo.naturalHeight + " px";
      };
      photo.onerror = () => note(uiText("렌더 사진을 열 수 없습니다.", "Could not open render."));
      photo.src = still.src;
    } else {
      photo.onload = photo.onerror = null;
      photo.removeAttribute("src");
      $("#hint").textContent = uiText("드래그로 회전  ·  휠 또는 두 손가락으로 확대", "Drag to orbit · Scroll or pinch to zoom");
      note(loaded ? "" : uiText("3D 모델을 불러오는 중…", "Loading 3D model…"));
      if (!load) model(car);
    }
  }
  choose.onclick = () => send(true, -1);
  $("#orbit").onclick = () => {
    if (frame < 0 && !loaded && !load && current) model(current);
    else chooseFrame(-1);
  };
  $("#photos").onclick = () => {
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
      note(uiText("이 브라우저에서는 창 최대화를 사용하세요.", "Maximize the window in this browser."));
    }
  };
  host.onkeydown = (e) => {
    if (!listPanel.hidden || exhibit) {
      if (e.key === "Enter" || e.key === " ") e.stopPropagation();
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
      return note(uiText("차량 모델 한 개와 해당 렌더 사진을 함께 선택하세요.", "Select one car model and its renders."));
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
        description: uiText("현재 창에서만 표시 · 서버에 업로드되지 않음", "Only visible in this window · No upload"),
        model: refs.get(file.name),
        files: [],
        local: refs,
        photos,
      });
      setOptions();
      send(true, cars.length - 1);
    } catch {
      note(uiText("glTF와 연결된 파일을 확인하세요.", "Check the linked glTF files."));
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
      if (document.documentElement.lang === "en") {
        for (const car of cars) {
          const angles = ["Front three-quarter", "Side", "Rear three-quarter", "High angle"];
          if (car.viewer === "/motors/elantra-n-tcr/viewer.html") {
            car.description = "Three 2024 Elantra N TCRs from the Nürburgring 24 Hours, the TCR World Tour in Macau and IMSA in Canada.";
            car.views = ["#831", "#105", "#33"].flatMap(name => angles.map(angle => name + " · " + angle));
          } else if (car.viewer === "/motors/gmr-001/viewer.html") {
            car.crew = "Drivers P. Derani · M. Jaubert · A. Lotterer";
            car.description = "Genesis Magma Racing’s No. 17 hypercar made its 24 Hours of Le Mans debut in 2026.";
            car.views = ["Le Mans", "Season"].flatMap(name => angles.map(angle => name + " · " + angle));
          } else if (car.viewer === "/motors/rally-japan/viewer.html") {
            car.crew = "Driver T. Neuville · Co-driver M. Wydaeghe";
            car.description = "Hyundai’s No. 11 rally car from the 2024 Rally Japan.";
            car.views = angles;
          }
        }
      }
      setOptions();
      if (cars.length) render(...view);
      else note(uiText("내 파일 열기에서 모델과 렌더 사진을 함께 선택하세요.", "Select the model and renders together in Open files."));
    })
    .catch(() => note(uiText("차량 목록을 불러올 수 없습니다.", "Could not load cars.")))
    .finally(() => ($("#files").disabled = false));
  return {
    render,
    suspend() {
      if (!suspended) {
        if (root.fullscreenElement) document.exitFullscreen().catch(() => {});
        exhibit?.suspend();
        viewer?.visible(false);
        suspended = true;
      }
    },
    destroy() {
      dead = true;
      controller.abort();
      load?.abort();
      exhibit?.destroy();
      viewer?.destroy();
      urls.forEach((url) => URL.revokeObjectURL(url));
    },
  };
}
