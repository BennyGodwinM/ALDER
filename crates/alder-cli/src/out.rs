//! `println!`, `print!` and `eprintln!` that do not stop the program when the reader closes the
//! pipe (`alder vn x | head`). The rest of that output is dropped and the command finishes, so the
//! files it was asked for are still written and the exit code still says how it went.

use std::fmt::Arguments;
use std::io::{ErrorKind, Write};

pub fn write(mut to: impl Write, what: Arguments) {
    if let Err(e) = to.write_fmt(what) {
        assert!(e.kind() == ErrorKind::BrokenPipe, "failed printing: {e}");
    }
}

macro_rules! println {
    () => {
        $crate::out::write(std::io::stdout(), format_args!("\n"))
    };
    ($($arg:tt)*) => {
        $crate::out::write(std::io::stdout(), format_args!("{}\n", format_args!($($arg)*)))
    };
}

macro_rules! print {
    ($($arg:tt)*) => {
        $crate::out::write(std::io::stdout(), format_args!($($arg)*))
    };
}

macro_rules! eprintln {
    () => {
        $crate::out::write(std::io::stderr(), format_args!("\n"))
    };
    ($($arg:tt)*) => {
        $crate::out::write(std::io::stderr(), format_args!("{}\n", format_args!($($arg)*)))
    };
}
