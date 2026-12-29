//! Windows: the client is a program without a console window, so what it prints goes to a file, and a start that can't
//! go on says so in a message box.

use std::path::Path;

type Handle = *mut std::ffi::c_void;

const STD_ERROR: u32 = -12i32 as u32;
/// MB_ICONERROR.
const ERROR_ICON: u32 = 0x10;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> Handle;
    fn SetStdHandle(which: u32, handle: Handle) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: Handle, text: *const u16, caption: *const u16, kind: u32) -> i32;
}

/// Sends what the client prints to `path`, keeping the last run's as `.log.old`; a stderr that already goes somewhere
/// (`2> file`) stays.
pub fn log_to(path: &Path) {
    use std::os::windows::io::IntoRawHandle as _;
    // SAFETY: no pointers go in, and the handle is only compared.
    let current = unsafe { GetStdHandle(STD_ERROR) };
    if !current.is_null() && current as isize != -1 {
        return;
    }
    let _ = path.parent().map(std::fs::create_dir_all);
    let _ = std::fs::rename(path, path.with_extension("log.old"));
    if let Ok(file) = std::fs::File::create(path) {
        // SAFETY: the file's handle is given up here, so it stays open and valid until the client ends.
        unsafe { SetStdHandle(STD_ERROR, file.into_raw_handle().cast()) };
    }
}

/// Shows `text` in a message box and waits for its OK.
pub fn tell(text: &str) {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, caption) = (wide(text), wide("Ragnarok"));
    // SAFETY: both strings end in a zero and outlive the call; no window owns the box.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), ERROR_ICON) };
}
