//! The public ICU C interfaces in Android's NDK (API 31) and Windows (icu.dll, Windows 10 1903).
//! UText lets the break iterator return byte offsets into UTF-8 directly.

use std::ffi::{c_char, c_void};
use std::marker::PhantomData;
use std::ptr::NonNull;

#[link(name = "icu")]
unsafe extern "C" {
    fn ubrk_open(
        kind: i32,
        locale: *const c_char,
        text: *const u16,
        length: i32,
        status: *mut i32,
    ) -> *mut c_void;
    fn ubrk_close(iterator: *mut c_void);
    fn ubrk_setUText(iterator: *mut c_void, text: *mut c_void, status: *mut i32);
    fn ubrk_next(iterator: *mut c_void) -> i32;
    fn utext_openUTF8(
        text: *mut c_void,
        bytes: *const c_char,
        length: i64,
        status: *mut i32,
    ) -> *mut c_void;
    fn utext_close(text: *mut c_void) -> *mut c_void;
}

pub(super) struct Breaks<'a> {
    iterator: NonNull<c_void>,
    text: PhantomData<&'a str>,
}

impl<'a> Breaks<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        assert!(
            text.len() <= i32::MAX as usize,
            "text is too long for ICU break positions"
        );
        let mut status = 0;
        // SAFETY: ICU creates an owned character iterator (UBRK_CHARACTER == 0) for the root
        // locale. The text will be attached as UTF-8 below.
        let pointer = unsafe { ubrk_open(0, c"root".as_ptr(), std::ptr::null(), 0, &mut status) };
        let result = Self {
            iterator: NonNull::new(pointer).expect("ICU could not create a break iterator"),
            text: PhantomData,
        };
        assert!(status <= 0, "ICU break iterator error {status}");
        // SAFETY: valid UTF-8 is borrowed for the lifetime of result. ICU clones the UText on
        // assignment; the temporary UText is released while the original bytes remain borrowed.
        let utext = unsafe {
            utext_openUTF8(
                std::ptr::null_mut(),
                text.as_ptr().cast(),
                text.len() as i64,
                &mut status,
            )
        };
        assert!(!utext.is_null(), "ICU could not open UTF-8 text");
        unsafe {
            ubrk_setUText(result.iterator.as_ptr(), utext, &mut status);
            utext_close(utext);
        }
        assert!(status <= 0, "ICU UTF-8 break iterator error {status}");
        result
    }

    pub(super) fn next(&mut self, _: &str, _: usize) -> usize {
        // SAFETY: the iterator is owned and the UTF-8 bytes it refers to still live. The caller
        // stops before calling next after the end of the string.
        let offset = unsafe { ubrk_next(self.iterator.as_ptr()) };
        usize::try_from(offset).expect("ICU ended before the string's last grapheme")
    }
}

impl Drop for Breaks<'_> {
    fn drop(&mut self) {
        // SAFETY: release the owned iterator and its UText clone exactly once.
        unsafe { ubrk_close(self.iterator.as_ptr()) };
    }
}
