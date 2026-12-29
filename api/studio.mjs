import { validCredential } from "../studio-password.mjs";
import { privateBlobs } from "../db/media.mjs";
import { neonStore } from "../db/postgres.mjs";
import { studioHandler } from "../studio-api.mjs";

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
    !validCredential(env.GALPI_ADMIN_KEY)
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
    // Serve the same embedded browser module as the local server. Vercel
    // can compile loose .js files in a Function bundle to CommonJS.
    const { render, mime } = await import("../gateway.mjs");
    const asset = render("GET", origin.origin, path, () => Buffer.alloc(0));
    if (asset.status !== 200) return disabled();
    response.headers.set("Content-Type", mime[asset.kind]);
    return new Response(asset.body, { headers: response.headers });
  };
}

let handler;
export default {
  fetch(req) {
    handler ??= cloudStudio(process.env);
    return handler(req);
  },
};
