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
