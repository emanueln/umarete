//! Ctrl-C and `kill`: the first asks the run to end with the year, the second
//! ends it there and then. Only on Unix; elsewhere both do as they always did.

use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);

/// Whether somebody has asked the run to stop.
pub fn asked() -> bool {
    STOP.load(Ordering::Relaxed)
}

#[cfg(unix)]
mod unix {
    use super::{Ordering, STOP};
    use std::ffi::c_void;

    const SIGINT: i32 = 2;
    const SIGTERM: i32 = 15;
    const DEFAULT: usize = 0;
    const IGNORE: usize = 1;
    const NOTE: &[u8] = b"Stopping at the end of this year (Ctrl-C again to abort)...\n";

    unsafe extern "C" {
        fn signal(signum: i32, handler: usize) -> usize;
        fn write(fd: i32, buf: *const c_void, count: usize) -> isize;
    }

    // Only what is safe in a signal handler: a store, `signal` and `write`.
    extern "C" fn stop(_: i32) {
        STOP.store(true, Ordering::Relaxed);
        release();
        unsafe { write(2, NOTE.as_ptr().cast(), NOTE.len()) };
    }

    pub fn listen() {
        let handler = stop as extern "C" fn(i32) as usize;
        for s in [SIGINT, SIGTERM] {
            // Whoever was started deaf to a signal (nohup, a background job) stays so.
            unsafe {
                if signal(s, handler) == IGNORE {
                    signal(s, IGNORE);
                }
            }
        }
    }

    /// Back to dying at once, leaving alone what is ignored.
    pub fn release() {
        for s in [SIGINT, SIGTERM] {
            unsafe {
                if signal(s, DEFAULT) == IGNORE {
                    signal(s, IGNORE);
                }
            }
        }
    }
}

#[cfg(unix)]
pub use unix::{listen, release};

#[cfg(not(unix))]
pub fn listen() {}

#[cfg(not(unix))]
pub fn release() {}
