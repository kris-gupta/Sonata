#[macro_export]
macro_rules! debug {
    ($($arg:tt)*) => {
        println!("\x1b[1;95m[DEBUG]:[{}:{}:{}]: {}\x1b[0m",file!(),line!(),column!(),format!($($arg)*))
    };
}
#[macro_export]
macro_rules! info {
    ($($arg:tt)*) => {
        println!("\x1b[1;96m[INFO]: [{}:{}:{}]: {}\x1b[0m",file!(),line!(),column!(),format!($($arg)*))
    };
}
#[macro_export]
macro_rules! fatal {
    ($($arg:tt)*) => {
        println!("\x1b[1;91m[FATAL]: [{}:{}:{}]: {}\x1b[0m",file!(),line!(),column!(),format!($($arg)*));
        use std::io::Write;
        std::io::stderr().flush().ok();
        std::process::exit(1);
    };
}
#[macro_export]
macro_rules! error {
    ($($arg:tt)*) => {
        println!("\x1b[1;91m[ERROR]: [{}:{}:{}]: {}\x1b[0m",file!(),line!(),column!(),format!($($arg)*))
    };
}
#[macro_export]
macro_rules! warn {
    ($($arg:tt)*) => {
        println!("\x1b[1;93m[WARN]: [{}:{}:{}]: {}\x1b[0m",file!(),line!(),column!(),format!($($arg)*))
    };
}
#[macro_export]
macro_rules! unknown {
    ($($arg:tt)*) => {
        println!("\x1b[1;94m[unknown]: [{}:{}:{}]: {}\x1b[0m",file!(),line!(),column!(),format!($($arg)*))
    };
}
