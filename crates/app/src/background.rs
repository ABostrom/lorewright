//! Keep out of the way while another program has the focus: a game, most of all.
//!
//! While the window isn't the active one, it draws at most a few times a second (see
//! [`INACTIVE_FRAME`]) and, on Windows, the whole process (and the git it starts) runs below
//! normal priority, so a background sync or redraw never takes CPU time a game wants.

use std::time::Duration;

/// Longest a window waits between frames while it isn't active. GPUI's default is 30 a second.
pub const INACTIVE_FRAME: Duration = Duration::from_millis(250);

/// Run below normal priority (`true`) or at normal priority again (`false`).
pub fn set_backgrounded(back: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, NORMAL_PRIORITY_CLASS, SetPriorityClass,
        };
        let class = if back {
            BELOW_NORMAL_PRIORITY_CLASS
        } else {
            NORMAL_PRIORITY_CLASS
        };
        // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
        if unsafe { SetPriorityClass(GetCurrentProcess(), class) } == 0 {
            log::warn!("couldn't change process priority");
        }
    }
    #[cfg(not(windows))]
    let _ = back;
}
