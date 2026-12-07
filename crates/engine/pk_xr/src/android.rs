//! Android's side: lines for logcat.

use std::ffi::{CStr, CString, c_char};

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(prio: i32, tag: *const c_char, text: *const c_char) -> i32;
}

/// A line for logcat at info level, under `tag` (`adb logcat -s <tag>`).
pub fn log(tag: &CStr, s: &str) {
    let s = CString::new(s.replace('\0', " ")).unwrap_or_default();
    // SAFETY: two C strings.
    unsafe {
        __android_log_write(4, tag.as_ptr(), s.as_ptr());
    }
}
