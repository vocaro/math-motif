//! Strings, results and the ownership that the rest of the interface shares.

use std::borrow::Cow;
use std::ffi::{CStr, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};

use math_motif::Error;
use math_motif::c_interface::Fault;
use math_motif::limits::Limit;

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

/// From `start` up to `end`, in bytes of UTF-8 or in UTF-16 units, as the place that has it says.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MMLRange {
    pub start: usize,
    pub end: usize,
}

impl MMLRange {
    pub(crate) const EMPTY: MMLRange = MMLRange { start: 0, end: 0 };
}

impl From<std::ops::Range<usize>> for MMLRange {
    fn from(std::ops::Range { start, end }: std::ops::Range<usize>) -> Self {
        MMLRange { start, end }
    }
}

/// The name of a bound, and nothing for none.
pub(crate) fn name(limit: Option<Limit>) -> MMLString {
    limit.map_or(MMLString::EMPTY, |limit| MMLString::lend(limit.name()))
}

/// `count` values, none for NULL.
///
/// # Safety
/// `data` must be NULL or have `count` values that outlive `'a`.
pub(crate) unsafe fn slice<'a, T>(data: *const T, count: usize) -> &'a [T] {
    if data.is_null() || count == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data, count) } }
}

/// Lends `values`: where they are, or NULL for none, and how many there are in `*count` unless that is NULL.
///
/// # Safety
/// `count` must be NULL or writable.
pub(crate) unsafe fn lend_slice<T>(values: &[T], count: *mut usize) -> *const T {
    if let Some(count) = unsafe { count.as_mut() } {
        *count = values.len();
    }
    if values.is_empty() { std::ptr::null() } else { values.as_ptr() }
}

/// Gives an enum that the interface takes as a number, with its values in the order of their numbers, the
/// checked way from a number to its value. A Rust enum that holds a number that is none of its values is
/// undefined behavior, so no function takes one from C, and no structure that a host fills has one.
macro_rules! numbered {
    ($name:ident: $($value:ident),+) => {
        impl $name {
            const ALL: &[$name] = &[$($name::$value),+];

            /// The value with this number, which a host may have written, if there is one.
            pub fn numbered(number: u32) -> Option<$name> {
                Self::ALL.get(number as usize).copied()
            }
        }

        // Each value is at the place of its number, and none is left out.
        const _: () = {
            let mut number = 0;
            while number < $name::ALL.len() {
                assert!($name::ALL[number] as usize == number);
                number += 1;
            }
            match $name::ALL[0] {
                $($name::$value)|+ => {}
            }
        };
    };
}
pub(crate) use numbered;

/// The body of every function that C calls: the value of `$body`, or `$otherwise` if it panics, since a
/// panic that crossed into C would end the host's process. `$otherwise` is what the function returns for
/// a defect in the library, and clears what the function hands out through its arguments.
/// `tests/guard.rs` fails for a function that C calls whose body is anything else.
#[macro_export]
macro_rules! guard {
    ($otherwise:expr, $body:expr $(,)?) => {
        match $crate::common::caught(|| $body) {
            ::std::option::Option::Some(value) => value,
            ::std::option::Option::None => $otherwise,
        }
    };
}

#[cfg(any(test, feature = "test-hooks"))]
thread_local! {
    /// Whether the next body that this thread runs through `guard!` panics before anything else.
    pub(crate) static PANICS_NEXT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The panic that a test asked for.
#[cfg(any(test, feature = "test-hooks"))]
pub(crate) fn asked_for() -> ! {
    // This crate's own tests throw it without a word on the standard error, where a real one has a message.
    #[cfg(test)]
    std::panic::resume_unwind(Box::new("a test asked for this panic"));
    #[cfg(not(test))]
    panic!("a test asked for this panic");
}

/// What `work` returns, or `None` if it panics. Use it through `guard!`.
#[doc(hidden)]
pub fn caught<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(|| {
        #[cfg(any(test, feature = "test-hooks"))]
        if PANICS_NEXT.replace(false) {
            asked_for();
        }
        work()
    }))
    // What was thrown is left as it is: to drop it could panic in turn, with nothing to catch that.
    .map_err(std::mem::forget)
    .ok()
}

/// The string at `text`, which ends in a zero byte.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_string(text: *const c_char) -> MMLString {
    guard!(MMLString::EMPTY, {
        if text.is_null() {
            return MMLString::EMPTY;
        }
        MMLString { data: text, length: unsafe { CStr::from_ptr(text) }.count_bytes() }
    })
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
    guard!(MMLString::EMPTY, unsafe { text.as_ref() }.map_or(MMLString::EMPTY, |text| MMLString::lend(&text.0)))
}

/// Adds to the end of `text`. `addition` must not be the string of `text` itself, or a part of it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_text_append(text: *mut MMLText, addition: MMLString) {
    guard!((), {
        if let Some(text) = unsafe { text.as_mut() } {
            text.0.push_str(&unsafe { addition.text() });
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_text_free(text: *mut MMLText) {
    guard!((), unsafe { free(text) })
}

/// What came of parsing or laying out.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MMLStatus {
    Ok,
    /// An element that is not laid out, which the detail names. Show the formula's `alttext`.
    Unsupported,
    /// Deeper, larger or longer than one of the bounds on untrusted input, whose name is the detail:
    /// "depth" (`MML_LIMIT_DEPTH`), "nodes" (`MML_LIMIT_NODES`), "text-length" (`MML_LIMIT_TEXT_LENGTH`),
    /// "table-work" (`MML_LIMIT_TABLE_WORK`), "text-work" (`MML_LIMIT_TEXT_WORK`), "extent"
    /// (`MML_LIMIT_EXTENT`) or "markup-bytes" (`MML_LIMIT_MARKUP_BYTES`); "markup-nodes",
    /// "element-attributes", "attributes" or "namespace-work", for the nodes, the attributes of one
    /// element, those of all and the namespace declarations of an XML document; or "repeated-nodes",
    /// for the elements laid out again to fit tables and stretched operators.
    LimitExceeded,
    /// Not MathML that can be read: an element with the wrong number of children, or XML that does
    /// not parse. The detail says what is wrong.
    InvalidMarkup,
    /// A required argument is NULL.
    InvalidArgument,
    /// A defect in this library. Nothing was returned, and the library can still be used.
    Internal,
    /// No font to lay out with: `fonts` is NULL, as `mml_fonts_new` returns it for a face that
    /// `mml_face_new` could not read. The markup is not at fault.
    FontUnavailable,
    /// The library was built without the parser for this input, which the detail names: "MathML"
    /// or "LaTeX". The markup is not at fault.
    ParserUnavailable,
}

/// Runs `work`, and hands its result or why there is none to the caller. A panic of `work` leaves both
/// places NULL.
///
/// # Safety
/// `result` and `detail` must each be NULL or writable.
pub(crate) unsafe fn finish<T>(result: *mut *mut T, detail: *mut *mut MMLText, work: impl FnOnce() -> Result<T, Error>) -> MMLStatus {
    unsafe { clear(result, detail) };
    if result.is_null() {
        return MMLStatus::InvalidArgument;
    }
    let outcome = work();
    #[cfg(feature = "test-hooks")]
    crate::hooks::after_work();
    let (status, reason) = match outcome.map_err(Fault::from) {
        Ok(value) => {
            unsafe { give(result, Some(value)) };
            return MMLStatus::Ok;
        }
        Err(Fault::Unsupported(name)) => (MMLStatus::Unsupported, name),
        Err(Fault::LimitExceeded(limit)) => (MMLStatus::LimitExceeded, limit.name().to_string()),
        Err(Fault::InvalidMarkup(reason)) => (MMLStatus::InvalidMarkup, reason),
        Err(Fault::FontUnavailable) => return MMLStatus::FontUnavailable,
        Err(Fault::Internal) => return MMLStatus::Internal,
        Err(Fault::ParserUnavailable(format)) => (MMLStatus::ParserUnavailable, format),
    };
    unsafe { give(detail, Some(MMLText(reason))) };
    status
}

/// Leaves NULL where a function hands out its result and its detail.
///
/// # Safety
/// `result` and `detail` must each be NULL or writable.
pub unsafe fn clear<T>(result: *mut *mut T, detail: *mut *mut MMLText) {
    unsafe {
        give(result, None);
        give(detail, None);
    }
}

/// What a function that hands out a result and a detail returns for a panic: neither, and the status that
/// says so.
///
/// # Safety
/// `result` and `detail` must each be NULL or writable.
pub unsafe fn internal<T>(result: *mut *mut T, detail: *mut *mut MMLText) -> MMLStatus {
    unsafe { clear(result, detail) };
    MMLStatus::Internal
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The status and the detail that come of `error`.
    fn answered(error: Error) -> (MMLStatus, Option<String>) {
        let (mut result, mut detail) = (std::ptr::dangling_mut::<u8>(), std::ptr::null_mut());
        let status = unsafe { finish(&mut result, &mut detail, || Err(error)) };
        assert!(result.is_null());
        (status, (!detail.is_null()).then(|| unsafe { Box::from_raw(detail) }.0))
    }

    #[test]
    fn each_error_of_the_core_has_its_status() {
        assert_eq!(answered(Error::Unsupported("video".into())), (MMLStatus::Unsupported, Some("video".into())));
        assert_eq!(answered(Error::LimitExceeded(Limit::TextLength)), (MMLStatus::LimitExceeded, Some("text-length".into())));
        assert_eq!(answered(Error::InvalidMarkup("mfrac".into())), (MMLStatus::InvalidMarkup, Some("mfrac".into())));
        assert_eq!(answered(Error::FontUnavailable), (MMLStatus::FontUnavailable, None));
        assert_eq!(answered(Error::Internal), (MMLStatus::Internal, None));
        assert_eq!(answered(Error::ParserUnavailable("LaTeX".into())), (MMLStatus::ParserUnavailable, Some("LaTeX".into())));
    }
}
