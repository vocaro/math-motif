//! A system without Windows' code pages: only a library with the core's own tables, which asks no host, reads
//! markup in encodings that are not Unicode's.

/// There is nothing to decode with here.
pub(crate) fn unicode(_name: &str, _markup: &[u8]) -> Option<String> {
    None
}
