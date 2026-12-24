#![no_std]
mod abi;
mod sys;
use abi::*;
use sys::call;

static mut DIRECTORY: i32 = -1;
static mut BOOKMARKS: bool = false;
static mut CURRENT_PAGE: i32 = 0;

#[unsafe(no_mangle)]
pub extern "C" fn event(op: i32, arg: i32) {
    // Each instance is entered serially by its kernel mailbox.
    unsafe {
        match op {
            OPEN => {
                if (0..call(COUNT, 0, 0)).contains(&arg) {
                    call(SEND, OPEN, arg);
                }
                return;
            }
            FILTER => BOOKMARKS = !BOOKMARKS,
            BROWSE => {
                DIRECTORY = if DIRECTORY < 0 { 0 } else { -1 };
                BOOKMARKS = false;
            }
            FOLDER => {
                DIRECTORY = arg;
                BOOKMARKS = false;
            }
            LIST => {
                DIRECTORY = -1;
                BOOKMARKS = arg != 0;
            }
            PAGE => CURRENT_PAGE = CURRENT_PAGE.saturating_add(arg).max(0),
            LIMIT => CURRENT_PAGE = CURRENT_PAGE.min(arg.max(0)),
            _ => return,
        }
        if op != PAGE && op != LIMIT {
            CURRENT_PAGE = 0;
        }
        call(VIEW, DIRECTORY, BOOKMARKS as i32);
        call(PAGE_NO, CURRENT_PAGE, 0);
    }
}
