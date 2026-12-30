// One locale per Wasm instance. Only UI literals pass
// through these macros, so filenames, user input and posts stay untouched.
use std::cell::Cell;
thread_local! {
    static EN: Cell<bool> = const {Cell::new(false)};
}
pub fn english() -> bool {
    EN.get()
}

#[allow(dead_code)]
pub fn set_english(enabled: bool) {
    EN.set(enabled);
}

macro_rules! tr {
    ($ko:literal, $en:literal) => {
        if $crate::lang::english() { $en } else { $ko }
    };
}
macro_rules! tr_fmt {
    ($ko:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::lang::english() {
            format!($en $(, $arg)*)
        } else {
            format!($ko $(, $arg)*)
        }
    };
}
