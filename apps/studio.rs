#![no_std]
mod abi;
mod sys;
use abi::*;

// State belongs to this instance. Keep a separate reading mode per document type.
static mut KIND: usize = 0;
static mut MODES: [i32; 3] = [0; 3];

#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    // Only the kernel enters a guest, synchronously on its own private memory.
    unsafe {
        match op {
            0 => (),
            OPEN if (0..3).contains(&arg) => KIND = arg as usize,
            LIST if (0..3).contains(&arg) => MODES[KIND] = arg,
            EXEC if (1..=2).contains(&arg) => {
                sys::call(COMMAND, arg, KIND as i32);
                return;
            }
            _ => return,
        }
        sys::call(VIEW, KIND as i32, MODES[KIND]);
    }
}
