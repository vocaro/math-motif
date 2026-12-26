//! Bounded decoding for the Android SDK XML parser, linked privately into the JNI library.

use std::ffi::c_void;

use math_motif::mathml::decode_markup_with_decoder;
use crate::common::{MMLStatus, MMLText, finish, internal, slice};
use crate::guard;
use crate::common::MMLString;
use crate::node::decoded;

/// The text of a document, with `decode` and `context` as `mml_node_parse_with_decoder` takes them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_markup_decode(
    data: *const u8,
    length: usize,
    context: *mut c_void,
    decode: Option<unsafe extern "C" fn(context: *mut c_void, encoding: MMLString, data: *const u8, length: usize, decoded: *mut MMLText) -> bool>,
    result: *mut *mut MMLText,
    detail: *mut *mut MMLText,
) -> MMLStatus {
    guard!(unsafe { internal(result, detail) }, unsafe {
        finish::<MMLText>(result, detail, || {
            decode_markup_with_decoder(slice(data, length), &mut |name, bytes| decoded(decode, context, name, bytes)).map(MMLText)
        })
    })
}
