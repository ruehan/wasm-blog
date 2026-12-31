import { englishViewer } from "./viewer-en.mjs";
import { build } from "esbuild";
import sharp from "sharp";
import {
  readdir,
  readFile,
  writeFile,
  copyFile,
  mkdir,
  rm,
  lstat,
} from "node:fs/promises";
import { extname } from "node:path";

const out = "dist/motors";
await rm(out, { recursive: true, force: true });
await mkdir(out, { recursive: true });
await build({
  entryPoints: ["web/garage.js"],
  outdir: out,
  entryNames: "viewer",
  bundle: true,
  splitting: true,
  minify: true,
  format: "esm",
  loader: { ".css": "text" },
  legalComments: "inline",
});
for (const file of ["draco_decoder.wasm", "draco_wasm_wrapper.js"])
  await copyFile(
    "node_modules/three/examples/jsm/libs/draco/gltf/" + file,
    out + "/" + file,
  );
const threeLicense = await readFile("node_modules/three/LICENSE", "utf8");
const meshoptLicense = threeLicense.replace(
  /Copyright [^\n]+/,
  "Copyright (C) 2016-2024, by Arseny Kapoulkine",
);
const apacheLicense = await readFile("node_modules/sharp/LICENSE", "utf8");
await writeFile(
  out + "/licenses.txt",
  [
    threeLicense,
    meshoptLicense,
    "Draco decoder · Copyright The Draco Authors",
    apacheLicense,
  ].join("\n\n"),
);
const ids = (await readdir("garage", { withFileTypes: true }))
  .filter((d) => d.isDirectory() && !d.name.startsWith("."))
  .map((d) => d.name)
  .sort();
// Only these reviewed viewers may run inside the same-origin desktop.
const viewers = new Map([
  ["rally-japan", ["web/Rally.bin"]],
  ["gmr-001", ["web/GMR-001.bin"]],
  ["elantra-n-tcr", ["web/Common.bin", "web/track.bin", "web/831.bin", "web/105.bin", "web/33.bin"]],
]);
const cars = [];
for (const id of ids) {
  if (id === "demo" && ids.length > 1) continue;
  if (!/^[a-z0-9-]+$/.test(id)) throw Error("Invalid garage directory " + id);
  const dir = "garage/" + id + "/",
    target = out + "/" + id + "/";
  const required = viewers.get(id);
  const scene = required?.[0];
  const {
    name,
    make,
    crew,
    number,
    location,
    views,
    description = "",
    model,
    photos,
  } = JSON.parse(await readFile(dir + "car.json", "utf8"));
  if (
    !name ||
    !Array.isArray(photos) ||
    !photos.length ||
    (!scene && !/[.](glb|gltf)$/i.test(model))
  )
    throw Error("Expected a model and renders in " + dir);
  await mkdir(target);
  const files = new Set();
  async function asset(file) {
    if (
      typeof file !== "string" ||
      !file
        .split("/")
        .every((part) =>
          /^[\p{L}\p{N}_-][\p{L}\p{N}\p{M}_ .-]*$/u.test(part),
        ) ||
      !/[.](glb|gltf|bin|png|jpe?g|webp|avif)$/i.test(file)
    )
      throw Error("Invalid model asset " + file);
    let path = dir;
    for (const part of file.split("/")) {
      path += part;
      if ((await lstat(path)).isSymbolicLink())
        throw Error("Unexpected symlink " + path);
      path += "/";
    }
    await mkdir(target + file.slice(0, file.lastIndexOf("/") + 1), {
      recursive: true,
    });
    await copyFile(dir + file, target + file);
    files.add(file);
  }
  if (scene) {
    await copyFile(dir + "viewer.html", target + "viewer.html");
    await writeFile(target + "viewer.en.html", englishViewer(await readFile(dir + "viewer.html", "utf8")));
    await copyFile("web/rally.css", target + "rally.css");
    for (const entry of await readdir(dir + "web")) await asset("web/" + entry);
    for (const file of required)
      if (!files.has(file)) throw Error("Missing viewer model " + file);
  } else await asset(model);
  if (!scene && extname(model).toLowerCase() === ".gltf") {
    const { buffers = [], images = [] } = JSON.parse(
      await readFile(dir + model, "utf8"),
    );
    for (const { uri } of [...buffers, ...images])
      if (uri && !uri.startsWith("data:"))
        await asset(
          model.slice(0, model.lastIndexOf("/") + 1) + decodeURIComponent(uri),
        );
  }
  const renders = [];
  for (const [i, file] of photos.entries()) {
    if (!/[.](png|jpe?g|webp|avif)$/i.test(file))
      throw Error("Invalid render " + file);
    if (!files.has(file)) await asset(file);
    const thumb = "/motors/" + id + "/_preview" + i + ".webp";
    await sharp(dir + file)
      .rotate()
      .resize(360, 210, { fit: "cover" })
      .webp({ quality: 85 })
      .toFile("dist" + thumb);
    renders.push({ src: "/motors/" + id + "/" + file, thumb });
  }
  await sharp(dir + photos[0])
    .rotate()
    .resize({ width: 1920, withoutEnlargement: true })
    .webp({ quality: 91 })
    .toFile(target + "_cover.webp");
  cars.push({
    name,
    make,
    crew,
    number,
    location,
    views,
    cover: "/motors/" + id + "/_cover.webp",
    viewer: scene ? "/motors/" + id + "/viewer.html" : undefined,
    description,
    model: "/motors/" + id + "/" + (scene ?? model),
    photos: renders,
    demo: id === "demo",
    files: [...files].map((file) => "/motors/" + id + "/" + file),
  });
}
await writeFile(out + "/catalog.json", JSON.stringify(cars));
