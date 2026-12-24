#![no_std]
mod abi;
mod sys;
use abi::*;
#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    if op == CONFIGURE && (0..4).contains(&arg) {
        sys::call(CONFIGURE, arg, 0);
    }
}
