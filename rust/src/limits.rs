//! Bounds on untrusted input, as the Swift engine's `MathLimits` sets them.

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
    stacker::maybe_grow(STACK_RESERVE, STACK_SEGMENT, work)
}
/// Elements in one formula, those inside tokens included.
pub const NODES: usize = 20_000;
/// Grid positions and cell comparisons a formula's tables may take, spans included.
pub const TABLE_WORK: usize = 200_000;
/// UTF-16 units of text and parts of rows that breaking text into lines may shape and assemble in
/// one pass.
pub const TEXT_WORK: usize = 2_000_000;
/// Points a formula's width, ascent or descent may reach.
pub const EXTENT: f64 = 50_000.0;
/// Bytes of markup [`crate::mathml::parse`] reads.
pub const MARKUP_BYTES: usize = 4 * 1024 * 1024;
