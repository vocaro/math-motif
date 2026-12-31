//! What the fuzz targets share: a budget of memory and time for each input, and what is done with a
//! formula once it is read.
//!
//! libFuzzer stops at a panic, at a fault that AddressSanitizer reports and at an input that never
//! returns. An input that returns, but took too much, is a fault too, and [`within_budget`] makes it a
//! panic or an abort, so that libFuzzer keeps the input.

use std::alloc::{GlobalAlloc, Layout, System};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use math_motif::font::{Face, FontStack};
use math_motif::layout::{Style, lines};
use math_motif::mathml::Node;
use math_motif::source::SourceMap;
use math_motif::speech::{Catalog, read};

/// The most bytes that one input may hold at once, beyond what was held before it.
pub const MEMORY: usize = 256 << 20;
/// The most CPU time that one input may take. It counts no time spent waiting for a core, so a busy Mac
/// fails no input. The checks and the coverage counters make the core about ten times slower than a release,
/// so this is six seconds of that. The longest formulas that the core's limits let through take four or five.
pub const TIME: Duration = Duration::from_secs(60);

struct Counting;

/// The bytes held now. It wraps below zero and back if memory from before the count is freed in it.
static HELD: AtomicUsize = AtomicUsize::new(0);
static IS_COUNTING: AtomicBool = AtomicBool::new(false);

impl Counting {
    /// Counts `size` more bytes, and ends the process if they are over the budget.
    fn take(size: usize) {
        if !IS_COUNTING.load(Relaxed) { return; }
        let held = HELD.fetch_add(size, Relaxed).wrapping_add(size) as isize;
        if held > MEMORY as isize || size > MEMORY {
            // Nothing here may allocate or unwind. libFuzzer keeps the input of an abort.
            let message = b"fuzz: the input is over its budget of memory\n";
            unsafe { libc::write(2, message.as_ptr().cast(), message.len()) };
            std::process::abort();
        }
    }

    fn give(size: usize) {
        if IS_COUNTING.load(Relaxed) { HELD.fetch_sub(size, Relaxed); }
    }
}

// SAFETY: the system's allocator does the work, with the layouts it is given.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        Self::take(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        Self::take(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        Self::give(layout.size());
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        Self::take(size);
        Self::give(layout.size());
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The CPU time this thread has taken.
pub fn cpu_time() -> Duration {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: the call writes to `time` alone.
    assert_eq!(unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) }, 0);
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

/// Runs `work` on one input, and fails if it holds more than [`MEMORY`] or takes longer than [`TIME`].
pub fn within_budget(work: impl FnOnce()) {
    HELD.store(0, Relaxed);
    IS_COUNTING.store(true, Relaxed);
    let start = cpu_time();
    work();
    let taken = cpu_time() - start;
    IS_COUNTING.store(false, Relaxed);
    assert!(taken <= TIME, "fuzz: the input is over its budget of time: {taken:?}");
}

/// STIX Two Math, with a MATH table and stretched glyphs, from macOS's font folder.
static FONTS: LazyLock<FontStack> = LazyLock::new(|| {
    let path = "/System/Library/Fonts/Supplemental/STIXTwoMath.otf";
    let data = std::fs::read(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap()))
});

/// Loads what every formula needs, before the first is measured.
pub fn prepare() {
    LazyLock::force(&FONTS);
}

/// Checks the source map of a formula against the `markup` it was read from, where the caller has that as the
/// parser decoded it, then reads the formula aloud and lays it out on narrow lines. A refusal is an answer like
/// any other.
pub fn use_formula(root: &Node, map: &SourceMap, markup: Option<&str>) {
    if let Some(markup) = markup {
        check_map(root, map, markup);
    }
    read(root, "en", Catalog::standard());
    lay_out(root, &FONTS);
}

/// Lays `root` out on narrow lines, whose extents must be numbers.
pub fn lay_out(root: &Node, fonts: &FontStack) {
    if let Ok(formula) = lines(root, fonts, &Style::new(20.0), 200.0, None) {
        let extents = [formula.width, formula.ascent, formula.descent];
        assert!(extents.iter().all(|extent| extent.is_finite()), "{extents:?}");
        formula.draw_commands(Default::default());
    }
}

/// Every place that the map gives must be one that a host can cut out of the markup.
fn check_map(root: &Node, map: &SourceMap, markup: &str) {
    let check = |place: Option<Range<usize>>| {
        if let Some(place) = place {
            assert!(markup.get(place.clone()).is_some(), "{place:?} of {} bytes", markup.len());
        }
    };
    let mut pending = vec![root];
    let mut index = 0;
    while let Some(node) = pending.pop() {
        check(map.element(index));
        check(map.text(index, 0..node.text.len()));
        index += 1;
        pending.extend(node.children.iter().rev());
    }
}
