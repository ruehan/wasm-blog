const uiText = (ko, en) => globalThis.document?.documentElement?.lang === "en" ? en : ko;
// Build the gallery from public previews. Full-size renders and geometry
// are only requested after the visitor enters an exhibit.
function element(parent, tag, cls, text) {
  const el = document.createElement(tag);
  el.className = cls;
  if (text) el.textContent = text;
  parent.append(el);
  return el;
}
export function collection(container, cars, open) {
  container.replaceChildren();
  for (const [index, car] of cars.entries()) {
    const entry = element(container, "div", "exhibit");
    entry.setAttribute("role", "group");
    entry.setAttribute("aria-label", car.name);
    const prints = element(entry, "div", "prints");

    const background = element(prints, "button", "art");
    background.setAttribute("aria-label", car.name + uiText(" 열기", " · Open"));
    background.onclick = () => open(index, car.viewer ? 0 : -1);
    const image = element(background, "img", "");
    const cover = car.cover || car.photos[0]?.src;
    if (cover) image.src = cover;
    else image.hidden = true;
    image.alt = car.name;
    image.loading = index ? "lazy" : "eager";
    if (!cover) element(background, "span", "", "3D");
    if (car.photos.length >= 4) {
      const angles = element(prints, "div", "angles");
      for (const i of [1, 2, 3]) {
        const shot = element(angles, "button", "");
        shot.setAttribute(
          "aria-label",
          car.name + " · " + (car.views?.[i] || uiText("사진 ", "Photo ") + (i + 1)),
        );
        const img = element(shot, "img", "");
        img.loading = "lazy";
        img.src = car.photos[i].thumb;
        img.alt = "";
        shot.onclick = () => open(index, i);
      }
    }
    const caption = element(entry, "div", "caption");
    element(caption, "h2", "", car.name);
    if (car.description && !car.local)
      element(caption, "p", "", car.description);
    if (car.crew) element(caption, "p", "crew", car.crew);
    const controls = element(caption, "div", "actions");
    if (car.photos.length) {
      const still = element(
        controls,
        "button",
        "enter",
        car.viewer ? "4K" : uiText("사진", "Photos"),
      );
      still.setAttribute("aria-label", uiText("렌더 사진 보기", "View renders"));
      still.onclick = () => open(index, 0);
    }
    const turn = element(controls, "button", "turn", "360°");
    turn.setAttribute("aria-label", uiText("360도 회전 보기", "360° view"));
    turn.onclick = () => open(index, -1);
  }
}

// Keep the controls inside the fullscreen surface and reuse the viewer's
// existing buttons so camera state and keyboard shortcuts stay in sync.
function immersiveControls(doc) {
  const get = (id) => doc.getElementById(id);
  const screen = get("screen");
  const hud = element(screen, "div", "hud");
  const nav = doc.querySelector("nav");
  get("still").textContent = "4K";
  get("still").setAttribute("aria-label", uiText("4K 렌더 사진", "4K renders"));
  get("live").textContent = "360°";
  get("live").setAttribute("aria-label", uiText("360도 회전 보기", "360° view"));
  get("spin").setAttribute("aria-label", uiText("자동 회전", "Auto rotate"));
  hud.append(get("collection"), nav, get("big"));
  const livery = doc.querySelector(".livery");
  if (livery) hud.append(livery);
  element(hud, "div", "rail").append(get("shots"), get("spin"));

  const win = doc.defaultView;
  let timer;
  const hide = () => {
    if (!hud.querySelector(":focus-visible")) screen.classList.add("quiet");
  };
  function reveal() {
    win.clearTimeout(timer);
    screen.classList.remove("quiet");
    timer = win.setTimeout(hide, 2000);
  }
  doc.addEventListener("pointermove", (event) => {
    if (event.buttons && event.target === get("frame")) hide();
    else reveal();
  });
  for (const event of [
    "pointerdown",
    "pointerup",
    "pointercancel",
    "keydown",
    "focusin",
  ])
    doc.addEventListener(event, reveal);
  doc.addEventListener("wheel", hide, { passive: true });
  reveal();
}

// Keep the original renderer, material decoding and camera interpolation in
// their own document. Only expose the reviewed local viewer, never user HTML.
export function sceneViewer(root, car, frame, send) {
  const iframe = document.createElement("iframe");
  iframe.title = car.name + uiText(" · 4K 사진과 실시간 360°", " · 4K renders and live 360°");
  iframe.allowFullscreen = true;
  if (
    ![
      "/motors/rally-japan/viewer.html",
      "/motors/gmr-001/viewer.html",
      "/motors/elantra-n-tcr/viewer.html",
    ].includes(car.viewer)
  )
    throw Error("Unknown garage viewer");
  iframe.src = uiText(car.viewer, car.viewer.replace("viewer.html", "viewer.en.html"));
  let observer, doc;
  iframe.onload = () => {
    doc = iframe.contentDocument;
    const get = (id) => doc.getElementById(id);
    if (!get("shots")?.children.length) {
      const back = document.createElement("button");
      back.className = "failure";
      back.textContent = uiText("뷰어를 불러오지 못했습니다. 차량 목록으로 돌아가기", "Viewer unavailable. Back to cars");
      back.onclick = () => send(true, -1);
      iframe.replaceWith(back);
      return;
    }
    immersiveControls(doc);
    const shots = [...get("shots").children];
    get("collection").onclick = () => send(true, -1);
    doc.addEventListener("pointerdown", () => send(false, -2), true);
    const active = () =>
      get("live").getAttribute("aria-pressed") === "true"
        ? -1
        : shots.findIndex(
            (button) => button.getAttribute("aria-pressed") === "true",
          );
    observer = new MutationObserver(() => {
      const next = active();
      if (next !== frame) {
        frame = next;
        send(false, next);
      }
    });
    for (const button of [...shots, get("live")])
      observer.observe(button, { attributeFilter: ["aria-pressed"] });
    if (matchMedia("(pointer: coarse)").matches)
      get("quality").value = "balanced";
    if (frame < 0) get("live").click();
    else (shots[frame] || shots[0]).click();
    get("frame").focus({ preventScroll: true });
  };
  root.append(iframe);
  return {
    suspend() {
      if (doc?.fullscreenElement) doc.exitFullscreen().catch(() => {});
      doc?.querySelector("#spin[aria-pressed=true]")?.click();
      if (doc?.getElementById("bench")?.hidden === false)
        doc.getElementById("run").click();
    },
    destroy() {
      observer?.disconnect();
      root.querySelector(".failure")?.remove();
      iframe.onload = null;
      iframe.remove();
    },
  };
}
