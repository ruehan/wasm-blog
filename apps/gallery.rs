#![no_std]
mod abi;
mod sys;
use abi::*;

static mut ALBUM: i32 = -1;
static mut PHOTO: i32 = -1;

#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    // The kernel delivers events serially to this instance.
    unsafe {
        match op {
            FOLDER if arg >= 0 => {
                ALBUM = arg;
                PHOTO = -1;
            }
            OPEN if ALBUM >= 0 && arg >= 0 => PHOTO = arg,
            CYCLE if PHOTO >= 0 && arg != 0 => {
                let Some(count) = arg.checked_abs() else {
                    return;
                };
                PHOTO = (PHOTO + arg.signum()).rem_euclid(count);
            }
            BACK if PHOTO >= 0 => PHOTO = -1,
            BACK => ALBUM = -1,
            _ => return,
        }
        sys::call(VIEW, ALBUM, PHOTO);
    }
}
