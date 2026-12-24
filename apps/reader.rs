#![no_std]
mod abi;
mod sys;
use abi::*;
use sys::call;

static mut DOCUMENT: i32 = 0;

#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    let n = call(COUNT, 0, 0);
    if n == 0 {
        return;
    }
    // Only the kernel can enter this instance, one message at a time.
    unsafe {
        match op {
            OPEN | CYCLE => {
                let index = if op == OPEN {
                    arg
                } else {
                    (DOCUMENT + arg).rem_euclid(n)
                };
                if call(READ, index, 0) >= 0 {
                    DOCUMENT = index;
                }
            }
            PIN => {
                call(MARK, DOCUMENT, 0);
            }
            SCROLL => {
                call(POSITION, DOCUMENT, arg);
            }
            _ => {}
        }
    }
}
