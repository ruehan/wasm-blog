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
    const main = element(entry, "div", "cover");
    const background = element(main, "button", "art");
    background.setAttribute("aria-label", car.name + " 열기");
    background.onclick = () => open(index, car.viewer ? 0 : -1);
    const image = element(background, "img", "");
    const cover = car.cover || car.photos[0]?.src;
    if (cover) image.src = cover;
    else image.hidden = true;
    image.alt = car.name;
    image.loading = index ? "lazy" : "eager";
    const copy = element(main, "div", "caption");
    const intro = element(copy, "div", "event");
    if (car.number) element(intro, "b", "plate", car.number);
    element(intro, "span", "", car.description);
    element(copy, "h2", "", car.name);
    element(copy, "p", "", car.crew || car.make);
    const controls = element(main, "div", "actions");
    const still = element(
      controls,
      "button",
      "enter",
      car.viewer ? "4K 사진 보기" : "렌더 사진",
    );
    still.disabled = !car.photos.length;
    still.onclick = () => open(index, 0);
    element(controls, "button", "turn", "360° 회전").onclick = () =>
      open(index, -1);
    const foot = element(entry, "div", "angles");
    const info = element(foot, "div", "place");
    element(info, "b", "", car.make || car.name);
    element(info, "small", "", car.location || car.description);
    const strip = element(foot, "div", "frames");
    for (const [shot, photo] of car.photos.entries()) {
      const b = element(strip, "button", "");
      const img = element(b, "img", "");
      img.src = photo.thumb;
      img.alt = "";
      img.loading = "lazy";
      element(
        b,
        "span",
        "",
        car.views?.[shot] || String(shot + 1).padStart(2, "0"),
      );
      b.onclick = () => open(index, shot);
    }
  }
}

// Keep the original renderer, material decoding and camera interpolation in
// their own document. Only expose the reviewed local viewer, never user HTML.
export function rallyViewer(root, frame, send) {
  const iframe = document.createElement("iframe");
  iframe.title = "Rally Japan · 4K 사진과 실시간 360°";
  iframe.allowFullscreen = true;
  iframe.src = "/motors/rally-japan/viewer.html";
  let observer, doc;
  iframe.onload = () => {
    doc = iframe.contentDocument;
    const get = (id) => doc.getElementById(id);
    if (!get("shots")?.children.length) {
      const back = document.createElement("button");
      back.className = "failure";
      back.textContent = "뷰어를 불러오지 못했습니다. 차량 목록으로 돌아가기";
      back.onclick = () => send(true, -1);
      iframe.replaceWith(back);
      return;
    }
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
