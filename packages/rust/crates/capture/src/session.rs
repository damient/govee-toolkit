//! Whether the login session of the user is locked.

/// Whether the screen of the session is locked. A locked screen shows the
/// login window, and the capture of it gives the wallpaper or nothing.
///
/// Only macOS tells. Other platforms answer `false`: on Windows the capture
/// of a locked desktop fails by itself.
#[must_use]
pub fn session_locked() -> bool {
    imp::locked()
}

#[cfg(target_os = "macos")]
mod imp {
    #![allow(unsafe_code)]

    use std::ffi::{c_char, c_void};

    /// `kCFStringEncodingUTF8`.
    const UTF8: u32 = 0x0800_0100;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGSessionCopyCurrentDictionary() -> *const c_void;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFDictionaryGetValue(dict: *const c_void, key: *const c_void) -> *const c_void;
        fn CFStringCreateWithCString(
            alloc: *const c_void,
            text: *const c_char,
            encoding: u32,
        ) -> *const c_void;
        fn CFBooleanGetValue(boolean: *const c_void) -> bool;
        fn CFRelease(object: *const c_void);
    }

    pub(super) fn locked() -> bool {
        // SAFETY: each object that a `Create` or `Copy` function returns is
        // released once. `CFDictionaryGetValue` follows the "get" rule: the
        // value belongs to the dictionary and stays valid until it is
        // released. The key is a NUL-terminated literal. The dictionary
        // holds a `CFBoolean` under this key, or nothing.
        unsafe {
            let session = CGSessionCopyCurrentDictionary();
            if session.is_null() {
                return false;
            }
            let key = CFStringCreateWithCString(
                std::ptr::null(),
                c"CGSSessionScreenIsLocked".as_ptr(),
                UTF8,
            );
            let locked = if key.is_null() {
                false
            } else {
                let value = CFDictionaryGetValue(session, key);
                let on = !value.is_null() && CFBooleanGetValue(value);
                CFRelease(key);
                on
            };
            CFRelease(session);
            locked
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    pub(super) fn locked() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_answer_comes_without_a_fault() {
        let _ = super::session_locked();
    }
}
