//! What the bindings' panic tests need of the library: a way to make it panic on request. No header declares
//! it, and only a build with the feature `test-hooks` has it, which `scripts/build-panic-tests.sh` makes.
//! `scripts/check_test_hooks.py` finds the function's name and the panic's message in such a build, and fails
//! for a shipped library that has either.

use std::cell::Cell;

use crate::common::{PANICS_NEXT, asked_for};
use crate::guard;

// Every library that is shipped is a release build.
#[cfg(not(debug_assertions))]
compile_error!("the feature `test-hooks` is for the panic tests, never for a release build");

thread_local! {
    /// Whether the next parse or layout of this thread panics once its work is done.
    static WORK_PANICS: Cell<bool> = const { Cell::new(false) };
}

/// Makes one call of this thread into the library panic: the next one, before it does anything, or, with
/// `is_after_work`, the next that parses or lays out, when it has its result and has not handed it over.
///
/// cbindgen:ignore
#[unsafe(no_mangle)]
pub extern "C" fn math_motif_test_panic(is_after_work: bool) {
    guard!((), if is_after_work { WORK_PANICS.set(true) } else { PANICS_NEXT.set(true) })
}

pub(crate) fn after_work() {
    if WORK_PANICS.replace(false) {
        asked_for();
    }
}
