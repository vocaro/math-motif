//! Markup in encodings that are not Unicode's, decoded by Windows where the core leaves them to the host.

use math_motif_c::common::{MMLStatus, MMLText, internal};
use math_motif_c::guard;
use math_motif_c::node::{MMLNode, MMLSource, internal_with_source, parse, parse_with_source};
use windows::Win32::Foundation::{ERROR_INVALID_FLAGS, ERROR_SUCCESS, GetLastError};
use windows::Win32::Globalization::{MB_ERR_INVALID_CHARS, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};
use windows::Win32::System::Registry::{HKEY_CLASSES_ROOT, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::{HSTRING, w};

/// `mml_node_parse`, also for a document whose XML declaration names a legacy encoding. The library
/// reads the declaration, and Windows decodes the document by its code pages, unless the library has
/// `MML_FEATURE_ENCODINGS` and with it tables of its own.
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

/// `markup` from the character set with this name, or `None` for a name that Windows does not know and
/// for bytes that are not in it.
fn unicode(name: &str, markup: &[u8]) -> Option<String> {
    String::from_utf16(&decode(code_page(name)?, markup)?).ok()
}

/// The code page for a character set's name, from the names Windows keeps in its registry, where one
/// name may stand for another.
fn code_page(name: &str) -> Option<u32> {
    // A name is letters, digits and a few signs: nothing that names another key. The library gives no
    // other, and the registry's own are held to the same.
    let is_name = |name: &str| !name.is_empty() && name.len() <= 64 && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte));
    let mut name = name.to_string();
    for _ in 0..4 {
        if !is_name(&name) {
            return None;
        }
        let key = HSTRING::from(format!("MIME\\Database\\Charset\\{name}"));
        let mut page = 0u32;
        let mut size = size_of::<u32>() as u32;
        let found = unsafe { RegGetValueW(HKEY_CLASSES_ROOT, &key, w!("InternetEncoding"), RRF_RT_REG_DWORD, None, Some((&raw mut page).cast()), Some(&mut size)) };
        if found == ERROR_SUCCESS {
            return Some(page);
        }
        let mut alias = [0u16; 128];
        let mut size = size_of_val(&alias) as u32;
        let found = unsafe { RegGetValueW(HKEY_CLASSES_ROOT, &key, w!("AliasForCharset"), RRF_RT_REG_SZ, None, Some(alias.as_mut_ptr().cast()), Some(&mut size)) };
        if found != ERROR_SUCCESS {
            return None;
        }
        let length = alias.iter().position(|&unit| unit == 0).unwrap_or(alias.len());
        name = String::from_utf16(&alias[..length]).ok()?;
    }
    None
}

/// `bytes` of a code page as UTF-16, or `None` where they are not characters of it.
fn decode(page: u32, bytes: &[u8]) -> Option<Vec<u16>> {
    if bytes.is_empty() {
        return Some(Vec::new());
    }
    // Some code pages, such as ISO-2022-JP's, take no flags, and then say nothing of what is malformed.
    for flags in [MB_ERR_INVALID_CHARS, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0)] {
        let length = unsafe { MultiByteToWideChar(page, flags, bytes, None) };
        if length <= 0 {
            if unsafe { GetLastError() } == ERROR_INVALID_FLAGS {
                continue;
            }
            return None;
        }
        let mut text = vec![0u16; length as usize];
        let written = unsafe { MultiByteToWideChar(page, flags, bytes, Some(&mut text)) };
        return (written == length).then_some(text);
    }
    None
}
