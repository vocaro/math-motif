//! Faults made on purpose, one for each kind that a run must fail for. scripts/fuzz.py gives this target
//! each of them before it fuzzes, and stops if one passes.
#![no_main]

use std::hint::black_box;
use std::time::Duration;

use libfuzzer_sys::fuzz_target;
use math_motif_fuzz::{MEMORY, TIME, cpu_time, within_budget};

fuzz_target!(|data: &[u8]| {
    within_budget(|| match data {
        b"crash" => panic!("a crash made on purpose"),
        b"hang" => loop { std::thread::sleep(Duration::from_millis(10)) },
        b"time" => {
            let start = cpu_time();
            while cpu_time() - start < TIME * 11 / 10 { black_box(0); }
        }
        // In pieces that are each within the budget. Only what is held at once counts.
        b"memory" => { black_box((0..5).map(|_| Vec::<u8>::with_capacity(MEMORY / 4)).collect::<Vec<_>>()); }
        b"memory-given-back" => { for _ in 0..5 { black_box(Vec::<u8>::with_capacity(MEMORY / 2)); } }
        b"address" => {
            let bytes = black_box(vec![0u8; 16]);
            // SAFETY: none. AddressSanitizer must report it.
            black_box(unsafe { bytes.as_ptr().add(16).read_volatile() });
        }
        _ => {}
    });
});
