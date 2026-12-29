import { createHash } from "node:crypto";
import { previewDraft, snapshot } from "./gateway.mjs";
import { mediaName } from "./db/media.mjs";

const extensions = { posts: "md", gallery: "txt", music: "json" };
export function record(path, data) {
  const name = Buffer.from(path);
  const size = Buffer.alloc(4),
    length = Buffer.alloc(4);
  size.writeUInt32LE(name.length);
  length.writeUInt32LE(data.length);
  return Buffer.concat([size, name, length, data]);
}
export const digest = (data) => createHash("sha256").update(data).digest("hex");
function describe(path, data) {
  const bytes = record(path, data);
  return { path, digest: digest(bytes), bytes: bytes.length };
}

export function staticRecords() {
  const entries = new Map();
  snapshot(entries);
  const records = new Map();
  for (const [digest, data] of entries) {
    const path = data.toString("utf8", 4, 4 + data.readUInt32LE(0));
    records.set(path, { path, digest, data, bytes: data.length });
  }
  return records;
}

export async function changePublication(store, blobs, request, reject) {
  const { kind, slug, revision, published, visible } = request ?? {};
  if (
    typeof kind !== "string" ||
    !Object.hasOwn(extensions, kind) ||
    typeof slug !== "string" ||
    !/^[a-z0-9-]{1,72}$/.test(slug) ||
    !Number.isSafeInteger(revision) ||
    revision < 1 ||
    revision > 2147483647 ||
    !(
      published === null ||
      (Number.isSafeInteger(published) &&
        published > 0 &&
        published <= revision)
    ) ||
    typeof visible !== "boolean"
  )
    reject(400);
  if (!visible) {
    if (published === null) reject(409);
    return (await store.release(request, null)) ?? reject(409);
  }
  const draft = await store.get(kind, slug);
  if (!draft || draft.revision !== revision || draft.published !== published)
    reject(409);
  const { status, html } = previewDraft(draft);
  if (status !== 200) reject(422);
  const path = kind + "/" + slug + "." + extensions[kind];
  const local = staticRecords();
  if (local.has(path)) reject(409);
  const files = [describe(path, Buffer.from(draft.text))];
  // Only real image tags emitted by the Wasm renderer authorize a release.
  const images = new Set(
    Array.from(
      html.matchAll(/<img [^>]*src="\/media\/([^"]+)\/"/g),
      (m) => m[1],
    ),
  );
  for (const image of images) {
    const name = image.slice(7);
    if (
      !image.startsWith("images/") ||
      !mediaName.test(name) ||
      !Object.hasOwn(draft.files, name) ||
      local.has(image)
    )
      reject(422);
    const value = draft.files[name];
    let source;
    if (value === true) {
      const stream = await blobs?.read("studio/" + name);
      if (!stream) reject(422);
      source = Buffer.from(await new Response(stream).arrayBuffer());
    } else source = Buffer.from(value, "base64");
    const { default: sharp } = await import("sharp");
    const jpeg = name.endsWith(".jpg");
    let data;
    try {
      // Re-encode, applying orientation first. Do not copy EXIF or GPS metadata.
      const pipeline = sharp(source, { limitInputPixels: 48000000 })
        .rotate()
        .resize(1920, 1920, { fit: "inside", withoutEnlargement: true });
      data = await (
        jpeg ? pipeline.jpeg({ quality: 87 }) : pipeline.png()
      ).toBuffer();
    } catch {
      reject(422);
    }
    const file = describe(image, data);
    if (blobs) {
      file.blob_key = "releases/" + file.digest + (jpeg ? ".jpg" : ".png");
      await blobs.derivative(
        file.blob_key,
        data,
        jpeg ? "image/jpeg" : "image/png",
      );
    } else {
      file.inline_image = data.toString("base64");
      if (file.inline_image.length > 4000000) reject(413);
    }
    files.push(file);
  }
  return (await store.release(request, files)) ?? reject(409);
}
