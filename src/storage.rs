#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch,js_namespace=localStorage,js_name=getItem)]
    pub fn load(key: &str) -> Result<Option<String>, JsValue>;
    #[wasm_bindgen(catch,js_namespace=localStorage,js_name=setItem)]
    pub fn save(key: &str, value: &str) -> Result<(), JsValue>;
}

pub fn read(key: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    if let Ok(Some(text)) = load(key) {
        return text;
    }
    let _ = key;
    String::new()
}
pub fn write(key: &str, value: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        save(key, value).is_ok()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (key, value);
        true
    }
}
