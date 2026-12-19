//! Strings, results and the ownership that the rest of the interface shares.

use std::borrow::Cow;
use std::ffi::{CStr, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};

use mathml_motif::Error;

/// Text that belongs to someone else.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLString {
    /// UTF-8, or NULL when `length` is zero.
    pub data: *const c_char,
    /// Bytes.
    pub length: usize,
}

impl MMLString {
    pub(crate) const EMPTY: MMLString = MMLString { data: std::ptr::null(), length: 0 };

    pub(crate) fn lend(text: &str) -> Self {
        MMLString { data: text.as_ptr().cast(), length: text.len() }
    }

    /// # Safety
    /// `data` must have `length` bytes that outlive `'a`.
    pub(crate) unsafe fn text<'a>(self) -> Cow<'a, str> {
        String::from_utf8_lossy(unsafe { slice(self.data.cast(), self.length) })
    }
}

/// `count` values, none for NULL.
///
/// # Safety
/// `data` must be NULL or have `count` values that outlive `'a`.
pub(crate) unsafe fn slice<'a, T>(data: *const T, count: usize) -> &'a [T] {
    if data.is_null() || count == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data, count) } }
}

/// The string at `text`, which ends in a zero byte.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_string(text: *const c_char) -> MMLString {
    if text.is_null() {
        return MMLString::EMPTY;
    }
    MMLString { data: text, length: unsafe { CStr::from_ptr(text) }.count_bytes() }
}

/// Text that the caller owns, or that a callback writes.
pub struct MMLText(pub(crate) String);

impl MMLText {
    /// A text for Rust that adds to this interface to hand out, as `src/bindings/windows/native` does. It is freed
    /// as any other, with `mml_text_free`.
    pub fn new(text: String) -> *mut MMLText {
        own(Some(MMLText(text)))
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_text_string(text: *const MMLText) -> MMLString {
    unsafe { text.as_ref() }.map_or(MMLString::EMPTY, |text| MMLString::lend(&text.0))
}

/// Adds to the end of `text`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_text_append(text: *mut MMLText, addition: MMLString) {
    if let Some(text) = unsafe { text.as_mut() } {
        text.0.push_str(&unsafe { addition.text() });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_text_free(text: *mut MMLText) {
    unsafe { free(text) }
}

/// What came of parsing or laying out.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MMLStatus {
    Ok,
    /// An element that is not laid out, which the detail names. Show the formula's `alttext`.
    Unsupported,
    /// Deeper, larger or longer than the bounds on untrusted input.
    LimitExceeded,
    /// Not MathML that can be read: an element with the wrong number of children, or XML that does
    /// not parse. The detail says what is wrong.
    InvalidMarkup,
    /// A required argument is NULL.
    InvalidArgument,
    /// A defect in this library. Nothing was returned, and the library can still be used.
    Internal,
}

/// Runs `work`, keeping a panic from crossing into C, which would end the process.
pub(crate) fn guarded<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(work)).ok()
}

/// Runs `work`, and hands its result or why there is none to the caller.
///
/// # Safety
/// `result` and `detail` must each be NULL or writable.
pub(crate) unsafe fn finish<T>(result: *mut *mut T, detail: *mut *mut MMLText, work: impl FnOnce() -> Result<T, Error>) -> MMLStatus {
    unsafe {
        give(result, None);
        give(detail, None);
    }
    if result.is_null() {
        return MMLStatus::InvalidArgument;
    }
    let (status, reason) = match guarded(work) {
        Some(Ok(value)) => {
            unsafe { give(result, Some(value)) };
            return MMLStatus::Ok;
        }
        Some(Err(Error::Unsupported(name))) => (MMLStatus::Unsupported, name),
        Some(Err(Error::LimitExceeded)) => return MMLStatus::LimitExceeded,
        Some(Err(Error::InvalidMarkup(reason))) => (MMLStatus::InvalidMarkup, reason),
        None => return MMLStatus::Internal,
    };
    unsafe { give(detail, Some(MMLText(reason))) };
    status
}

/// Writes an object the caller will own, or NULL, to `place` unless that is NULL.
///
/// # Safety
/// `place` must be NULL or writable.
pub(crate) unsafe fn give<T>(place: *mut *mut T, value: Option<T>) {
    if !place.is_null() {
        unsafe { place.write(own(value)) };
    }
}

pub(crate) fn own<T>(value: Option<T>) -> *mut T {
    value.map_or(std::ptr::null_mut(), |value| Box::into_raw(Box::new(value)))
}

/// # Safety
/// `object` must be NULL or from [`own`], and not used again.
pub(crate) unsafe fn free<T>(object: *mut T) {
    if !object.is_null() {
        drop(unsafe { Box::from_raw(object) });
    }
}

/// A host's context, released once with the last thing that uses it.
pub(crate) struct Context {
    pub pointer: *mut c_void,
    pub release: Option<unsafe extern "C" fn(context: *mut c_void)>,
}

// The interface requires callbacks that any thread may call, and a context that goes with them.
unsafe impl Send for Context {}
unsafe impl Sync for Context {}

impl Drop for Context {
    fn drop(&mut self) {
        if let Some(release) = self.release {
            unsafe { release(self.pointer) }
        }
    }
}
