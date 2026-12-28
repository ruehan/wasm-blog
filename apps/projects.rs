#![no_std]
mod abi;
mod sys;
use abi::*;
#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    let id = match op {
        OPEN if arg >= 0 => arg,
        BACK => -1,
        _ => return,
    };
    sys::call(VIEW, id, 0);
}
