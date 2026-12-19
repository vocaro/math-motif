//! The public ICU bidi APIs available on Android API 31 and Windows 10 version 1903.

use super::Analysis;
use std::{ffi::c_void, ptr::NonNull};

#[link(name = "icu")]
unsafe extern "C" {
    fn ubidi_open() -> *mut c_void;
    fn ubidi_close(bidi: *mut c_void);
    fn ubidi_setPara(
        bidi: *mut c_void,
        text: *const u16,
        length: i32,
        level: u8,
        embedding_levels: *mut u8,
        status: *mut i32,
    );
    fn ubidi_getParaLevel(bidi: *const c_void) -> u8;
    fn ubidi_getLevels(bidi: *mut c_void, status: *mut i32) -> *const u8;
    fn ubidi_reorderVisual(levels: *const u8, length: i32, index_map: *mut i32);
    fn u_charDirection(character: i32) -> i32;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Level(u8);

impl Level {
    pub(crate) fn ltr() -> Self {
        Self(0)
    }
    pub(crate) fn rtl() -> Self {
        Self(1)
    }
    pub(crate) fn is_rtl(self) -> bool {
        self.0 % 2 == 1
    }
}

struct Bidi(NonNull<c_void>);

impl Drop for Bidi {
    fn drop(&mut self) {
        // SAFETY: the object was created by ubidi_open and is owned here.
        unsafe { ubidi_close(self.0.as_ptr()) };
    }
}

pub(crate) fn paragraph(text: &str, base: Option<Level>) -> Analysis {
    if text.is_empty() {
        return Analysis {
            levels: Vec::new(),
            runs: Vec::new(),
            base: base.unwrap_or(Level::ltr()),
        };
    }
    // The core resolves even text containing paragraph separators as one paragraph. ICU normally
    // starts a new paragraph at class B; analyze those characters as segment separators (class S)
    // so the first strong character and embedding context remain shared. Both are reset by L1.
    // These are all class B characters, and each occupies one UTF-16 unit.
    let utf16: Vec<u16> = text
        .encode_utf16()
        .map(|unit| match unit {
            0x000a | 0x000d | 0x001c..=0x001e | 0x0085 | 0x2029 => 0x0009,
            _ => unit,
        })
        .collect();
    let length = i32::try_from(utf16.len()).expect("text is too long for ICU bidi analysis");
    // SAFETY: the bidi object is created by ICU and owned until Drop. UTF-16 storage outlives it.
    let bidi =
        Bidi(NonNull::new(unsafe { ubidi_open() }).expect("ICU could not open bidi analysis"));
    let mut status = 0;
    // UBIDI_DEFAULT_LTR selects the first strong character with left-to-right as the fallback.
    unsafe {
        ubidi_setPara(
            bidi.0.as_ptr(),
            utf16.as_ptr(),
            length,
            base.map_or(0xfe, |level| level.0),
            std::ptr::null_mut(),
            &mut status,
        )
    };
    assert!(status <= 0, "ICU bidi paragraph error {status}");
    // SAFETY: ICU returns a level for every UTF-16 unit in the paragraph, valid until the object closes.
    let base = Level(unsafe { ubidi_getParaLevel(bidi.0.as_ptr()) });
    let levels = unsafe { ubidi_getLevels(bidi.0.as_ptr(), &mut status) };
    assert!(
        status <= 0 && !levels.is_null(),
        "ICU bidi level error {status}"
    );
    let utf16_levels = unsafe { std::slice::from_raw_parts(levels, utf16.len()) };
    let mut offset = 0;
    let mut levels = Vec::with_capacity(text.len());
    let mut runs: Vec<std::ops::Range<usize>> = Vec::new();
    for (start, character) in text.char_indices() {
        let level = Level(utf16_levels[offset]);
        let end = start + character.len_utf8();
        match runs.last_mut() {
            Some(range) if levels.last() == Some(&level) => range.end = end,
            _ => runs.push(start..end),
        }
        levels.resize(end, level);
        offset += character.len_utf16();
    }
    Analysis { levels, runs, base }
}

pub(crate) fn reorder_visual(levels: &[Level]) -> Vec<usize> {
    if levels.is_empty() {
        return Vec::new();
    }
    let raw: Vec<u8> = levels.iter().map(|level| level.0).collect();
    let length = i32::try_from(raw.len()).expect("too many bidi runs for ICU");
    let mut map = vec![0; raw.len()];
    // SAFETY: both arrays contain length elements. ICU writes the visual-to-logical permutation.
    unsafe { ubidi_reorderVisual(raw.as_ptr(), length, map.as_mut_ptr()) };
    map.into_iter().map(|index| index as usize).collect()
}

pub(crate) fn is_reset_at_line_end(character: char) -> bool {
    // SAFETY: every Rust char is a valid Unicode scalar. UCharDirection values are defined in uchar.h.
    matches!(unsafe { u_charDirection(character as i32) }, 7..=9 | 11..=12 | 14..=16 | 18..=22)
}
