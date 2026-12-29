import { privateBlobs } from "../db/media.mjs";
import { readFileSync } from "node:fs";
import { neonStore } from "../db/postgres.mjs";
import { studioHandler } from "../studio-api.mjs";

const files = new Map([
  ["/studio/", "index.html"],
  ["/studio/editor.js", "studio.js"],
  ["/studio/surface", "studio.html"],
]);

// Opt in per deployment. Do not derive the trusted origin from request headers.
export function cloudStudio(env, connect = neonStore, storage = privateBlobs) {
  const disabled = () =>
    new Response(null, {
      status: 404,
      headers: { "Cache-Control": "no-store" },
    });
  if (
    env.GALPI_STUDIO !== "1" ||
    !env.DATABASE_URL ||
    !env.GALPI_ORIGIN ||
    !/^[a-zA-Z0-9_-]{43,128}$/.test(env.GALPI_ADMIN_KEY ?? "")
  )
    return disabled;
  const origin = new URL(env.GALPI_ORIGIN);
  if (origin.protocol !== "https:") return disabled;
  const handle = studioHandler(
    origin,
    Buffer.from(env.GALPI_ADMIN_KEY),
    connect(env.DATABASE_URL),
    true,
    storage(env.BLOB_READ_WRITE_TOKEN),
  );
  return async (req) => {
    const url = new URL(req.url);
    const path =
      url.pathname === "/api/studio"
        ? "/studio/" + (url.searchParams.get("route") || "")
        : url.pathname;
    const response = await handle(req, path);
    if (!response.editor) return response;
    const file = files.get(path);
    if (!file) return disabled();
    response.headers.set(
      "Content-Type",
      file.endsWith(".js")
        ? "text/javascript; charset=utf-8"
        : "text/html; charset=utf-8",
    );
    return new Response(
      readFileSync(new URL("../web/" + file, import.meta.url)),
      { headers: response.headers },
    );
  };
}

let handler;
export default {
  fetch(req) {
    handler ??= cloudStudio(process.env);
    return handler(req);
  },
};
