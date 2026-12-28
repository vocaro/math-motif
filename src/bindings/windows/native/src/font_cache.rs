//! The fonts that the C++ and C# packages lay out with, and the one cache of them that a process has. It is
//! here and not in the packages so that they share it, and it is the same on every system: what a font is made
//! of is in `fonts.rs`, or in `file_fonts.rs` where there is no DirectWrite.

use std::sync::{Arc, Mutex, MutexGuard};

use math_motif_c::common::MMLString;
use math_motif_c::font::{MMLFonts, MMLVariation, mml_fonts_free};
use math_motif_c::guard;
use math_motif_c::limits::MML_LIMIT_VARIATIONS;

use crate::fonts;

/// The fonts a formula is laid out and drawn with: a math font, and the fonts DirectWrite falls back
/// to for characters it lacks. Keep it for as long as a layout made with it is drawn.
pub struct MMLWFonts {
    pub(crate) fonts: *mut MMLFonts,
    #[cfg(target_os = "windows")]
    pub(crate) source: Arc<fonts::Source>,
}

unsafe impl Send for MMLWFonts {}
unsafe impl Sync for MMLWFonts {}

impl Drop for MMLWFonts {
    fn drop(&mut self) {
        unsafe { mml_fonts_free(self.fonts) }
    }
}

/// The most fonts that are kept for the next layout.
const CAPACITY: usize = 16;

/// Which math font it is.
#[derive(Clone, Debug, PartialEq)]
enum Name {
    /// The installed font with this PostScript name, or the default for one that is not installed.
    Installed(String),
    /// The face at `index` of a file.
    File { path: String, index: u32 },
}

/// What tells one math font from another, so that equal ones are read once.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    name: Name,
    /// Each axis and the bits of its value.
    variations: Vec<(u32, u64)>,
}

impl Key {
    /// The settings are the same in any order, zero is so with either sign, and one that is not a finite
    /// number, which would be equal to nothing, is left out.
    fn new(name: Name, variations: &[MMLVariation]) -> Key {
        let finite = variations.iter().filter(|axis| axis.value.is_finite());
        // To add zero makes a negative one positive.
        let mut variations: Vec<_> = finite.take(MML_LIMIT_VARIATIONS).map(|axis| (axis.tag, (axis.value + 0.0).to_bits())).collect();
        variations.sort_by_key(|&(tag, _)| tag);
        Key { name, variations }
    }

    fn variations(&self) -> Vec<MMLVariation> {
        self.variations.iter().map(|&(tag, value)| MMLVariation { tag, value: f64::from_bits(value) }).collect()
    }

    /// Reads the font. `None` when there is none, or the core cannot read it.
    fn read(&self) -> Option<MMLWFonts> {
        match &self.name {
            Name::Installed(name) => fonts::installed_fonts(name, &self.variations()),
            Name::File { path, index } => fonts::file_fonts(path, *index, &self.variations()),
        }
    }
}

struct Cache<Value> {
    /// The one that was used last is at the end.
    entries: Vec<(Key, Value)>,
    /// How many times it was emptied.
    emptied: u64,
}

impl<Value: Clone> Cache<Value> {
    const fn new() -> Self {
        Cache { entries: Vec::new(), emptied: 0 }
    }

    fn get(&mut self, key: &Key) -> Option<Value> {
        let index = self.entries.iter().rposition(|entry| entry.0 == *key)?;
        self.entries[index..].rotate_left(1);
        self.entries.last().map(|entry| entry.1.clone())
    }

    /// Adds what the cache does not have, and returns what goes for it: the value not used for the longest.
    fn add(&mut self, key: Key, value: Value) -> Option<Value> {
        let oldest = (self.entries.len() >= CAPACITY).then(|| self.entries.remove(0).1);
        self.entries.push((key, value));
        oldest
    }

    fn empty(&mut self) -> Vec<(Key, Value)> {
        self.emptied += 1;
        std::mem::take(&mut self.entries)
    }
}

static CACHE: Mutex<Cache<Arc<MMLWFonts>>> = Mutex::new(Cache::new());

fn lock<Value>(cache: &Mutex<Cache<Value>>) -> MutexGuard<'_, Cache<Value>> {
    cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What `cache` has for `key`, or what `read` makes, which the cache then keeps. `read` runs without the lock,
/// so that a font that takes long to read holds up no other, and so does the end of what the cache lets go.
fn cached<Value: Clone>(cache: &Mutex<Cache<Value>>, key: Key, read: impl FnOnce(&Key) -> Option<Value>) -> Option<Value> {
    let emptied = {
        let mut cache = lock(cache);
        if let Some(known) = cache.get(&key) {
            return Some(known);
        }
        cache.emptied
    };
    let made = read(&key)?;
    let mut cache = lock(cache);
    // What was read before the cache was emptied is not for a layout after it.
    if cache.emptied != emptied {
        return Some(made);
    }
    // Another thread may have been first.
    if let Some(known) = cache.get(&key) {
        return Some(known);
    }
    let oldest = cache.add(key, made.clone());
    drop(cache);
    drop(oldest);
    Some(made)
}

/// A reference to the fonts for C to own, or NULL for none.
fn lend(key: Key) -> *mut MMLWFonts {
    cached(&CACHE, key, |key| key.read().map(Arc::new)).map_or(std::ptr::null_mut(), |fonts| Arc::into_raw(fonts).cast_mut())
}

/// # Safety
/// `text` must have `length` bytes, and `variations` `variation_count` settings.
unsafe fn arguments<'a>(text: MMLString, variations: *const MMLVariation, variation_count: usize) -> (String, &'a [MMLVariation]) {
    let bytes = if text.data.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(text.data.cast::<u8>(), text.length) } };
    let variations = if variations.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(variations, variation_count) } };
    (String::from_utf8_lossy(bytes).into_owned(), variations)
}

/// Fonts whose math font is the installed font with this PostScript name, with these variation settings
/// if it has the axes. Without a name, or a font of that name, it is the first that is installed of
/// STIX Two Math, Latin Modern Math and Cambria Math, which Windows comes with, and without those a
/// serif. NULL only where DirectWrite gives no font at all, and on a system without DirectWrite.
///
/// The library keeps the 16 fonts that were used last, for the whole process, and gives them again for the
/// same name and settings. Free each result with `mmlw_fonts_free`, also one that was given before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mmlw_fonts_new(name: MMLString, variations: *const MMLVariation, variation_count: usize) -> *mut MMLWFonts {
    guard!(std::ptr::null_mut(), {
        let (name, variations) = unsafe { arguments(name, variations, variation_count) };
        lend(Key::new(Name::Installed(name), variations))
    })
}

/// Fonts whose math font is the face at `index` of the font file at `path`, which need not be
/// installed. NULL when it is no font file. The library keeps them as it does those of `mmlw_fonts_new`.
///
/// The file is read into memory and closed. While the library keeps the fonts, it does not look at the file
/// again: after the file has changed, call `mmlw_fonts_empty_cache`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mmlw_fonts_new_from_file(path: MMLString, index: u32, variations: *const MMLVariation, variation_count: usize) -> *mut MMLWFonts {
    guard!(std::ptr::null_mut(), {
        let (path, variations) = unsafe { arguments(path, variations, variation_count) };
        lend(Key::new(Name::File { path, index }, variations))
    })
}

/// Gives back one result of `mmlw_fonts_new` or `mmlw_fonts_new_from_file`. The fonts go with the last of
/// them, once the library does not keep them either.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mmlw_fonts_free(fonts: *mut MMLWFonts) {
    guard!((), {
        if !fonts.is_null() {
            drop(unsafe { Arc::from_raw(fonts) });
        }
    })
}

/// Lets go of the fonts that the library keeps for the next layout, with the fonts they fell back to.
/// Fonts that are not freed yet can still be used, and go when they are. What is asked for after this is
/// found and read again. Another thread may lay out meanwhile.
#[unsafe(no_mangle)]
pub extern "C" fn mmlw_fonts_empty_cache() {
    guard!((), {
        let kept = lock(&CACHE).empty();
        // Without the lock, since the end of a font may take a while.
        drop(kept);
    })
}

/// The fonts as `mml_layout_new` takes them. They belong to `fonts`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mmlw_fonts_core(fonts: *const MMLWFonts) -> *const MMLFonts {
    guard!(std::ptr::null(), unsafe { fonts.as_ref() }.map_or(std::ptr::null(), |fonts| fonts.fonts.cast_const()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEIGHT: u32 = u32::from_be_bytes(*b"wght");
    const WIDTH: u32 = u32::from_be_bytes(*b"wdth");

    fn key(name: &str, variations: &[(u32, f64)]) -> Key {
        let variations: Vec<_> = variations.iter().map(|&(tag, value)| MMLVariation { tag, value }).collect();
        Key::new(Name::Installed(name.to_string()), &variations)
    }

    #[test]
    fn equal_settings_have_equal_keys() {
        assert_eq!(key("a", &[(WEIGHT, 400.0), (WIDTH, 0.0)]), key("a", &[(WIDTH, -0.0), (WEIGHT, 400.0)]));
        assert_eq!(key("a", &[(WEIGHT, f64::NAN), (WIDTH, f64::INFINITY)]), key("a", &[]));
        assert_ne!(key("a", &[(WEIGHT, 400.0)]), key("a", &[(WEIGHT, 401.0)]));
        assert_ne!(key("a", &[]), key("b", &[]));
        let file = |path: &str, index| Key::new(Name::File { path: path.to_string(), index }, &[]);
        assert_ne!(file("a", 0), file("a", 1));
        assert_ne!(file("a", 0), key("a", &[]));
        // Those past the most that a face has are the ones that it would leave out too.
        let many: Vec<_> = (0..MML_LIMIT_VARIATIONS as u32 + 5).rev().map(|tag| (tag, 1.0)).collect();
        assert_eq!(key("a", &many), key("a", &many[..MML_LIMIT_VARIATIONS]));
        assert_eq!(key("a", &many).variations().len(), MML_LIMIT_VARIATIONS);
    }

    #[test]
    fn the_value_not_used_for_the_longest_goes_first() {
        let cache = Mutex::new(Cache::new());
        let weight = |weight: usize| key("a", &[(WEIGHT, weight as f64)]);
        let mut reads = Vec::new();
        let mut get = |number: usize| {
            assert_eq!(cached(&cache, weight(number), |_| { reads.push(number); Some(number) }), Some(number));
        };
        (0..CAPACITY).for_each(&mut get);
        // The first is used again, so the second goes for a new one, and the first is still there.
        for number in [0, CAPACITY, 0, 2, 1] {
            get(number);
        }
        assert_eq!(reads, (0..=CAPACITY).chain([1]).collect::<Vec<_>>());
        assert_eq!(lock(&cache).entries.len(), CAPACITY);
        // An animated axis leaves the rest that is in use alone.
        reads.clear();
        for step in 100..200 {
            for number in [0, step] {
                cached(&cache, weight(number), |_| { reads.push(number); Some(number) });
            }
        }
        assert_eq!(reads, (100..200).collect::<Vec<_>>());
    }

    #[test]
    fn what_cannot_be_read_is_not_kept() {
        let cache: Mutex<Cache<u8>> = Mutex::new(Cache::new());
        assert_eq!(cached(&cache, key("a", &[]), |_| None), None);
        assert_eq!(cached(&cache, key("a", &[]), |_| Some(1)), Some(1));
    }

    #[test]
    fn what_was_read_before_the_cache_was_emptied_is_not_kept() {
        let cache = Mutex::new(Cache::new());
        let old = cached(&cache, key("a", &[]), |_| {
            // As another thread does it while this one reads.
            lock(&cache).empty();
            Some("old")
        });
        assert_eq!(old, Some("old"));
        assert_eq!(cached(&cache, key("a", &[]), |_| Some("new")), Some("new"));
        // And of two that read at once, the first is the one that is kept.
        lock(&cache).empty();
        let second = cached(&cache, key("a", &[]), |_| {
            assert_eq!(cached(&cache, key("a", &[]), |_| Some("first")), Some("first"));
            Some("second")
        });
        assert_eq!(second, Some("first"));
    }

    #[test]
    fn a_value_goes_with_the_cache_and_its_last_user() {
        let cache = Mutex::new(Cache::new());
        let used = cached(&cache, key("a", &[]), |_| Some(Arc::new(1))).unwrap();
        let unused = Arc::downgrade(&cached(&cache, key("b", &[]), |_| Some(Arc::new(2))).unwrap());
        assert_eq!((Arc::strong_count(&used), unused.strong_count()), (2, 1));
        lock(&cache).empty();
        assert_eq!((Arc::strong_count(&used), unused.strong_count()), (1, 0));
    }
}
