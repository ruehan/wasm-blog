#![allow(dead_code)]
pub const OPEN: i32 = 1;
pub const CYCLE: i32 = 2;
pub const PIN: i32 = 3;
pub const FILTER: i32 = 4;
pub const FOLDER: i32 = 5;
pub const BROWSE: i32 = 6;
pub const LIST: i32 = 7;
pub const PAGE: i32 = 8;
pub const LIMIT: i32 = 9;
pub const SCROLL: i32 = 10;
pub const COUNT: i32 = 20;
pub const SEND: i32 = 21;
pub const READ: i32 = 22;
pub const MARK: i32 = 23;
pub const POSITION: i32 = 24;
pub const PROFILE_TABS: i32 = 5;
pub const VIEW: i32 = 25;
pub const PAGE_NO: i32 = 26;

pub const EXEC: i32 = 30;
pub const INPUT: i32 = 31;
pub const CONFIGURE: i32 = 32;
pub const CONTROL: i32 = 33;
pub const COMMAND: i32 = 34;
pub const COMMANDS: [&str; 19] = [
    "help", "pwd", "ls", "cd", "cat", "open", "ps", "clear", "exit", "uname", "date", "echo",
    "neofetch", "top", "dmesg", "uptime", "free", "tree", "grep",
];
pub const BACK: i32 = 35;
pub const RESTART: i32 = 36;
