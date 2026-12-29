import { build } from "esbuild";
import { readFile, writeFile, mkdir } from "node:fs/promises";

await mkdir("dist/atlas", { recursive: true });
await build({
  entryPoints: ["web/atlas.js", "web/places.js"],
  bundle: true,
  splitting: true,
  format: "esm",
  minify: true,
  loader: { ".css": "text" },
  outdir: "dist/atlas",
  legalComments: "eof",
});
// Keep GeoNames local. Never send a photo's GPS coordinates to a geocoder.
const cities = JSON.parse(
  await readFile("node_modules/cities.json/cities.json", "utf8"),
);
await writeFile(
  "dist/atlas/cities.json",
  JSON.stringify(cities.map((c) => [+c.lng, +c.lat, c.name, c.country])),
);
const notices = await Promise.all(
  [
    "maplibre-gl/LICENSE.txt",
    "topojson-client/LICENSE",
    "world-atlas/LICENSE",
    "exifr/LICENSE",
  ].map(
    async (file) =>
      file + "\n" + (await readFile("node_modules/" + file, "utf8")),
  ),
);
await writeFile("dist/atlas/licenses.txt", notices.join("\n\n"));
