//! A started program, whichever backend started it.
//!
//! The link backend starts processes with `std::process`, the usvfs backend through
//! `usvfsCreateProcessHooked`, which returns a raw Windows process handle. One type hides the
//! difference so the UI can wait for "the game" without knowing the backend.

use std::process::Child;

use crate::error::{Error, Result};

#[derive(Debug)]
pub struct Running {
    inner: Inner,
}

#[derive(Debug)]
enum Inner {
    Child(Child),
    #[cfg(windows)]
    Handle {
        process: std::os::windows::io::OwnedHandle,
        pid: u32,
    },
}

impl Running {
    pub(crate) const fn child(child: Child) -> Self {
        Self { inner: Inner::Child(child) }
    }

    #[cfg(windows)]
    pub(crate) const fn handle(process: std::os::windows::io::OwnedHandle, pid: u32) -> Self {
        Self { inner: Inner::Handle { process, pid } }
    }

    pub fn pid(&self) -> u32 {
        match &self.inner {
            Inner::Child(child) => child.id(),
            #[cfg(windows)]
            Inner::Handle { pid, .. } => *pid,
        }
    }

    /// Block until the program exits and return its exit code (`None` if killed by a signal).
    ///
    /// # Errors
    /// Fails when the process cannot be waited for.
    pub fn wait(&mut self) -> Result<Option<i32>> {
        match &mut self.inner {
            Inner::Child(child) => {
                let status = child.wait().map_err(|source| Error::Io { path: "<child>".into(), source })?;
                Ok(status.code())
            }
            #[cfg(windows)]
            Inner::Handle { process, .. } => win::wait(process).map(Some),
        }
    }
}

#[cfg(windows)]
mod win {
    use std::os::windows::io::{AsRawHandle as _, OwnedHandle};

    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};

    use crate::error::{Error, Result};

    pub(super) fn wait(process: &OwnedHandle) -> Result<i32> {
        let handle = process.as_raw_handle();
        let mut code = 0u32;
        // SAFETY: `handle` is a live process handle owned by `process` for this whole call.
        let ok = unsafe {
            WaitForSingleObject(handle, INFINITE);
            GetExitCodeProcess(handle, &raw mut code)
        };
        if ok == 0 {
            return Err(Error::Usvfs {
                call: "GetExitCodeProcess",
                code: std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32,
            });
        }
        // Exit codes are u32 on Windows; NTSTATUS crash codes become negative, as in `std`.
        Ok(code as i32)
    }
}
