const uiText = (ko, en) => globalThis.document?.documentElement?.lang === "en" ? en : ko;
import maplibregl from "maplibre-gl";
import styles from "maplibre-gl/dist/maplibre-gl.css";
import world from "world-atlas/countries-110m.json";
import { feature } from "topojson-client";

export const css = styles;
export function el(parent, tag, cls, text) {
  const node = document.createElement(tag);
  node.className = cls;
  if (text) node.textContent = text;
  parent.append(node);
  return node;
}
export function button(parent, label, fn, cls = "") {
  const b = el(parent, "button", cls, label);
  b.type = "button";
  b.onclick = fn;
  return b;
}
export function baseMap(container, detail = false) {
  const local = {
    version: 8,
    sources: {
      land: {
        type: "geojson",
        data: feature(world, world.objects.countries),
        attribution: "Natural Earth",
      },
    },
    layers: [
      {
        id: "sea",
        type: "background",
        paint: { "background-color": "#b9dae9" },
      },
      {
        id: "land",
        type: "fill",
        source: "land",
        paint: { "fill-color": "#f1f3e8", "fill-outline-color": "#a6b9b8" },
      },
    ],
  };
  const map = new maplibregl.Map({
    container,
    center: [127, 36],
    zoom: 4,
    minZoom: 0,
    maxZoom: 18,
    style: local,
    dragRotate: false,
    pitchWithRotate: false,
    attributionControl: false,
    renderWorldCopies: true,
  });
  map.touchZoomRotate.disableRotation();
  map.addControl(
    new maplibregl.AttributionControl({ compact: true }),
    "bottom-left",
  );
  const resize = new ResizeObserver(() => map.resize());
  resize.observe(container);
  const request = new AbortController();
  let detailed = false;
  async function streets() {
    try {
      const response = await fetch(
        "https://tiles.openfreemap.org/styles/positron",
        { signal: request.signal, referrerPolicy: "no-referrer" },
      );
      if (!response.ok) throw Error();
      const style = await response.json();
      if (request.signal.aborted) return;
      detailed = true;
      map.setStyle(style, { diff: false });
    } catch {
      if (!request.signal.aborted) container.dataset.offline = uiText("기본 지도", "Base map");
    }
  }
  map.on("error", (e) => {
    if (
      detailed &&
      (e.sourceId === "openmaptiles" || !e.sourceId) &&
      (!map.getSource("openmaptiles") || !map.isSourceLoaded("openmaptiles"))
    ) {
      detailed = false;
      map.setStyle(local, { diff: false });
      container.dataset.offline = uiText("기본 지도", "Base map");
    }
  });
  if (detail) streets();
  return {
    map,
    streets,
    destroy() {
      request.abort();
      resize.disconnect();
      map.remove();
    },
  };
}
