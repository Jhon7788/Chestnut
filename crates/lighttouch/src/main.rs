//! Chestnut desktop. One executable: run with no arguments for the app; `worker` runs one device session (started
//! by the app, one process per session because the engine starts once per process); `media-prepare` converts one
//! item for the media import; the rest are developer tools.
// Windows: a GUI program, so starting it from Explorer opens no console; commands run from a terminal attach to it.
#![cfg_attr(windows, windows_subsystem = "windows")]
mod audio;
mod cli;
mod ui;
mod worker;

fn main() {
    #[cfg(windows)]
    pin_system_opengl();
    #[cfg(windows)]
    attach_console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("worker") => worker::main(&args[1..]),
        // One media import item's conversion, in a process of its own (lighttouch_services::media::run_prepare).
        Some("media-prepare") => lighttouch_services::media::run_prepare(&args[1..]),
        Some(command) if cli::handles(command) => cli::main(&args),
        _ => match ui::run() {
            Ok(()) => 0,
            Err(e) => {
                lighttouch_core::app_log!("Chestnut couldn't open its window: {e}");
                1
            }
        },
    };
    std::process::exit(code);
}

/// Load Windows' own opengl32.dll before anything asks for it by name (issue 49). Windows looks in the executable's
/// folder first, so a Mesa opengl32.dll beside the .exe (a download folder) replaced the graphics driver for the window
/// and, through the worker, every device: they drew on the CPU, and an engine that refused software GL left iOS on its
/// Apple logo. Once a module named opengl32.dll is loaded, every later load by that name gets it: glutin's (delay-loaded,
/// build.rs) and the engine's. `LIGHTTOUCH_OPENGL32=PATH` loads that one instead, for anyone who wants Mesa on purpose.
#[cfg(windows)]
fn pin_system_opengl() {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{
        LOAD_LIBRARY_SEARCH_SYSTEM32, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW,
    };
    let chosen = std::env::var_os("LIGHTTOUCH_OPENGL32");
    let name = chosen.clone().unwrap_or_else(|| "opengl32.dll".into());
    let wide: Vec<u16> = name.encode_wide().chain(Some(0)).collect();
    // A chosen DLL's own dependencies (Mesa's libglapi.dll) come from its folder, not the executable's.
    let flags = if chosen.is_some() { LOAD_WITH_ALTERED_SEARCH_PATH } else { LOAD_LIBRARY_SEARCH_SYSTEM32 };
    // A failure leaves the ordinary search to the first use; the window then reports what it got.
    unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), flags) };
}

/// Print to the console this was started from, if any, unless output is already redirected (a worker's pipes).
#[cfg(windows)]
fn attach_console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE};
    unsafe {
        let out = GetStdHandle(STD_OUTPUT_HANDLE);
        if out.is_null() || out == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}
