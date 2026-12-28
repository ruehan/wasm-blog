#![no_std]
mod abi;
mod sys;
use abi::*;
#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    if matches!(op, CONTROL | RESTART) && (0..10).contains(&arg) {
        sys::call(op, arg, 0);
    }
}
