//! The cache of fonts through the C interface, on every system that has the C++ and C# packages' tests: what
//! it gives again, and what it lets go of when it is emptied. One test, since a process has one cache.
#![cfg(not(target_os = "android"))]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use math_motif_windows::common::{MMLStatus, MMLString};
use math_motif_windows::font_cache::{MMLWFonts, mmlw_fonts_core, mmlw_fonts_empty_cache, mmlw_fonts_free, mmlw_fonts_new_from_file};
use math_motif_windows::layout::{MMLLayout, mml_layout_free, mml_layout_metrics, mml_layout_new, mml_style};
use math_motif_windows::node::{mml_node_free, mml_node_parse};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../tests/fixtures/fonts").join(name)
}

fn fonts(path: &Path) -> *mut MMLWFonts {
    let path = path.to_str().unwrap();
    unsafe { mmlw_fonts_new_from_file(MMLString { data: path.as_ptr().cast(), length: path.len() }, 0, std::ptr::null(), 0) }
}

fn layout(fonts: *const MMLWFonts) -> *mut MMLLayout {
    let markup = b"<math><mn>1</mn></math>";
    let (mut node, mut layout) = (std::ptr::null_mut(), std::ptr::null_mut());
    unsafe {
        assert_eq!(mml_node_parse(markup.as_ptr(), markup.len(), &mut node, std::ptr::null_mut()), MMLStatus::Ok);
        let status = mml_layout_new(node, mmlw_fonts_core(fonts), &mml_style(20.0), f64::INFINITY, f64::NAN, &mut layout, std::ptr::null_mut());
        assert_eq!(status, MMLStatus::Ok);
        mml_node_free(node);
    }
    layout
}

fn width(layout: *const MMLLayout) -> f64 {
    unsafe { mml_layout_metrics(layout) }.width
}

#[test]
fn a_font_file_is_the_hosts_again() {
    let directory = std::env::temp_dir().join(format!("math-motif-font-cache-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("font.ttf");
    std::fs::copy(fixture("Ahem.ttf"), &file).unwrap();

    let first = fonts(&file);
    let formula = layout(first);
    assert_eq!(width(formula), 20.0);
    // The file is closed: also Windows deletes it at once, while its font is in use.
    std::fs::remove_file(&file).unwrap();
    assert!(!file.exists());
    let again = fonts(&file);
    assert_eq!(again, first);
    unsafe { mmlw_fonts_free(again) };

    // What is in use stays, and what is asked for is read again.
    mmlw_fonts_empty_cache();
    assert!(fonts(&file).is_null());
    std::fs::copy(fixture("MathMLVariationTest.ttf"), &file).unwrap();
    let other = fonts(&file);
    assert!(!other.is_null() && other != first);
    let (changed, kept) = (layout(other), layout(first));
    assert_ne!(width(changed), 20.0);
    assert_eq!((width(kept), width(formula)), (20.0, 20.0));
    unsafe {
        for layout in [formula, kept, changed] {
            mml_layout_free(layout);
        }
        mmlw_fonts_free(first);
        mmlw_fonts_free(other);
    }

    // Threads lay out while another empties the cache.
    let is_done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let emptying = scope.spawn(|| {
            let mut times = 0;
            while !is_done.load(Ordering::Relaxed) {
                mmlw_fonts_empty_cache();
                times += 1;
            }
            times
        });
        let threads: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    for _ in 0..100 {
                        let fonts = fonts(&fixture("Ahem.ttf"));
                        let formula = layout(fonts);
                        let width = width(formula);
                        unsafe {
                            mml_layout_free(formula);
                            mmlw_fonts_free(fonts);
                        }
                        assert_eq!(width, 20.0);
                    }
                })
            })
            .collect();
        let results: Vec<_> = threads.into_iter().map(|thread| thread.join()).collect();
        // Before the results are looked at, so that a failure ends the other thread too.
        is_done.store(true, Ordering::Relaxed);
        assert!(results.iter().all(Result::is_ok));
        assert!(emptying.join().unwrap() > 0);
    });
    mmlw_fonts_empty_cache();
    std::fs::remove_dir_all(&directory).unwrap();
}
