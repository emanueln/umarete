//! Ctrl-C and `kill`: the first asks the run to end with the year, the second
//! ends it there and then. `timeout` sends the same signal twice at once, which counts
//! as one. Only on Unix; elsewhere both do as they always did.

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
    use std::sync::OnceLock;
    use std::sync::atomic::AtomicU64;
    use std::time::Instant;

    const SIGINT: i32 = 2;
    const SIGTERM: i32 = 15;
    const DEFAULT: usize = 0;
    const IGNORE: usize = 1;
    const NOTE: &[u8] = b"Stopping at the end of this year (Ctrl-C again to abort)...\n";

    /// Signals this close together, in milliseconds, are one and the same.
    const AT_ONCE: u64 = 500;
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    /// When the first came, in milliseconds since then.
    static FIRST: AtomicU64 = AtomicU64::new(0);

    unsafe extern "C" {
        fn signal(signum: i32, handler: usize) -> usize;
        fn raise(signum: i32) -> i32;
        fn write(fd: i32, buf: *const c_void, count: usize) -> isize;
    }

    // Only what is safe in a signal handler: atomics, a look at the clock, `signal`, `raise` and `write`.
    extern "C" fn stop(signum: i32) {
        let now = BEGAN.get().map_or(0, |b| b.elapsed().as_millis() as u64);
        if !STOP.swap(true, Ordering::Relaxed) {
            FIRST.store(now, Ordering::Relaxed);
            unsafe { write(2, NOTE.as_ptr().cast(), NOTE.len()) };
        } else if now >= FIRST.load(Ordering::Relaxed) + AT_ONCE {
            release();
            unsafe { raise(signum) };
        }
    }

    pub fn listen() {
        let _ = BEGAN.set(Instant::now());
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
