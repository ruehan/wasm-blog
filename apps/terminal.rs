#![no_std]
mod abi;
mod sys;
use abi::*;
use sys::call;

// Commands arrive one byte at a time. Only known verbs can invoke OS services.
static mut VERB: [u8; 24] = [0; 24];
static mut LEN: usize = 0;
#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    unsafe {
        match op {
            INPUT if LEN < 24 => {
                VERB[LEN] = arg as u8;
                LEN += 1;
            }
            EXEC => {
                let buf = VERB;
                let id = COMMANDS.iter().position(|s| s.as_bytes() == &buf[..LEN]);
                LEN = 0;
                call(COMMAND, id.map_or(-1, |i| i as i32), 0);
            }
            OPEN if (0..call(COUNT, 0, 0)).contains(&arg) => {
                call(SEND, OPEN, arg);
            }
            _ => {}
        }
    }
}
