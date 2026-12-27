//! Tables in the cells of a table that wraps, with STIX Two Math at 20 points. What layout keeps of
//! one table must not be drawn for another, so this binary's allocator hands a freed block out
//! again to the next request of its size: a copy that layout makes of a table is where the last one was.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ptr::null_mut;
use std::sync::Arc;

use math_motif::display::{DisplayList, DrawCommand, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::layout::{Style, lines};
use math_motif::mathml::parse;

/// The system's allocator, but that each thread keeps the small blocks it frees, by size, and takes
/// the last one freed first.
struct Reusing;

/// Blocks are kept in steps of this many bytes, which is also their alignment.
const STEP: usize = 16;
const SIZES: usize = 512;

thread_local! {
    /// The last block freed of each size. A freed block starts with the address of the one before it.
    static FREED: [Cell<*mut u8>; SIZES] = const { [const { Cell::new(null_mut()) }; SIZES] };
}

/// Which list a block is kept in, and the layout that every block there has.
fn kept(layout: Layout) -> Option<(usize, Layout)> {
    let steps = layout.size().div_ceil(STEP);
    if steps == 0 || steps >= SIZES || layout.align() > STEP {
        return None;
    }
    Some((steps, Layout::from_size_align(steps * STEP, STEP).ok()?))
}

// SAFETY: a block goes to a list whole, by the layout it was made with, and leaves the list before
// it is handed out. No list is shared between threads.
unsafe impl GlobalAlloc for Reusing {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some((steps, layout)) = kept(layout) else { return unsafe { System.alloc(layout) } };
        let last = FREED.try_with(|freed| freed[steps].get()).unwrap_or(null_mut());
        if last.is_null() {
            return unsafe { System.alloc(layout) };
        }
        FREED.with(|freed| freed[steps].set(unsafe { last.cast::<*mut u8>().read() }));
        last
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        let Some((steps, layout)) = kept(layout) else { return unsafe { System.dealloc(block, layout) } };
        let keep = |freed: &[Cell<*mut u8>; SIZES]| unsafe { block.cast::<*mut u8>().write(freed[steps].replace(block)) };
        if FREED.try_with(keep).is_err() {
            unsafe { System.dealloc(block, layout) }
        }
    }
}

#[global_allocator]
static ALLOCATOR: Reusing = Reusing;

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?)))
}

fn lay_out(fonts: &FontStack, markup: &str, width: f64) -> DisplayList {
    lines(&parse(markup.as_bytes()).unwrap(), fonts, &Style::new(20.0), width, None).unwrap()
}

fn commands(formula: &DisplayList) -> Vec<DrawCommand<'_>> {
    let mut commands = Vec::new();
    for row in &formula.rows {
        flatten(&row.items, row.origin, &mut commands);
    }
    commands
}

/// The glyphs of a formula, in drawing order.
fn glyphs(formula: &DisplayList) -> Vec<u16> {
    let run = |command: &DrawCommand| match &command.item {
        Item::Glyphs(run) => run.glyphs.to_vec(),
        _ => Vec::new(),
    };
    commands(formula).iter().flat_map(run).collect()
}

/// A table of one cell that holds the sum of `letters`.
fn table(letters: &str) -> String {
    let terms: Vec<String> = letters.chars().map(|letter| format!("<mi>{letter}</mi>")).collect();
    format!("<mtable><mtr><mtd>{}</mtd></mtr></mtable>", terms.join("<mo>+</mo>"))
}

/// Checks that a table of one row, with a cell for each of `sums` that `cell` makes, draws every
/// letter once at 41 widths, from all of its own to a fifth of it.
fn draws_each_letter_once(fonts: &FontStack, sums: &[&str], cell: impl Fn(&str) -> String) {
    let cells: String = sums.iter().map(|sum| format!("<mtd>{}</mtd>", cell(sum))).collect();
    let markup = format!("<math><mtable><mtr>{cells}</mtr></mtable></math>");
    let natural = lay_out(fonts, &markup, f64::INFINITY).width;
    let letters: Vec<(char, u16)> = sums.concat().chars().map(|letter| (letter, glyphs(&lay_out(fonts, &format!("<math><mi>{letter}</mi></math>"), f64::INFINITY))[0])).collect();
    let mut wrong = Vec::new();
    let mut wrapped = 0;
    for step in 0..=40 {
        let percent = 100 - 2 * step;
        let formula = lay_out(fonts, &markup, natural * f64::from(percent) / 100.0);
        wrapped += usize::from(formula.width < natural - 1.0);
        let drawn = glyphs(&formula);
        for &(letter, glyph) in &letters {
            let count = drawn.iter().filter(|&&found| found == glyph).count();
            if count != 1 {
                wrong.push(format!("{letter} {count} times at {percent}%"));
            }
        }
    }
    assert!(wrapped > 20, "{markup} wraps at {wrapped} widths");
    assert!(wrong.is_empty(), "{markup} draws {}", wrong.join(", "));
}

const SUMS: [&str; 3] = ["abcd", "wxyz", "pqrs"];

#[test]
fn wrapped_tables_in_fences_keep_their_own_content() {
    let Some(fonts) = stix() else { return };
    draws_each_letter_once(&fonts, &SUMS, |sum| format!("<mfenced>{}</mfenced>", table(sum)));
    draws_each_letter_once(&fonts, &SUMS, |sum| format!("<mrow><mo>(</mo>{}<mo>)</mo></mrow>", table(sum)));
}

/// A row outside a table is laid out as a table made for it, which holds a copy of the row.
#[test]
fn wrapped_tables_in_a_row_outside_a_table_keep_their_own_content() {
    let Some(fonts) = stix() else { return };
    draws_each_letter_once(&fonts, &SUMS, |sum| format!("<mtr><mtd>{}</mtd></mtr>", table(sum)));
}

/// Tables in one another wrap in fences, and in rows outside tables, as they do in the markup that
/// those stand for: each wraps to its place in the one around it, and is measured once.
#[test]
fn tables_in_one_another_wrap_as_what_they_stand_for() {
    let Some(fonts) = stix() else { return };
    let nested = |open: &str, close: &str| {
        let sum = "<mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi>";
        let inside = format!("{open}<mtable><mtr><mtd>{sum}<mo>+</mo>").repeat(5);
        format!("<math><mtable><mtr><mtd>{inside}{sum}{}</mtd></mtr></mtable></math>", format!("</mtd></mtr></mtable>{close}").repeat(5))
    };
    let pairs = [
        (nested("<mfenced>", "</mfenced>"), nested("<mrow><mo>(</mo>", "<mo>)</mo></mrow>")),
        (nested("<mtr><mtd>", "</mtd></mtr>"), nested("<mtable><mtr><mtd>", "</mtd></mtr></mtable>")),
    ];
    for (short, long) in &pairs {
        let natural = lay_out(&fonts, long, f64::INFINITY).width;
        for percent in [100, 80, 60, 40, 20] {
            let width = natural * f64::from(percent) / 100.0;
            let drawn = |markup: &str| format!("{:?}", commands(&lay_out(&fonts, markup, width)));
            assert!(drawn(short) == drawn(long), "{short} at {percent}%");
        }
    }
}
