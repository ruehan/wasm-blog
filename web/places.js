import exifr from "exifr";
import { baseMap, el, button, css } from "./cartography.js";
import editorCSS from "./places.css";

let directory;
function cities() {
  return (directory ??= fetch("/atlas/cities.json")
    .then((r) => {
      if (!r.ok) throw Error();
      return r.json();
    })
    .catch(() => {
      directory = null;
      throw Error("도시 목록을 불러오지 못했습니다.");
    }));
}
function nearest(list, lng, lat) {
  let best,
    dist = Infinity;
  const scale = Math.cos((lat * Math.PI) / 180);
  for (const row of list) {
    const dy = row[1] - lat;
    if (dy * dy >= dist) continue;
    const dx = (((row[0] - lng + 540) % 360) - 180) * scale;
    const d = dx * dx + dy * dy;
    if (d < dist) {
      dist = d;
      best = row;
    }
  }
  return best;
}
function timestamp(d) {
  if (!(d instanceof Date) || !Number.isFinite(+d)) return "";
  return new Date(+d - d.getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 16);
}
function metadata(data) {
  return exifr
    .parse(data, {
      pick: [
        "GPSLatitude",
        "GPSLongitude",
        "GPSLatitudeRef",
        "GPSLongitudeRef",
        "DateTimeOriginal",
      ],
    })
    .catch(() => null);
}

// Called only by the explicit batch action. Never include original coordinates
// or capture times, and leave previously chosen locations unchanged.
export async function citySuggestions(files) {
  const results = [];
  for (const [file, data] of files) {
    const tags = await metadata(data);
    if (!Number.isFinite(tags?.latitude) || !Number.isFinite(tags?.longitude))
      continue;
    const [lng, lat, label, country] = nearest(
      await cities(),
      tags.longitude,
      tags.latitude,
    );
    results.push({ file, mode: "city", lng, lat, label, country, taken: "" });
  }
  return results;
}

export function edit(container, source, files, update, selected) {
  const rows = source.value.split("\n");
  const photos = new Map();
  const saved = new Map();
  for (const row of rows.slice(2)) {
    const [name, title] = row.split("|").map((x) => x.trim());
    if (name.startsWith("images/") && files[name.slice(7)])
      photos.set(name, title || name);
    if (row.trim().startsWith("place:")) {
      const data = JSON.parse(row.trim().slice(6));
      saved.set(data.file, data);
    }
  }
  if (!photos.size) throw Error("먼저 앨범에 사진을 추가하세요.");
  const holder = el(container, "div", "placeEditor");
  const root = holder.attachShadow({ mode: "open" });
  el(root, "style", "", css + editorCSS);
  const modal = el(root, "dialog", "editor");
  modal.setAttribute("aria-label", "사진 위치");
  const header = el(modal, "div", "bar");
  const picker = el(header, "select", "");
  picker.setAttribute("aria-label", "사진 선택");
  for (const [file, name] of photos) picker.add(new Option(name, file));
  if (selected && photos.has(selected)) picker.value = selected;
  button(header, "닫기", () => modal.close());
  const layout = el(modal, "div", "layout");
  const preview = el(layout, "div", "preview");
  const img = el(preview, "img", "");
  const mapBox = el(preview, "div", "map");
  const form = el(layout, "div", "controls");
  function field(label, tag, type) {
    const box = el(form, "label", "", label);
    const input = el(box, tag, "");
    if (type) input.type = type;
    return input;
  }
  const mode = field("위치 공개 범위", "select");
  mode.add(new Option("비공개", "private"));
  mode.add(new Option("지역만 · 가까운 도시 중심", "city"));
  mode.add(new Option("정확한 위치", "exact"));
  const coords = el(form, "div", "coords");
  const lat = field("위도", "input", "number"),
    lng = field("경도", "input", "number");
  lat.step = lng.step = "any";
  coords.append(lat.parentNode, lng.parentNode);
  const label = field("장소 이름", "input", "text");
  label.maxLength = 80;
  const taken = field("공개할 촬영 시각 · 선택", "input", "datetime-local");
  const hint = el(form, "div", "hint");
  hint.setAttribute("role", "status");
  const actions = el(form, "div", "bar");
  button(actions, "EXIF 읽기", () => load(true));
  const apply = button(actions, "적용", save, "apply");
  const credit = el(modal, "div", "credit");
  credit.innerHTML =
    '도시 정보 <a href="https://www.geonames.org/" target="_blank" rel="noreferrer">GeoNames</a> · <a href="https://creativecommons.org/licenses/by/4.0/" target="_blank" rel="noreferrer">CC BY 4.0</a> · 도시 중심점 추정';
  modal.showModal();
  let base,
    url,
    version = 0,
    city,
    prevLabel = "";
  try {
    base = baseMap(mapBox);
    const pin = el(preview, "div", "cross");
    const detail = button(
      preview,
      "상세 지도",
      () => {
        if (
          !confirm(
            "OpenFreeMap에 편집 창을 닫을 때까지 사진을 전환할 때마다 해당 지역의 지도 타일을 요청합니다. 사진은 전송하지 않습니다. 계속할까요?",
          )
        )
          return;
        detail.remove();
        base.streets();
      },
      "detail",
    );
    base.map.on("click", (e) => setPoint(e.lngLat.lng, e.lngLat.lat));
    base.map.on("move", () => {
      if (!valid()) return;
      const p = base.map.project([Number(lng.value), Number(lat.value)]);
      pin.style.left = p.x + "px";
      pin.style.top = mapBox.offsetTop + p.y + "px";
    });
  } catch {
    mapBox.hidden = true;
  }
  const valid = () =>
    lat.value !== "" &&
    lng.value !== "" &&
    Math.abs(+lat.value) <= 90 &&
    Math.abs(+lng.value) <= 180;
  function setPoint(x, y) {
    lng.value = ((((x % 360) + 540) % 360) - 180).toFixed(6);
    lat.value = y.toFixed(6);
    refresh();
  }
  async function refresh() {
    const v = ++version;
    const privateMode = mode.value === "private";
    label.disabled = taken.disabled = privateMode;
    city = null;
    apply.disabled = !privateMode;
    const cross = root.querySelector(".cross");
    if (cross) cross.hidden = !valid();
    if (!valid()) {
      hint.textContent =
        "사진에 GPS가 없으면 지도를 누르거나 좌표를 입력하세요.";
      return;
    }
    const x = +lng.value,
      y = +lat.value;
    base?.map.jumpTo({ center: [x, y], zoom: Math.max(base.map.getZoom(), 5) });
    hint.textContent = privateMode
      ? "위치와 촬영 시각을 앨범에 기록하지 않아요."
      : "가까운 도시를 찾는 중…";
    try {
      const list = await cities();
      if (v !== version) return;
      city = nearest(list, x, y);
      if (!label.value || label.value === prevLabel) label.value = city[2];
      prevLabel = city[2];
      if (!privateMode)
        hint.textContent =
          mode.value === "city"
            ? city[2] + " (" + city[3] + ") 중심으로 표시해요."
            : "입력한 정확한 좌표가 공개됩니다.";
    } catch {
      if (v !== version) return;
      hint.textContent =
        "도시 정보를 불러오지 못했어요. 정확한 위치 또는 비공개를 선택하세요.";
    }
    apply.disabled = mode.value === "city" && !city;
  }
  async function load(force = false) {
    apply.disabled = true;
    const file = picker.value;
    const stored = saved.get(file);
    const data = files[file.slice(7)];
    if (url) URL.revokeObjectURL(url);
    img.src = url = URL.createObjectURL(data);
    img.alt = photos.get(file);
    prevLabel = "";
    mode.value = stored?.mode || "private";
    label.value = stored?.label || "";
    taken.value = stored?.taken || "";
    lng.value = stored?.lng ?? "";
    lat.value = stored?.lat ?? "";
    if (!stored || force) {
      const v = ++version;
      const tags = await metadata(data);
      if (v !== version) return;
      if (Number.isFinite(tags?.latitude) && Number.isFinite(tags?.longitude)) {
        lng.value = tags.longitude;
        lat.value = tags.latitude;
      }
      if (tags?.DateTimeOriginal)
        taken.value = timestamp(tags.DateTimeOriginal);
    }
    refresh();
  }
  function save() {
    const file = picker.value;
    if (mode.value === "private") saved.delete(file);
    else {
      if (!valid() || apply.disabled) return;
      const [x, y] = mode.value === "city" ? city : [+lng.value, +lat.value];
      saved.set(file, {
        file,
        mode: mode.value,
        lng: x,
        lat: y,
        label: label.value.trim(),
        country: city?.[3] || "",
        taken: taken.value,
      });
    }
    source.value = [
      ...rows.filter((row, i) => i < 2 || !row.trim().startsWith("place:")),
      ...[...saved.values()]
        .filter((p) => photos.has(p.file))
        .map((p) => "place: " + JSON.stringify(p)),
    ].join("\n");
    update();
    hint.textContent =
      "적용했어요. 다른 사진을 선택하거나 닫고 초안을 저장하세요.";
  }
  picker.onchange = () => load();
  mode.onchange = lat.onchange = lng.onchange = refresh;
  modal.onclose = () => {
    version++;
    base?.destroy();
    URL.revokeObjectURL(url);
    holder.remove();
  };
  load();
  return () => modal.close();
}
