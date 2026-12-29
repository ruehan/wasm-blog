#![no_std]
mod abi;
mod sys;
use abi::*;

#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    if op == OPEN && (0..PROFILE_TABS).contains(&arg) {
        sys::call(VIEW, arg, 0);
    }
}
