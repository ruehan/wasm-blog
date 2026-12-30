// Only the bundled desktop artwork is transcoded. Keep the source PNGs and
// all user photos intact. Small previews avoid decoding 4.7M pixels at boot.
import sharp from "sharp";
import { mkdir } from "node:fs/promises";

await mkdir("dist/wallpapers", { recursive: true });
for (const name of ["alpine", "opal", "coast"]) {
  const source = sharp(`assets/${name}.png`);
  await source.clone().jpeg({ quality: 90, mozjpeg: true })
    .toFile(`dist/wallpapers/${name}.jpg`);
  await source.resize({ width: 400 }).jpeg({ quality: 90, mozjpeg: true })
    .toFile(`dist/wallpapers/${name}-preview.jpg`);
}
