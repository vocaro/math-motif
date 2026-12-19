//! Bounded decoding for the Android SDK XML parser, linked privately into the JNI library.

use mathml_motif::mathml::decode_markup;
use crate::common::{MMLStatus, MMLText, finish, slice};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_markup_decode(data: *const u8, length: usize, result: *mut *mut MMLText, detail: *mut *mut MMLText) -> MMLStatus {
    unsafe { finish::<MMLText>(result, detail, || decode_markup(slice(data, length)).map(MMLText)) }
}
