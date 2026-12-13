//! Keeping the JSON-RPC channel and the process's own output apart.
//!
//! A sidecar that serves line-delimited JSON-RPC on its standard output shares
//! that stream with everything else in the process that prints. A plugin's
//! `console.log` or `print` then lands on the pipe the host reads responses
//! from, and whatever it writes is taken for the runtime's answer.
//!
//! [`split_process_stdout`] settles that once, at process start: the protocol
//! keeps the pipe that standard output pointed at, and the process's standard
//! output is redirected to standard error, where the host logs it.

use std::fs::File;
use std::io;

/// Takes the pipe that is the process's standard output for the JSON-RPC
/// frames, and points the process's standard output at standard error instead.
///
/// Call it before anything in the process writes through `std::io::stdout()`:
/// on Windows the standard library keeps the first standard-output handle it
/// sees, so a writer that started earlier holds on to the pipe for good.
pub fn split_process_stdout() -> io::Result<File> {
    take_protocol_and_redirect()
}

#[cfg(unix)]
fn take_protocol_and_redirect() -> io::Result<File> {
    use std::os::fd::FromRawFd;

    // SAFETY: the two standard descriptors are the only ones touched, and both
    // calls report failure by returning a negative value.
    let protocol = unsafe {
        let protocol = libc::dup(libc::STDOUT_FILENO);
        if protocol < 0 {
            return Err(io::Error::last_os_error());
        }
        if libc::dup2(libc::STDERR_FILENO, libc::STDOUT_FILENO) < 0 {
            let error = io::Error::last_os_error();
            libc::close(protocol);
            return Err(error);
        }
        File::from_raw_fd(protocol)
    };
    Ok(protocol)
}

#[cfg(windows)]
fn take_protocol_and_redirect() -> io::Result<File> {
    use std::os::windows::io::FromRawHandle;
    use std::ptr;

    use windows_sys::Win32::Foundation::{
        CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::System::Console::{
        GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    // SAFETY: the two standard handles are only read, and the handle that is
    // written is the duplicate the protocol keeps.
    unsafe {
        let stdout = GetStdHandle(STD_OUTPUT_HANDLE);
        let stderr = GetStdHandle(STD_ERROR_HANDLE);
        if [stdout, stderr].iter().any(|handle| handle.is_null() || *handle == INVALID_HANDLE_VALUE)
        {
            return Err(io::Error::other(
                "the process has no standard output and standard error to split",
            ));
        }

        let mut protocol = ptr::null_mut();
        if DuplicateHandle(
            GetCurrentProcess(),
            stdout,
            GetCurrentProcess(),
            &mut protocol,
            0,
            1,
            DUPLICATE_SAME_ACCESS,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }

        // Standard output is descriptor 1 and standard error is descriptor 2.
        // A descriptor table belongs to one C runtime, and a process can hold
        // several: this binary has its own, linked in statically, and the DLLs
        // share another. Redirecting a descriptor closes the handle it held,
        // and a runtime whose descriptor points at a handle that is already
        // closed leaves the descriptor as it is. So only one of them is
        // redirected: the shared runtime whenever one is loaded, since that is
        // where the DLLs write from (CPython, for one), and nothing in this
        // binary writes through a descriptor. The descriptor left behind
        // points at a closed handle, so writing through it fails instead of
        // reaching the protocol.
        let redirected = match shared_runtime_dup2() {
            // The procedure is the runtime's own `_dup2`, see `shared_runtime_dup2`.
            Some(dup2) => dup2(2, 1),
            None => libc::dup2(2, 1),
        };
        if redirected < 0 {
            let error = io::Error::last_os_error();
            CloseHandle(protocol);
            return Err(error);
        }

        // `std::io::stdout()` reads this handle, not the descriptor table.
        if SetStdHandle(STD_OUTPUT_HANDLE, stderr) == 0 {
            let error = io::Error::last_os_error();
            CloseHandle(protocol);
            return Err(error);
        }

        Ok(File::from_raw_handle(protocol))
    }
}

/// `_dup2` of the C runtime the DLLs in this process share, if one is loaded.
///
/// Rust links its own runtime in, so `libc::dup2` reaches only that runtime's
/// descriptor table. The one in `ucrtbase.dll` is the table everything else
/// written in C writes through, CPython included.
#[cfg(windows)]
fn shared_runtime_dup2() -> Option<unsafe extern "C" fn(i32, i32) -> i32> {
    // SAFETY: the module is only looked up, never loaded, and `_dup2` has this
    // signature in every version of the runtime.
    unsafe {
        let procedure = shared_runtime_procedure(b"_dup2\0")?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            unsafe extern "C" fn(i32, i32) -> i32,
        >(procedure))
    }
}

/// An export of the C runtime the DLLs in this process share, when one is
/// loaded. `name` is the export's name, NUL-terminated.
#[cfg(windows)]
fn shared_runtime_procedure(name: &[u8]) -> Option<unsafe extern "system" fn() -> isize> {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::w;

    // SAFETY: the module is only looked up, never loaded, and `name` is a
    // NUL-terminated string.
    unsafe {
        let module = GetModuleHandleW(w!("ucrtbase.dll"));
        if module.is_null() {
            return None;
        }
        GetProcAddress(module, name.as_ptr())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::process::Command;

    use super::split_process_stdout;

    const CHILD_MARKER: &str = "SLAB_JSONRPC_SPLIT_STDIO_CHILD";

    /// The child half of [`process_output_leaves_the_protocol_channel`]. It
    /// does nothing unless the parent started it with the marker variable.
    #[test]
    fn child_writes_through_both_halves() {
        if std::env::var_os(CHILD_MARKER).is_none() {
            return;
        }

        split_process_stdout()
            .expect("split standard output")
            .write_all(b"via-protocol\n")
            .expect("write through the protocol half");
        // What CPython, and any C library in a DLL, does: write descriptor 1
        // through the runtime the DLLs share (or this binary's own runtime
        // when none is loaded).
        write_descriptor_1(b"via-descriptor-1\n");
        // What `std::io::stdout()` does: write the standard-output handle.
        write_standard_output_handle(b"via-standard-handle\n");
    }

    #[test]
    fn process_output_leaves_the_protocol_channel() {
        let output = Command::new(std::env::current_exe().expect("current test executable"))
            .args(["--exact", "stdio::tests::child_writes_through_both_halves", "--nocapture"])
            .env(CHILD_MARKER, "1")
            .output()
            .expect("start the child half");
        assert!(output.status.success(), "the child half failed: {output:?}");

        // The test harness of the child prints its banner before the split.
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stdout.ends_with("via-protocol\n"), "stdout: {stdout:?}");

        let mut redirected = vec!["via-descriptor-1"];
        if cfg!(windows) {
            redirected.push("via-standard-handle");
        }
        for text in redirected {
            assert!(stderr.contains(text), "{text} is not on stderr: {stderr:?}");
            assert!(!stdout.contains(text), "{text} stayed on the protocol channel: {stdout:?}");
        }
    }

    fn write_descriptor_1(bytes: &[u8]) {
        let written = match shared_runtime_write() {
            // SAFETY: the procedure is the runtime's own `_write`.
            Some(write) => unsafe { write(1, bytes.as_ptr(), bytes.len() as u32) },
            None => {
                // The standard output is descriptor 1 on every platform Slab
                // runs on.
                //
                // SAFETY: descriptor 1 belongs to the process and the buffer
                // outlives the call.
                unsafe { libc::write(1, bytes.as_ptr().cast(), bytes.len() as _) }
            }
        };
        assert_eq!(written as usize, bytes.len(), "writing descriptor 1 failed");
    }

    /// `_write` of the runtime the DLLs share, when the test executable has
    /// one loaded, the same way the implementation picks the table to
    /// redirect.
    #[cfg(windows)]
    fn shared_runtime_write() -> Option<unsafe extern "C" fn(i32, *const u8, u32) -> i32> {
        // SAFETY: `_write` has this signature in every version of the runtime.
        unsafe {
            let procedure = super::shared_runtime_procedure(b"_write\0")?;
            Some(std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                unsafe extern "C" fn(i32, *const u8, u32) -> i32,
            >(procedure))
        }
    }

    #[cfg(not(windows))]
    fn shared_runtime_write() -> Option<unsafe extern "C" fn(i32, *const u8, u32) -> i32> {
        None
    }

    #[cfg(windows)]
    fn write_standard_output_handle(bytes: &[u8]) {
        use std::ptr;

        use windows_sys::Win32::Storage::FileSystem::WriteFile;
        use windows_sys::Win32::System::Console::{GetStdHandle, STD_OUTPUT_HANDLE};

        let mut written = 0;
        // SAFETY: the handle is the process's own and the buffer outlives the call.
        let ok = unsafe {
            WriteFile(
                GetStdHandle(STD_OUTPUT_HANDLE),
                bytes.as_ptr(),
                bytes.len() as u32,
                &mut written,
                ptr::null_mut(),
            )
        };
        assert_eq!(ok, 1, "writing the standard-output handle failed");
        assert_eq!(written as usize, bytes.len());
    }

    #[cfg(not(windows))]
    fn write_standard_output_handle(_bytes: &[u8]) {}
}
