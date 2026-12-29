import { neonStore } from "../db/postgres.mjs";
import { privateBlobs } from "../db/media.mjs";
import { mime, render } from "../gateway.mjs";
import { record, digest, staticRecords } from "../publication.mjs";

const paths =
  /^\/(?:volume(?:-index)?|feed\.xml|sitemap\.xml|record\/[a-f0-9]{64}|(?:read|posts|gallery|projects|music|media|preview)\/.*)$/;
export const livePath = (path) => paths.test(path);

export function publicSite(store, blobs, origin) {
  return async function serve(path, method = "GET") {
    const reply = (body, status = 200, type = "application/octet-stream") =>
      new Response(method === "HEAD" ? null : body, {
        status,
        headers: {
          "Content-Type": type,
          "Cache-Control": "private, no-store",
          "X-Content-Type-Options": "nosniff",
        },
      });
    if (!store || !livePath(path) || Buffer.byteLength(path) > 3500)
      return reply(null, 404);
    if (method !== "GET" && method !== "HEAD") return reply(null, 405);
    try {
      const files = staticRecords();
      async function read(file) {
        if (file.data) return file.data;
        const row = Object.hasOwn(file, "blob_key")
          ? file
          : await store.visible(file.digest);
        if (!row) throw Error("Publication changed");
        let bytes;
        if (row.blob_key) {
          const stream = await blobs?.read(row.blob_key);
          if (!stream) throw Error("Missing derivative");
          bytes = Buffer.from(await new Response(stream).arrayBuffer());
        } else
          bytes = row.inline_image
            ? Buffer.from(row.inline_image, "base64")
            : Buffer.from(row.source);
        const data = record(row.path, bytes);
        if (digest(data) !== file.digest) throw Error("Invalid record");
        return data;
      }
      const streamed = (data) => new Blob([data]).stream();
      if (path.startsWith("/record/")) {
        const hash = path.slice(8);
        const local = [...files.values()].find((f) => f.digest === hash);
        const row = local ?? (await store.visible(hash));
        if (!row) return reply(null, 404);
        return reply(streamed(await read(row)));
      }
      const index = path === "/volume-index",
        volume = path === "/volume",
        media = path.startsWith("/media/");
      for (const item of await store.manifest(!index && !media)) {
        if (item.source != null)
          item.data = record(item.path, Buffer.from(item.source));
        files.set(item.path, item);
      }
      const entries = [...files.values()];
      if (index)
        return reply(
          JSON.stringify(entries.map((f) => [f.digest, f.bytes])),
          200,
          "application/json",
        );
      if (volume) {
        let i = 0;
        return reply(
          new ReadableStream({
            async pull(controller) {
              if (i === entries.length) return controller.close();
              const item = entries[i++];
              const bytes = await read(item);

              controller.enqueue(new Uint8Array(bytes));
            },
          }),
        );
      }
      if (media) {
        const file = files.get(
          decodeURIComponent(path.slice(7).replace(/\/$/, "")),
        );
        if (!file || !/\.(png|jpe?g)$/.test(file.path)) return reply(null, 404);
        const bytes = await read(file);
        return reply(
          streamed(bytes.subarray(8 + bytes.readUInt32LE(0))),
          200,
          file.path.endsWith(".png") ? "image/png" : "image/jpeg",
        );
      }
      if (
        !path.endsWith("/") &&
        !path.endsWith(".xml") &&
        !path.endsWith("card.png")
      )
        path += "/";
      // Metadata and HTML only need the names of photos, not their pixels.
      const result = render(method, origin, path, () =>
        Buffer.concat(
          entries.map((f) => f.data ?? record(f.path, Buffer.alloc(0))),
        ),
      );
      return reply(result.body, result.status, mime[result.kind]);
    } catch {
      return reply(null, 503);
    }
  };
}

let site;
export default {
  fetch(request) {
    const url = new URL(request.url);
    const path =
      url.pathname === "/api/public"
        ? "/" + (url.searchParams.get("route") || "")
        : url.pathname;
    const env = process.env;
    const host =
      env.VERCEL_ENV === "production"
        ? env.VERCEL_PROJECT_PRODUCTION_URL || env.VERCEL_URL
        : env.VERCEL_URL;
    site ??= publicSite(
      env.DATABASE_URL && neonStore(env.DATABASE_URL),
      privateBlobs(env.BLOB_READ_WRITE_TOKEN),
      new URL(env.GALPI_ORIGIN || "https://" + host).origin,
    );
    return site(path === "/read" ? "/read/" : path, request.method);
  },
};
