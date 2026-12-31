//! Bounds on untrusted input. Markup past one is refused with
//! [`Error::LimitExceeded`](crate::Error::LimitExceeded), which says which [`Limit`] it is, and a
//! reading leaves out what is past it.

/// Which bound a formula is past.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Limit {
    /// [`DEPTH`].
    Depth,
    /// [`NODES`].
    Nodes,
    /// [`MARKUP_NODES`].
    MarkupNodes,
    /// [`ELEMENT_ATTRIBUTES`].
    ElementAttributes,
    /// [`ATTRIBUTES`].
    Attributes,
    /// [`NAMESPACE_WORK`].
    NamespaceWork,
    /// [`REPEATED_NODES`].
    RepeatedNodes,
    /// [`TEXT_LENGTH`].
    TextLength,
    /// [`TABLE_WORK`].
    TableWork,
    /// [`TEXT_WORK`], or the like for rows without text.
    TextWork,
    /// [`EXTENT`].
    Extent,
    /// [`MARKUP_BYTES`], which also bounds the names and values of the attributes that elements take
    /// from those around them.
    MarkupBytes,
}

impl Limit {
    /// Its name in lowercase ASCII, with hyphens: `"text-length"` for [`Limit::TextLength`]. The C
    /// interface and the packages on it have the limit by this name.
    pub fn name(self) -> &'static str {
        match self {
            Limit::Depth => "depth",
            Limit::Nodes => "nodes",
            Limit::MarkupNodes => "markup-nodes",
            Limit::ElementAttributes => "element-attributes",
            Limit::Attributes => "attributes",
            Limit::NamespaceWork => "namespace-work",
            Limit::RepeatedNodes => "repeated-nodes",
            Limit::TextLength => "text-length",
            Limit::TableWork => "table-work",
            Limit::TextWork => "text-work",
            Limit::Extent => "extent",
            Limit::MarkupBytes => "markup-bytes",
        }
    }
}

/// Element nesting. Layout recurses once a level, so this also bounds stack use.
pub const DEPTH: usize = 64;
/// Bytes of stack that each level of layout starts with at least, for what it does between levels.
const STACK_RESERVE: usize = 256 << 10;
/// Bytes of the stack that layout goes on with when the thread's own has less than that.
const STACK_SEGMENT: usize = 2 << 20;

/// Runs `work` with stack to spare. Hosts lay formulas out on threads of any size, and markup within
/// [`DEPTH`] can need more than the 512 KB of a worker thread on Apple systems: running out would end
/// the process.
pub(crate) fn with_stack<R>(work: impl FnOnce() -> R) -> R {
    #[cfg(any(target_os = "android", target_vendor = "apple"))]
    if own_stack::has_reserve() {
        return work();
    }
    stacker::maybe_grow(STACK_RESERVE, STACK_SEGMENT, work)
}

/// stacker does not know where a thread's stack ends on Android, nor on iOS, tvOS, watchOS and visionOS,
/// and without that it leaves the thread's stack at once, for every formula: 2 MB mapped and unmapped
/// each time. On Android a host's callbacks then run where ART does not look for the thread, and ART
/// refuses a call into Java from there. So the thread's own stack is asked first, and stacker only once
/// that has less than the reserve. macOS goes the same way, where stacker would ask the same, so that
/// the tests below run with the core's others on a Mac.
#[cfg(any(target_os = "android", target_vendor = "apple"))]
mod own_stack {
    use std::cell::Cell;

    thread_local! {
        /// The thread's own stack, from its least address: unset until it is asked for, then `None` if
        /// the system does not say.
        static OWN: Cell<Option<Option<(usize, usize)>>> = const { Cell::new(None) };
    }

    /// The calling thread's own stack, from its least address to the one past its greatest.
    #[cfg(target_os = "android")]
    fn bounds() -> Option<(usize, usize)> {
        let mut attributes = std::mem::MaybeUninit::<libc::pthread_attr_t>::uninit();
        let mut base = std::ptr::null_mut();
        let mut size = 0;
        unsafe {
            if libc::pthread_getattr_np(libc::pthread_self(), attributes.as_mut_ptr()) != 0 {
                return None;
            }
            let found = libc::pthread_attr_getstack(attributes.as_ptr(), &mut base, &mut size) == 0;
            libc::pthread_attr_destroy(attributes.as_mut_ptr());
            found.then_some((base as usize, base as usize + size))
        }
    }

    #[cfg(target_vendor = "apple")]
    fn bounds() -> Option<(usize, usize)> {
        // SAFETY: both read the record of the calling thread, which lives as long as the calls.
        let (end, size) = unsafe {
            let thread = libc::pthread_self();
            (libc::pthread_get_stackaddr_np(thread) as usize, libc::pthread_get_stacksize_np(thread))
        };
        // The address is that of the high end, where the stack starts.
        Some((end.checked_sub(size)?, end))
    }

    /// Whether this is the thread's own stack with the reserve left on it.
    pub(super) fn has_reserve() -> bool {
        let marker = 0u8;
        let here = std::ptr::from_ref(&marker) as usize;
        let own = OWN.with(|own| {
            own.get().unwrap_or_else(|| {
                let found = bounds();
                own.set(Some(found));
                found
            })
        });
        own.is_some_and(|(least, end)| here < end && here.checked_sub(least).is_some_and(|left| left >= super::STACK_RESERVE))
    }

    #[cfg(test)]
    mod tests {
        use super::super::with_stack;

        fn place() -> usize {
            let marker = 0u8;
            std::hint::black_box(std::ptr::from_ref(&marker) as usize)
        }

        #[test]
        fn a_thread_with_room_stays_on_its_own_stack() {
            let run = || place().abs_diff(with_stack(place));
            let apart = std::thread::Builder::new().stack_size(2 << 20).spawn(run).unwrap().join().unwrap();
            assert!(apart < 64 << 10, "{apart} bytes apart");
        }

        #[test]
        fn a_thread_with_little_room_goes_on_elsewhere() {
            let run = || {
                let (least, end) = super::bounds().unwrap();
                let inside = with_stack(place);
                inside < least || inside >= end
            };
            assert!(std::thread::Builder::new().stack_size(128 << 10).spawn(run).unwrap().join().unwrap());
        }
    }
}
/// Elements in one formula, those inside tokens included.
pub const NODES: usize = 20_000;
/// Nodes of an XML document that are read, comments, processing instructions and text included. A
/// document of [`NODES`] elements with text between them all has about 60,000.
pub const MARKUP_NODES: usize = 100_000;
/// Attributes of one element of markup, namespace declarations included.
pub const ELEMENT_ATTRIBUTES: usize = 256;
/// Attributes of all the elements of a document.
pub const ATTRIBUTES: usize = 200_000;
/// Namespace declarations in scope that the names of a document's elements and attributes are
/// looked up in, counted at each lookup.
pub const NAMESPACE_WORK: usize = 4_000_000;
/// Elements that one formula may lay out again, apart from the elements it has: cells and stretched
/// operators, in all the passes that fitting it to a line takes.
pub const REPEATED_NODES: usize = 1_000_000;
/// UTF-16 units of token text in one formula.
pub const TEXT_LENGTH: usize = 50_000;
/// Grid positions and cell comparisons a formula's tables may take, spans included.
pub const TABLE_WORK: usize = 200_000;
/// UTF-16 units of text and parts of rows that breaking text into lines may shape and assemble in
/// one pass.
pub const TEXT_WORK: usize = 2_000_000;
/// Parts of rows without text that breaking a formula into lines may assemble, in all the passes that
/// fitting it to a line takes. A part placed in a row counts as 16, the time it takes against one that is
/// only looked at for a wrapper, such as a background, that is built again for the row. All of it takes
/// about two seconds.
pub(crate) const ROW_WORK: usize = 200_000_000;
/// Points a formula's width, ascent or descent may reach.
pub const EXTENT: f64 = 50_000.0;
/// Bytes of markup that `mathml::parse` and `latex::parse` read.
pub const MARKUP_BYTES: usize = 4 * 1024 * 1024;
/// Variation settings read for one instance of a font. The settings after them are ignored.
pub const VARIATIONS: usize = 64;
