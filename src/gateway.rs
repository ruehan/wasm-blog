//! Standalone Wasm HTTP handler for the loopback development transport.
mod article;
#[macro_use]
mod lang;
mod draft;
mod mix;
mod publish;
mod routes;
thread_local! {static DYNAMIC:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};}
use std::cell::{RefCell, UnsafeCell};
thread_local! {static VOLUME:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};}
#[unsafe(no_mangle)]
pub extern "C" fn mount(size: usize) -> *mut u8 {
    VOLUME.with_borrow_mut(|v| {
        v.resize(size, 0);
        v.as_mut_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn needs_volume(n: usize) -> bool {
    request(n, |method, _, url| {
        matches!(method, "GET" | "HEAD")
            && (matches!(url, "/volume" | "/feed.xml" | "/sitemap.xml")
                || url.starts_with("/preview/")
                || (url != "/" && url.ends_with('/')))
    })
}
fn request<T>(n: usize, run: impl FnOnce(&str, &str, &str) -> T) -> T {
    REQUEST.with(|p| {
        // No callbacks into the host while the request is borrowed.
        let bytes = unsafe { &*p.get() };
        let raw = std::str::from_utf8(&bytes[..n.min(bytes.len())]).unwrap_or("");
        let (method, url) = raw.split_once(' ').unwrap_or_default();
        let (origin, url) = url.split_once(' ').unwrap_or_default();
        run(method, origin, url.split('?').next().unwrap())
    })
}
thread_local! {static REQUEST:UnsafeCell<[u8;4096]>=const{UnsafeCell::new([0;4096])};}
#[unsafe(no_mangle)]
pub extern "C" fn buffer() -> *mut u8 {
    REQUEST.with(|b| b.get().cast())
}
thread_local! {
    static RESPONSE:std::cell::Cell<(&'static [u8],u32)>=const{std::cell::Cell::new((&[],0))};
}
#[unsafe(no_mangle)]
pub extern "C" fn handle(n: usize) -> u32 {
    let data = request(n, |method, origin, url| {
        if !matches!(method, "GET" | "HEAD") {
            return (405, &[][..], 0);
        }
        let (file, kind): (&[u8], u32) = match url {
            "/galpi.js" => (include_bytes!("../dist/galpi.js"), 1),
            "/studio/" => (include_bytes!("../web/index.html"), 0),
            "/studio/surface" => (include_bytes!("../web/studio.html"), 0),
            "/studio/compose.js" => (include_bytes!("../web/compose.js"), 1),
            "/studio/editor.js" => (include_bytes!("../web/studio.js"), 1),
            "/manifest.webmanifest" => (include_bytes!("../web/manifest.webmanifest"), 7),
            "/galpi.svg" => (include_bytes!("../web/galpi.svg"), 8),
            "/sw.js" => (include_bytes!("../web/sw.js"), 1),
            "/circuit.js" => (include_bytes!("../web/circuit.js"), 1),
            "/scene.js" => (include_bytes!("../web/scene.js"), 1),
            "/language.js" => (include_bytes!("../web/language.js"), 1),
            "/host.js" => (include_bytes!("../web/host.js"), 1),
            "/galpi_bg.wasm" => (include_bytes!("../dist/galpi_bg.wasm"), 2),
            "/favicon.ico" => return (204, &[][..], 0),
            "/volume" if method == "HEAD" => (&[], 0),
            "/volume" => (&[], 3),
            "/garage/" | "/" | "/dev/" | "/gallery/" | "/music/" | "/profile/" | "/projects/"
            | "/timeline/" => (include_bytes!("../web/index.html"), 0),
            p if p.ends_with('/')
                || matches!(p, "/feed.xml" | "/sitemap.xml")
                || p.starts_with("/preview/") =>
            {
                let Some((bytes, kind)) = VOLUME.with_borrow(|v| publish::response(v, p, origin))
                else {
                    return (404, &[][..], 0);
                };
                if method != "HEAD" {
                    DYNAMIC.set(bytes);
                    return (200, &[][..], kind + 10);
                }
                (&[], kind)
            }
            _ => return (404, &[][..], 0),
        };
        (200, if method == "HEAD" { &[][..] } else { file }, kind)
    });
    RESPONSE.set((data.1, data.2));
    data.0
}
#[unsafe(no_mangle)]
pub extern "C" fn response() -> *const u8 {
    if mime() == 3 {
        return VOLUME.with_borrow(|v| v.as_ptr());
    }
    if RESPONSE.get().1 >= 10 {
        return DYNAMIC.with_borrow(|v| v.as_ptr());
    }
    RESPONSE.get().0.as_ptr()
}
#[unsafe(no_mangle)]
pub extern "C" fn len() -> usize {
    if mime() == 3 {
        return VOLUME.with_borrow(|v| v.len());
    }
    if RESPONSE.get().1 >= 10 {
        return DYNAMIC.with_borrow(|v| v.len());
    }
    RESPONSE.get().0.len()
}
#[unsafe(no_mangle)]
pub extern "C" fn mime() -> u32 {
    RESPONSE.get().1 % 10
}

// The Studio server supplies a JSON tuple through the existing volume buffer.
#[unsafe(no_mangle)]
pub extern "C" fn preview_draft() -> u32 {
    VOLUME.with_borrow(|v| {
        let Ok((kind, slug, text)) = serde_json::from_slice::<(String, String, String)>(v) else {
            return 400;
        };
        let result = draft::draft_preview(&kind, &slug, &text);
        let (status, body) = match result {
            Ok(html) => (200, html),
            Err(error) => (422, error),
        };
        DYNAMIC.set(body.into_bytes());
        RESPONSE.set((&[], 10));
        status
    })
}
