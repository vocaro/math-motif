//! The parsing that the C++ and C# packages do, the same on every system: what decodes markup in encodings that
//! are not Unicode's, where the core leaves them to the host, is in `code_pages.rs`, or in `no_code_pages.rs`
//! where there is no Windows.

use math_motif_c::common::{MMLStatus, MMLText, internal};
use math_motif_c::guard;
use math_motif_c::node::{MMLNode, MMLSource, internal_with_source, parse, parse_with_source};

use crate::code_pages::unicode;

/// `mml_node_parse`, also for a document whose XML declaration names a legacy encoding. The library
/// reads the declaration, and Windows decodes the document by its code pages, unless the library has
/// `MML_FEATURE_ENCODINGS` and with it tables of its own. On another system only those tables decode it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mmlw_node_parse(data: *const u8, length: usize, result: *mut *mut MMLNode, detail: *mut *mut MMLText) -> MMLStatus {
    guard!(unsafe { internal(result, detail) }, unsafe { parse(data, length, &mut unicode, result, detail) })
}

/// `mmlw_node_parse`, which also tells where in the document each element and character is, as
/// `mml_node_parse_with_source` does.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mmlw_node_parse_with_source(
    data: *const u8,
    length: usize,
    is_utf16: bool,
    result: *mut *mut MMLNode,
    source: *mut *mut MMLSource,
    offset: *mut i64,
    detail: *mut *mut MMLText,
) -> MMLStatus {
    guard!(unsafe { internal_with_source(result, source, offset, detail) }, unsafe {
        parse_with_source(data, length, &mut unicode, is_utf16, result, source, offset, detail)
    })
}
