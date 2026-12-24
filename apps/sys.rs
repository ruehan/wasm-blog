use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    core::arch::wasm32::unreachable()
}

#[link(wasm_import_module = "galpi")]
unsafe extern "C" {
    fn syscall(number: i32, a: i32, b: i32) -> i32;
}
pub fn call(number: i32, a: i32, b: i32) -> i32 {
    // The ABI only exchanges scalar values. No host pointers cross this boundary.
    unsafe { syscall(number, a, b) }
}
