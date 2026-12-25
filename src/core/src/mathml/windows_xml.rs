//! Windows XmlLite streaming reader. The shared core has already decoded the input to UTF-8.

use super::{ATTRIBUTE_NAMESPACES, Error, Node, TreeBuilder, limits, utf8_declaration};
use windows::{
    Win32::{Data::Xml::XmlLite::*, System::Com::IMalloc, UI::Shell::SHCreateMemStream},
    core::{Interface, PCWSTR},
};

fn invalid() -> Error {
    Error::InvalidMarkup("XML".into())
}
fn platform_error(error: windows::core::Error) -> Error {
    Error::InvalidMarkup(error.to_string())
}

fn string(
    reader: &IXmlReader,
    method: unsafe fn(&IXmlReader, *mut PCWSTR, Option<*mut u32>) -> windows::core::Result<()>,
) -> Result<String, Error> {
    let mut pointer = PCWSTR::null();
    let mut length = 0;
    // SAFETY: the reader is live; XmlLite lends its UTF-16 buffer and length until the next reader move.
    unsafe {
        method(reader, &mut pointer, Some(&mut length)).map_err(platform_error)?;
    }
    if length == 0 {
        return Ok(String::new());
    }
    if pointer.is_null() {
        return Err(invalid());
    }
    String::from_utf16(unsafe { std::slice::from_raw_parts(pointer.0, length as usize) })
        .map_err(|_| invalid())
}

fn attributes(reader: &IXmlReader) -> Result<Vec<(String, String)>, Error> {
    let mut attributes = Vec::new();
    // SAFETY: the reader is owned by the caller and every string is copied before moving it.
    unsafe {
        let mut status = reader.MoveToFirstAttribute();
        while status.0 == 0 {
            let namespace = string(reader, IXmlReader::GetNamespaceUri)?;
            // A namespace declaration is in a namespace of its own, and is not kept.
            if namespace.is_empty() || ATTRIBUTE_NAMESPACES.contains(&namespace.as_str()) {
                attributes.push((
                    string(reader, IXmlReader::GetLocalName)?,
                    string(reader, IXmlReader::GetValue)?,
                ));
            }
            status = reader.MoveToNextAttribute();
        }
        status.ok().map_err(platform_error)?;
        reader.MoveToElement().map_err(platform_error)?;
    }
    Ok(attributes)
}

pub(super) fn parse_document(text: &str) -> Result<Node, Error> {
    let text = utf8_declaration(text);
    // SAFETY: SHCreateMemStream copies the bytes; XmlLite returns an owned interface and retains its
    // input stream. All COM interface references are released by windows-rs.
    let stream = unsafe { SHCreateMemStream(Some(text.as_bytes())) }.ok_or_else(invalid)?;
    let mut raw = std::ptr::null_mut();
    unsafe {
        CreateXmlReader(&IXmlReader::IID, &mut raw, None::<&IMalloc>).map_err(platform_error)?;
    }
    if raw.is_null() {
        return Err(invalid());
    }
    let reader = unsafe { IXmlReader::from_raw(raw) };
    unsafe {
        reader
            .SetProperty(
                XmlReaderProperty_DtdProcessing.0 as u32,
                Some(DtdProcessing_Prohibit.0 as isize),
            )
            .map_err(platform_error)?;
        // The shared builder imposes the stricter limit on the retained tree and counts all elements
        // within flattened tokens, which can themselves have more than 64 levels.
        reader
            .SetProperty(
                XmlReaderProperty_MaxElementDepth.0 as u32,
                Some(limits::NODES as isize + 1),
            )
            .map_err(platform_error)?;
        reader.SetInput(&stream).map_err(platform_error)?;
    }
    let mut builder = TreeBuilder::default();
    loop {
        let mut kind = XmlNodeType_None;
        // SAFETY: XmlLite fills the node type and maintains its own stream position.
        let status = unsafe { reader.Read(Some(&mut kind)) };
        status.ok().map_err(platform_error)?;
        if status.0 == 1 {
            break;
        } // S_FALSE, end of document
        #[allow(non_upper_case_globals)] // Windows SDK constants carry their published names.
        match kind {
            XmlNodeType_Element => {
                let empty = unsafe { reader.IsEmptyElement() }.as_bool();
                let name = string(&reader, IXmlReader::GetLocalName)?;
                builder.open(&name, attributes(&reader)?)?;
                if empty {
                    builder.close()?;
                }
            }
            XmlNodeType_Text | XmlNodeType_CDATA | XmlNodeType_Whitespace => {
                builder.text(&string(&reader, IXmlReader::GetValue)?)
            }
            XmlNodeType_EndElement => builder.close()?,
            XmlNodeType_DocumentType => return Err(invalid()),
            _ => {}
        }
    }
    builder.finish()
}
