const uiText = (ko, en) => globalThis.document?.documentElement?.lang === "en" ? en : ko;
import { el, button, css, baseMap } from "./cartography.js";
import theme from "./atlas.css";

export function mount(host, data, image, act) {
  const root = host.attachShadow({ mode: "open" });
  el(root, "style", "", css + theme);
  const { photos, album } = data;
  const frame = el(root, "div", "atlas");
  const mapBox = el(frame, "div", "basemap");
  const pins = el(frame, "div", "pins");
  const top = el(frame, "div", "top");
  button(top, album === null ? uiText("앨범 보기", "View album") : uiText("‹ 사진 목록", "‹ Photos"), () => act(-1));
  const info = el(top, "div", "info");
  const years = el(top, "select", "glass");
  years.setAttribute("aria-label", uiText("촬영 연도", "Year taken"));
  years.add(new Option(uiText("모든 연도", "All years"), ""));
  const year = (p) => (p.place.taken || p.date).slice(0, 4);
  for (const y of [...new Set(photos.map(year).filter(Boolean))]
    .sort()
    .reverse())
    years.add(new Option(y + uiText("년", ""), y));
  years.hidden = years.length < 3;
  const locations = el(top, "select", "places");
  locations.setAttribute("aria-label", uiText("장소별 방문 기록", "Visit history"));
  const names = new Intl.DisplayNames([uiText("ko", "en")], { type: "region" });
  const locationKey = (p) =>
    JSON.stringify([p.place.country, p.place.label || p.title]);
  function visits(rows) {
    const groups = new Map();
    for (const p of rows) {
      const key = locationKey(p);
      if (!groups.has(key)) groups.set(key, new Set());
      groups.get(key).add(when(p).slice(0, 10) || "album" + p.a);
    }
    const prev = locations.value;
    locations.replaceChildren(new Option(uiText("모든 장소", "All places"), ""));
    for (const [key, days] of groups) {
      const [code, name] = JSON.parse(key);
      locations.add(
        new Option(
          [code && names.of(code), name, days.size + uiText("회", " visits")]
            .filter(Boolean)
            .join(" · "),
          key,
        ),
      );
    }
    locations.hidden = groups.size < 2;
    if (groups.has(prev)) locations.value = prev;
  }
  const fit = button(top, uiText("전체", "All"), () => {
    pause();
    overview();
  });
  const toggle = button(top, uiText("사진", "Photos"), () => {
    pause();
    grid = !grid;
    render();
  });
  const panel = el(frame, "div", "panel");
  const caption = el(panel, "div", "caption");
  const title = el(caption, "div", "title");
  const sub = el(caption, "div", "sub");
  const replay = button(caption, uiText("▶ 다시 보기", "▶ Replay"), play);
  button(caption, uiText("크게 보기", "Enlarge"), () => act(selected.a, selected.p));
  const rail = el(panel, "div", "rail");
  const empty = el(frame, "div", "empty");
  const cache = new Map();
  function thumb(photo) {
    if (!cache.has(photo)) {
      const bytes = image(photo.a, photo.p);
      cache.set(
        photo,
        URL.createObjectURL(
          new Blob([bytes], {
            type: photo.place.file.toLowerCase().endsWith(".png")
              ? "image/png"
              : "image/jpeg",
          }),
        ),
      );
    }
    return cache.get(photo);
  }
  let selected,
    grid = false,
    timer,
    base,
    items = [],
    visible = [],
    markers = [];
  try {
    base = baseMap(mapBox, true);
  } catch {
    mapBox.hidden = true;
    grid = true;
    toggle.hidden = fit.hidden = true;
  }
  const map = base?.map;
  const coord = (p) => [p.place.lng, p.place.lat];
  const point = (p) => {
    const [x, y] = coord(p);
    return map.project([
      x + 360 * Math.round((map.getCenter().lng - x) / 360),
      y,
    ]);
  };
  const when = (p) => p.place.taken || p.date;
  function overview() {
    if (!map || !items.length) return;
    const xs = items.map((p) => p.place.lng),
      ys = items.map((p) => p.place.lat);
    const wrap = xs.map((x) => (x < 0 ? x + 360 : x));
    const span = (a) => Math.max(...a) - Math.min(...a);
    const lng = span(wrap) < span(xs) ? wrap : xs;
    const pad = Math.min(
      70,
      mapBox.clientHeight * 0.17,
      mapBox.clientWidth * 0.16,
    );
    map.fitBounds(
      [
        [Math.min(...lng), Math.min(...ys)],
        [Math.max(...lng), Math.max(...ys)],
      ],
      {
        duration: 0,
        maxZoom: 11,
        padding: {
          left: pad,
          right: pad,
          top: pad + 12,
          bottom: Math.min(175, mapBox.clientHeight * 0.39),
        },
      },
    );
  }
  function pause() {
    clearInterval(timer);
    timer = null;
    replay.textContent = uiText("▶ 다시 보기", "▶ Replay");
  }
  function play() {
    if (timer) {
      pause();
      return;
    }
    let i = 0;
    replay.textContent = uiText("Ⅱ 멈춤", "Ⅱ Pause");
    select(items[i++]);
    timer = setInterval(() => {
      if (i >= items.length) pause();
      else select(items[i++]);
    }, 3200);
  }
  function select(p) {
    if (map?.isMoving()) map.stop();
    selected = p;
    grid = false;
    if (map)
      map.easeTo({
        center: coord(p),
        zoom: p.place.mode === "city" ? 9 : 12,
        offset: [0, -Math.min(50, mapBox.clientHeight * 0.09)],
        duration: 700,
      });
    render();
  }
  function updateRoute() {
    if (!map) return;
    const lines = [];
    const days = [...new Set(items.map((p) => when(p).slice(0, 10)))];
    for (let i = 1; i < items.length; i++) {
      const a = items[i - 1],
        b = items[i];
      if (a.a !== b.a || locations.value) continue;
      const start = coord(a),
        end = coord(b);
      end[0] += 360 * Math.round((start[0] - end[0]) / 360);
      lines.push({
        type: "Feature",
        geometry: { type: "LineString", coordinates: [start, end] },
        properties: {
          day: when(a).slice(0, 10),
          color: ["#1477cf", "#da633a", "#10846b", "#8848cd"][
            days.indexOf(when(a).slice(0, 10)) % 4
          ],
        },
      });
    }
    const source = { type: "FeatureCollection", features: lines };
    if (map.getSource("journey")) map.getSource("journey").setData(source);
    else {
      map.addSource("journey", { type: "geojson", data: source });
      map.addLayer({
        id: "journey",
        type: "line",
        source: "journey",
        paint: {
          "line-color": ["get", "color"],
          "line-width": 3,
          "line-dasharray": [2, 2],
          "line-opacity": 0.78,
        },
      });
    }
  }
  function position() {
    for (const { pin, p } of markers) {
      const { x, y } = point(p);
      pin.style.transform =
        "translate(" +
        Math.round(x) +
        "px," +
        Math.round(y) +
        "px) translate(-50%,-50%)";
    }
  }
  function cluster() {
    pins.replaceChildren();
    markers = [];
    if (!map) return;
    const groups = [];
    for (const p of visible) {
      const { x, y } = point(p);
      const group = groups.find(
        (g) => Math.abs(g.x - x) < 68 && Math.abs(g.y - y) < 68,
      );
      if (group) group.photos.push(p);
      else groups.push({ x, y, photos: [p] });
    }
    for (const group of groups) {
      const list = group.photos;
      const active = list.includes(selected);
      const p = active ? selected : list[0];
      const pin = button(
        pins,
        "",
        () => {
          pause();
          if (list.length === 1) {
            if (active) act(p.a, p.p);
            else select(p);
            return;
          }
          const same = list.every(
            (q) => q.place.lat === p.place.lat && q.place.lng === p.place.lng,
          );
          if (same || map.getZoom() > 16)
            select(list[(list.indexOf(selected) + 1) % list.length]);
          else
            map.easeTo({
              center: coord(p),
              zoom: map.getZoom() + 2,
              duration: 450,
            });
        },
        "pin",
      );
      pin.setAttribute(
        "aria-label",
        (p.place.label || p.title) + " · " + list.length + uiText("장", " photos"),
      );
      pin.setAttribute("aria-pressed", active);
      const img = el(pin, "img", "");
      img.alt = "";
      img.src = thumb(p);
      if (list.length > 1) el(pin, "b", "", String(list.length));
      markers.push({ pin, p });
    }
    position();
  }
  function render() {
    frame.classList.toggle("grid", grid);
    toggle.textContent = grid ? uiText("지도", "Map") : uiText("사진", "Photos");
    fit.hidden = grid || !map;
    pins.hidden = grid;
    visible =
      grid || !map
        ? items
        : items.filter((p) => {
            const { x, y } = point(p);
            return (
              x >= 0 &&
              y >= 0 &&
              x <= mapBox.clientWidth &&
              y <= mapBox.clientHeight
            );
          });
    if (!visible.includes(selected) && !map?.isMoving()) selected = visible[0];
    panel.hidden = !visible.length;
    empty.hidden = !!visible.length;
    empty.textContent = items.length
      ? uiText("이 지역에 공개된 사진이 없어요", "No published photos in this area")
      : uiText("아직 공개된 촬영 장소가 없어요", "No published locations yet");
    if (!photos.length) {
      toggle.hidden = fit.hidden = info.hidden = true;
    }
    cluster();
    if (!selected) return;
    const place = selected.place;
    title.textContent = [
      ...new Set([place.label, selected.title].filter(Boolean)),
    ].join(" · ");
    sub.textContent = [
      when(selected).replace("T", " "),
      place.mode === "city" ? uiText("도시 중심", "City center") : null,
      selected.caption || selected.album,
    ]
      .filter(Boolean)
      .join("  ·  ");
    replay.hidden = items.length < 2 || !map;
    rail.replaceChildren();
    for (const p of visible) {
      const b = button(rail, "", () => {
        pause();
        if (!map || (!grid && selected === p)) act(p.a, p.p);
        else select(p);
      });
      b.setAttribute("aria-pressed", p === selected);
      const img = el(b, "img", "");
      img.alt = p.title;
      img.loading = "lazy";
      img.src = thumb(p);
      if (grid) el(b, "span", "", p.place.label || p.title);
    }
    if (!grid)
      rail
        .querySelector('[aria-pressed="true"]')
        ?.scrollIntoView({ block: "nearest", inline: "center" });
  }
  function filter() {
    pause();
    items = photos
      .filter((p) => !years.value || year(p) === years.value)
      .sort((a, b) => a.a - b.a || when(a).localeCompare(when(b)) || a.p - b.p);
    visits(items);
    if (locations.value)
      items = items.filter((p) => locationKey(p) === locations.value);
    const countries = new Set(
      items.map((p) => p.place.country).filter(Boolean),
    );
    const places = new Set(items.map(locationKey));
    info.textContent =
      album ||
      [
        countries.size ? countries.size + uiText("개국", " countries") : "",
        places.size + uiText("곳", " places"),
        items.length + uiText("장", " photos"),
      ]
        .filter(Boolean)
        .join(" · ");
    selected = items[0];
    overview();
    if (map?.getSource("journey")) updateRoute();
    render();
  }
  years.onchange = () => {
    locations.value = "";
    filter();
  };
  locations.onchange = filter;
  map?.on("style.load", updateRoute);
  map?.on("move", position);
  map?.on("moveend", render);
  map?.on("resize", render);
  map?.on("movestart", (e) => {
    if (e.originalEvent) pause();
  });
  frame.onkeydown = (e) => {
    if (!items.length || e.target.tagName === "SELECT") return;
    if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      e.preventDefault();
      e.stopPropagation();
      pause();
      select(
        items[
          (items.indexOf(selected) +
            (e.key === "ArrowLeft" ? -1 : 1) +
            items.length) %
            items.length
        ],
      );
    }
  };
  filter();
  return {
    pause,
    destroy() {
      pause();
      base?.destroy();
      for (const url of cache.values()) URL.revokeObjectURL(url);
    },
  };
}
