#![no_std]
mod abi;
mod sys;
use abi::*;

#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    match op {
        OPEN if arg >= 0 => {
            sys::call(VIEW, arg, 0);
        }
        BACK => {
            sys::call(VIEW, -1, 0);
        }
        _ => {}
    }
}
