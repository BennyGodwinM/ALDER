//! Tells a double-click of `alder.exe` from a run in a terminal.
//!
//! Windows gives a double-clicked console program a console window of its own, which closes when the
//! program ends. In a terminal the shell is attached to the same console as the program.

use std::io::IsTerminal;

/// True only on Windows, when this process is alone on its console and reads and writes it: it was
/// opened from Explorer (or a shortcut). False in a terminal, and when any stream is redirected, so
/// that a script or another program that runs `alder` without arguments still gets the usage text.
pub fn own_console() -> bool {
    let streams = std::io::stdin().is_terminal()
        && std::io::stdout().is_terminal()
        && std::io::stderr().is_terminal();
    alone(console_processes(), streams)
}

fn alone(processes: u32, streams_are_terminals: bool) -> bool {
    processes == 1 && streams_are_terminals
}

/// Number of processes attached to this console; 0 if there is none or it cannot be told.
#[cfg(windows)]
#[allow(unsafe_code)]
fn console_processes() -> u32 {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleProcessList(process_list: *mut u32, process_count: u32) -> u32;
    }
    let mut ids = [0u32; 2];
    // SAFETY: the pointer is to `ids`, and the count passed is its length. With more processes than
    // that, Windows writes nothing and returns how many there are.
    unsafe { GetConsoleProcessList(ids.as_mut_ptr(), ids.len() as u32) }
}

#[cfg(not(windows))]
fn console_processes() -> u32 {
    0
}

#[cfg(test)]
mod tests {
    use super::alone;

    #[test]
    fn only_a_console_of_its_own_counts() {
        assert!(alone(1, true));
        // A shell is attached too.
        assert!(!alone(2, true));
        // No console, or the call failed.
        assert!(!alone(0, true));
        // Started by a program that reads the output.
        assert!(!alone(1, false));
    }
}
