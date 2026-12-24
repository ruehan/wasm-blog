//! Standalone Wasm HTTP handler for the loopback development transport.
mod routes;
use std::cell::UnsafeCell;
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
    let data = REQUEST.with(|p| {
        // One synchronous request at a time. No callbacks into the host.
        let bytes = unsafe { &*p.get() };
        let request = std::str::from_utf8(&bytes[..n.min(bytes.len())]).unwrap_or("");
        let (method, url) = request.split_once(' ').unwrap_or_default();
        let url = url.split('?').next().unwrap();
        if !matches!(method, "GET" | "HEAD") {
            return (405, &[][..], 0);
        }
        let (file, kind): (&[u8], u32) = match url {
            "/galpi.js" => (include_bytes!("../dist/galpi.js"), 1),
            "/host.js" => (include_bytes!("../web/host.js"), 1),
            "/galpi_bg.wasm" => (include_bytes!("../dist/galpi_bg.wasm"), 2),
            "/favicon.ico" => return (204, &[][..], 0),
            p if routes::index(p).is_some() => (include_bytes!("../web/index.html"), 0),
            _ => return (404, &[][..], 0),
        };
        (200, if method == "HEAD" { &[][..] } else { file }, kind)
    });
    RESPONSE.set((data.1, data.2));
    data.0
}
#[unsafe(no_mangle)]
pub extern "C" fn response() -> *const u8 {
    RESPONSE.get().0.as_ptr()
}
#[unsafe(no_mangle)]
pub extern "C" fn len() -> usize {
    RESPONSE.get().0.len()
}
#[unsafe(no_mangle)]
pub extern "C" fn mime() -> u32 {
    RESPONSE.get().1
}
