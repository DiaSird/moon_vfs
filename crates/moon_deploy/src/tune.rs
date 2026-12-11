//! CPU affinity and priority of a started program: the per-program options of the program
//! editor. Applied by process id right after the start, so both backends share it.
//!
//! Children inherit the affinity (and a below-normal priority), so a launcher that starts
//! the game passes them on.

use crate::error::Result;

/// Windows' process priority classes, without "realtime": a game at realtime priority can
/// starve the input and the OS itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
}

/// Set the CPUs `pid` may run on (bit `n` = logical CPU `n`; 0 is ignored) and its priority.
///
/// # Errors
/// Fails when the process cannot be opened or changed (another user's, or gone).
pub fn tune(pid: u32, affinity: Option<u64>, priority: Option<Priority>) -> Result<()> {
    #[cfg(windows)]
    return win::tune(pid, affinity.filter(|m| *m != 0), priority);
    #[cfg(not(windows))]
    {
        let _ = (pid, affinity, priority);
        Ok(())
    }
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS,
            NORMAL_PRIORITY_CLASS, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
            SetPriorityClass, SetProcessAffinityMask,
        },
    };

    use super::Priority;
    use crate::{error::Result, usvfs::last_error};

    pub(super) fn tune(pid: u32, affinity: Option<u64>, priority: Option<Priority>) -> Result<()> {
        if affinity.is_none() && priority.is_none() {
            return Ok(());
        }
        // SAFETY: OpenProcess has no preconditions; null is checked.
        let process = unsafe { OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            return Err(last_error("OpenProcess"));
        }
        let mut result = Ok(());
        // SAFETY: `process` is open until closed below.
        unsafe {
            if let Some(mask) = affinity
                && SetProcessAffinityMask(process, mask as usize) == 0
            {
                result = Err(last_error("SetProcessAffinityMask"));
            }
            let class = priority.map(|p| match p {
                Priority::Idle => IDLE_PRIORITY_CLASS,
                Priority::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
                Priority::Normal => NORMAL_PRIORITY_CLASS,
                Priority::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
                Priority::High => HIGH_PRIORITY_CLASS,
            });
            if let Some(class) = class
                && SetPriorityClass(process, class) == 0
                && result.is_ok()
            {
                result = Err(last_error("SetPriorityClass"));
            }
            CloseHandle(process);
        }
        result
    }
}
