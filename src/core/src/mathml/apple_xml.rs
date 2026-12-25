//! The Apple SDK's libxml2 streaming reader. The input is already decoded by the shared core.

use super::{ATTRIBUTE_NAMESPACES, Error, Node, TreeBuilder, utf8_declaration};
use std::{
    ffi::{CStr, c_char, c_void},
    ptr::NonNull,
};

#[link(name = "xml2")]
unsafe extern "C" {
    fn xmlReaderForMemory(
        buffer: *const c_char,
        size: i32,
        url: *const c_char,
        encoding: *const c_char,
        options: i32,
    ) -> *mut c_void;
    fn xmlFreeTextReader(reader: *mut c_void);
    fn xmlTextReaderSetErrorHandler(
        reader: *mut c_void,
        handler: Option<unsafe extern "C" fn(*mut c_void, *const c_char, i32, *mut c_void)>,
        context: *mut c_void,
    );
    fn xmlTextReaderRead(reader: *mut c_void) -> i32;
    fn xmlTextReaderNodeType(reader: *mut c_void) -> i32;
    fn xmlTextReaderConstLocalName(reader: *mut c_void) -> *const c_char;
    fn xmlTextReaderConstNamespaceUri(reader: *mut c_void) -> *const c_char;
    fn xmlTextReaderConstValue(reader: *mut c_void) -> *const c_char;
    fn xmlTextReaderIsEmptyElement(reader: *mut c_void) -> i32;
    fn xmlTextReaderMoveToFirstAttribute(reader: *mut c_void) -> i32;
    fn xmlTextReaderMoveToNextAttribute(reader: *mut c_void) -> i32;
    fn xmlTextReaderMoveToElement(reader: *mut c_void) -> i32;
}

fn invalid() -> Error {
    Error::InvalidMarkup("XML".into())
}

struct Reader(NonNull<c_void>);

impl Drop for Reader {
    fn drop(&mut self) {
        // SAFETY: the reader was allocated by xmlReaderForMemory and is released exactly once.
        unsafe { xmlFreeTextReader(self.0.as_ptr()) };
    }
}

impl Reader {
    fn name(&self) -> Result<&str, Error> {
        // SAFETY: these borrowed, NUL-terminated UTF-8 strings remain valid until the next reader move.
        unsafe { string(xmlTextReaderConstLocalName(self.0.as_ptr())) }
    }

    fn value(&self) -> Result<&str, Error> {
        unsafe { string(xmlTextReaderConstValue(self.0.as_ptr())) }
    }

    /// Whether the attribute the reader is at is one to keep. A namespace declaration is not: it is
    /// in a namespace of its own.
    fn is_attribute_read(&self) -> Result<bool, Error> {
        // SAFETY: as for `name`. The pointer is NULL where there is no namespace.
        let namespace = unsafe { xmlTextReaderConstNamespaceUri(self.0.as_ptr()) };
        Ok(namespace.is_null() || ATTRIBUTE_NAMESPACES.contains(&unsafe { string(namespace)? }))
    }

    fn attributes(&mut self) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = Vec::new();
        // SAFETY: all reader calls use the live object. Copy each attribute before moving the reader.
        unsafe {
            let mut status = xmlTextReaderMoveToFirstAttribute(self.0.as_ptr());
            while status == 1 {
                if self.is_attribute_read()? {
                    attributes.push((self.name()?.to_owned(), self.value()?.to_owned()));
                }
                status = xmlTextReaderMoveToNextAttribute(self.0.as_ptr());
            }
            if status < 0 {
                return Err(invalid());
            }
            if xmlTextReaderMoveToElement(self.0.as_ptr()) < 0 {
                return Err(invalid());
            }
        }
        Ok(attributes)
    }
}

unsafe fn string<'a>(pointer: *const c_char) -> Result<&'a str, Error> {
    if pointer.is_null() {
        return Err(invalid());
    }
    // SAFETY: the caller owns the live reader and does not move it while using this value.
    unsafe { CStr::from_ptr(pointer).to_str().map_err(|_| invalid()) }
}

unsafe extern "C" fn report_error(
    context: *mut c_void,
    _: *const c_char,
    severity: i32,
    _: *mut c_void,
) {
    // XML_PARSER_SEVERITY_VALIDITY_ERROR == 2, XML_PARSER_SEVERITY_ERROR == 4.
    if severity == 2 || severity == 4 {
        // SAFETY: the reader is confined to one thread and receives this pointer to its live flag.
        unsafe { *context.cast::<bool>() = true };
    }
}

/// Apple ships libxml2 2.9 headers without XML_PARSE_NO_XXE. Reject DTD declarations before any
/// parser call; a declaration in a comment, CDATA section, or processing instruction is inert.
fn forbid_dtd(mut text: &str) -> Result<(), Error> {
    while let Some(start) = text.find('<') {
        text = &text[start..];
        if text.starts_with("<!DOCTYPE") {
            return Err(Error::InvalidMarkup("DOCTYPE".into()));
        }
        let terminator = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")]
            .into_iter()
            .find_map(|(open, close)| text.strip_prefix(open).map(|rest| (rest, close)));
        if let Some((rest, close)) = terminator {
            let Some(end) = rest.find(close) else {
                return Err(invalid());
            };
            text = &rest[end + close.len()..];
        } else {
            text = &text[1..];
        }
    }
    Ok(())
}

pub(super) fn parse_document(text: &str) -> Result<Node, Error> {
    forbid_dtd(text)?;
    let text = utf8_declaration(text);
    let mut saw_error = false;
    // XML_PARSE_NONET prevents network access, XML_PARSE_HUGE allows the shared tree builder's own
    // limits (including deeply nested descendants within flattened tokens). DTD loading, validation,
    // recovery and entity substitution are all disabled. Input is bounded and DTDs are refused above.
    let options = (1 << 11) | (1 << 19);
    let pointer = unsafe {
        xmlReaderForMemory(
            text.as_ptr().cast(),
            text.len() as i32,
            std::ptr::null(),
            c"UTF-8".as_ptr(),
            options,
        )
    };
    let mut reader = Reader(NonNull::new(pointer).ok_or_else(invalid)?);
    // SAFETY: reader and its input outlive every call. The error flag outlives reader.
    unsafe {
        xmlTextReaderSetErrorHandler(
            reader.0.as_ptr(),
            Some(report_error),
            (&mut saw_error as *mut bool).cast(),
        )
    };
    let mut builder = TreeBuilder::default();
    loop {
        let status = unsafe { xmlTextReaderRead(reader.0.as_ptr()) };
        if saw_error || status < 0 {
            return Err(invalid());
        }
        if status == 0 {
            break;
        }
        let kind = unsafe { xmlTextReaderNodeType(reader.0.as_ptr()) };
        match kind {
            1 => {
                // XML_READER_TYPE_ELEMENT
                let empty = unsafe { xmlTextReaderIsEmptyElement(reader.0.as_ptr()) } == 1;
                let name = reader.name()?.to_owned();
                let attributes = reader.attributes()?;
                builder.open(&name, attributes)?;
                if empty {
                    builder.close()?;
                }
            }
            3 | 4 | 13 | 14 => builder.text(reader.value()?), // text, CDATA, whitespace
            5 | 6 | 10 => return Err(invalid()), // entities and document type declarations
            15 => builder.close()?,
            _ => {}
        }
    }
    builder.finish()
}
