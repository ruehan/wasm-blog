#![no_std]
mod abi;
mod sys;
use abi::*;
#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    if op == CONTROL && (0..9).contains(&arg) {
        sys::call(CONTROL, arg, 0);
    }
}
