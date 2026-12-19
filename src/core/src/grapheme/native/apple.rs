//! CoreFoundation composed-character ranges, whose indices count UTF-16 units.

use std::ffi::c_void;
use std::ptr::NonNull;

#[repr(C)]
struct Range {
    location: isize,
    length: isize,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithBytes(
        allocator: *const c_void,
        bytes: *const u8,
        length: isize,
        encoding: u32,
        external: u8,
    ) -> *mut c_void;
    fn CFStringGetRangeOfComposedCharactersAtIndex(string: *const c_void, index: isize) -> Range;
    fn CFRelease(object: *const c_void);
}

pub(super) struct Breaks {
    string: NonNull<c_void>,
    utf16_offset: isize,
}

impl Breaks {
    pub(super) fn new(text: &str) -> Self {
        // SAFETY: text supplies valid UTF-8 for the specified byte length. CoreFoundation copies
        // the string and the allocation is released by Drop.
        let string = unsafe {
            CFStringCreateWithBytes(
                std::ptr::null(),
                text.as_ptr(),
                text.len() as isize,
                0x0800_0100,
                0,
            )
        };
        Self {
            string: NonNull::new(string).expect("CoreFoundation could not create a UTF-8 string"),
            utf16_offset: 0,
        }
    }

    pub(super) fn next(&mut self, text: &str, start: usize) -> usize {
        // SAFETY: the string is owned, and the offset was either zero or the end of a preceding
        // valid range. The caller invokes this only while UTF-8 text remains.
        let range = unsafe {
            CFStringGetRangeOfComposedCharactersAtIndex(self.string.as_ptr(), self.utf16_offset)
        };
        // Composed-character ranges can overlap (for example, a regional-indicator pair
        // followed by a combining mark). Consume the remaining suffix of the reported range.
        let range_end = range.location + range.length;
        assert!(
            range.location <= self.utf16_offset && range_end > self.utf16_offset,
            "invalid CoreFoundation grapheme range {} + {} at {}",
            range.location,
            range.length,
            self.utf16_offset
        );
        let mut remaining = (range_end - self.utf16_offset) as usize;
        self.utf16_offset = range_end;
        let mut end = start;
        for character in text[start..].chars() {
            remaining = remaining
                .checked_sub(character.len_utf16())
                .expect("CoreFoundation split a Unicode scalar");
            end += character.len_utf8();
            if remaining == 0 {
                return end;
            }
        }
        panic!("CoreFoundation returned a grapheme beyond the string")
    }
}

impl Drop for Breaks {
    fn drop(&mut self) {
        // SAFETY: this is the owned reference returned by CFStringCreateWithBytes.
        unsafe { CFRelease(self.string.as_ptr()) };
    }
}
