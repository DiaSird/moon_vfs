//! Starting a process with `usvfsCreateProcessHooked` (same contract as `CreateProcessW`).

use std::{
    ffi::OsStr,
    os::windows::io::{FromRawHandle as _, OwnedHandle},
};

use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{PROCESS_INFORMATION, STARTUPINFOW},
};

use super::{ffi::Api, last_error, wide};
use crate::{LaunchSpec, Running, error::Result};

pub(super) fn create_hooked(api: &Api, spec: &LaunchSpec) -> Result<Running> {
    let program = wide(spec.program.as_os_str());
    // CreateProcessW may write into the command line buffer, so it must be mutable and owned.
    let mut command_line = command_line(spec);
    let cwd = spec.working_dir().map(|d| wide(d.as_os_str()));

    let startup = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut info = PROCESS_INFORMATION::default();
    // SAFETY: every pointer is valid for the call; optional ones are null.
    let ok = unsafe {
        (api.create_process_hooked)(
            program.as_ptr(),
            command_line.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            0,
            std::ptr::null(),
            cwd.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
            &raw const startup,
            &raw mut info,
        )
    };
    if ok == 0 {
        return Err(last_error("usvfsCreateProcessHooked"));
    }
    // SAFETY: on success both handles are owned by us; the thread handle is not needed.
    unsafe { CloseHandle(info.hThread) };
    // SAFETY: `hProcess` is a valid handle we own from here on.
    let process = unsafe { OwnedHandle::from_raw_handle(info.hProcess) };
    Ok(Running::handle(process, info.dwProcessId))
}

/// Build a Windows command line: program first, each argument quoted when needed.
fn command_line(spec: &LaunchSpec) -> Vec<u16> {
    let mut line = Vec::new();
    quote(spec.program.as_os_str(), &mut line);
    for arg in &spec.args {
        line.push(u16::from(b' '));
        quote(arg, &mut line);
    }
    line.push(0);
    line
}

/// Quote one argument by the rules of `CommandLineToArgvW`: backslashes are literal except
/// before a quote, where they must be doubled.
fn quote(arg: &OsStr, out: &mut Vec<u16>) {
    use std::os::windows::ffi::OsStrExt as _;
    let units: Vec<u16> = arg.encode_wide().collect();
    let needs = units.is_empty()
        || units.iter().any(|&c| c == u16::from(b' ') || c == u16::from(b'\t') || c == u16::from(b'"'));
    if !needs {
        out.extend(units);
        return;
    }
    out.push(u16::from(b'"'));
    let mut backslashes = 0;
    for c in units {
        if c == u16::from(b'\\') {
            backslashes += 1;
        } else {
            if c == u16::from(b'"') {
                // Double the pending backslashes and escape the quote.
                out.extend(std::iter::repeat_n(u16::from(b'\\'), backslashes + 1));
            }
            backslashes = 0;
        }
        out.push(c);
    }
    // Backslashes before the closing quote must be doubled too.
    out.extend(std::iter::repeat_n(u16::from(b'\\'), backslashes));
    out.push(u16::from(b'"'));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(program: &str, args: &[&str]) -> String {
        let spec = LaunchSpec { program: program.into(), args: args.iter().map(Into::into).collect(), cwd: None };
        let units = command_line(&spec);
        String::from_utf16(&units[..units.len() - 1]).unwrap()
    }

    #[test]
    fn quotes_like_command_line_to_argv() {
        assert_eq!(line(r"C:\Games\game.exe", &["-a"]), r"C:\Games\game.exe -a");
        assert_eq!(
            line(r"C:\My Games\g.exe", &[r#"say "hi""#, r"a b\"]),
            r#""C:\My Games\g.exe" "say \"hi\"" "a b\\""#
        );
        assert_eq!(line("g", &[""]), r#"g """#);
    }
}
