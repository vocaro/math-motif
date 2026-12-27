//! The names that OpenType gives the axes of a variable font.

use std::fmt;

/// The four bytes that name an axis of a variable font, as `wght` its weight.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tag([u8; 4]);

impl Tag {
    /// The tag of these bytes: `Tag::new(b"wght")`.
    pub const fn new(bytes: &[u8; 4]) -> Self {
        Tag(*bytes)
    }

    /// The tag that is `number` with its first byte the highest: 0x77676874 is `wght`.
    pub const fn from_u32(number: u32) -> Self {
        Tag(number.to_be_bytes())
    }

    /// The tag as a number, as [`Tag::from_u32`] takes it.
    pub const fn to_u32(self) -> u32 {
        u32::from_be_bytes(self.0)
    }

    /// The tag as read-fonts and what is built on it have it.
    pub(crate) fn for_tables(self) -> read_fonts::types::Tag {
        read_fonts::types::Tag::new(&self.0)
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.escape_ascii().fmt(formatter)
    }
}

impl fmt::Debug for Tag {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Tag({self})")
    }
}

#[cfg(test)]
mod tests {
    use super::Tag;

    #[test]
    fn a_tag_is_its_bytes_and_their_number() {
        let weight = Tag::new(b"wght");
        assert_eq!((weight, weight.to_u32()), (Tag::from_u32(0x7767_6874), 0x7767_6874));
        assert_eq!(weight.for_tables().to_be_bytes(), *b"wght");
        assert_eq!((weight.to_string(), format!("{:?}", Tag::from_u32(0))), ("wght".to_string(), r"Tag(\x00\x00\x00\x00)".to_string()));
    }
}
