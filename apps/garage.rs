#![no_std]
mod abi;
mod sys;
use abi::*;

// A negative frame selects the orbit camera, other frames select a still.
// -1 opens the collection without loading a model.
static mut CAR: i32 = -1;
static mut FRAME: i32 = -1;
#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    unsafe {
        match op {
            0 => (),
            OPEN if arg >= -1 => {
                CAR = arg;
                FRAME = -1;
            }
            PAGE if arg >= -1 => FRAME = arg,
            _ => return,
        }
        sys::call(VIEW, CAR, FRAME);
    }
}
