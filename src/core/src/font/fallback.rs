//! Faces for the characters a formula's own fonts lack.
//!
//! A [`FontStack`] tries its own faces in order and then asks a [`Fallback`]: `SystemFonts`, with
//! the `system-fonts` feature, asks the operating system through fontique, or a host supplies its
//! own.

#[cfg(feature = "system-fonts")]
use std::collections::HashMap;
use std::sync::Arc;
#[cfg(feature = "system-fonts")]
use std::sync::Mutex;

use super::Face;
#[cfg(feature = "system-fonts")]
use super::{Tag, named::{FaceStyle, is_same_name, plainest, styled}};
#[cfg(feature = "system-fonts")]
use skrifa::string::StringId;

/// A source of faces for characters a stack's own faces lack.
pub trait Fallback: Send + Sync {
    /// A face with a glyph for `character`, or `None` when there is none. It is also asked for the
    /// letters of an Arabic word that a stack's own faces have and cannot join.
    fn face_for(&self, character: char) -> Option<Arc<Face>>;

    /// The installed font that text or an `mglyph` asks for by its whole PostScript, full or family
    /// name, in this order and in upper or lower case. `bold` and `italic` ask for the face of its family with those styles, and
    /// the named face is the answer where the family has none. Never another font in its place.
    fn face_named(&self, _name: &str, _bold: bool, _italic: bool) -> Option<Arc<Face>> {
        None
    }
}

/// The faces text is drawn with, in order of preference, and where to look past them.
#[derive(Clone)]
pub struct FontStack {
    faces: Vec<Arc<Face>>,
    fallback: Option<Arc<dyn Fallback>>,
    /// Asked for each character before `faces`.
    preferred: Option<Arc<Face>>,
}

impl FontStack {
    /// A stack of one face, which also draws characters no face has, as its `.notdef`.
    pub fn new(primary: Arc<Face>) -> Self {
        Self { faces: vec![primary], fallback: None, preferred: None }
    }

    /// Adds a face to try after those already in the stack.
    pub fn with_face(mut self, face: Arc<Face>) -> Self {
        self.faces.push(face);
        self
    }

    /// Asks `fallback` for characters none of the stack's faces have.
    pub fn with_fallback(mut self, fallback: Arc<dyn Fallback>) -> Self {
        self.fallback = Some(fallback);
        self
    }

    /// The stack with `face` for the characters it has, and the same primary face.
    pub(crate) fn preferring(&self, face: Arc<Face>) -> Self {
        Self { preferred: Some(face), ..self.clone() }
    }

    /// The first face, whose MATH table and metrics lay the formula out.
    pub fn primary(&self) -> &Arc<Face> {
        &self.faces[0]
    }

    /// The stack's own faces, in the order they are tried.
    pub fn faces(&self) -> &[Arc<Face>] {
        &self.faces
    }

    /// The first face with a glyph for `character`: the stack's own, then the fallback's, and
    /// the primary face when none has one.
    pub fn face_for(&self, character: char) -> Arc<Face> {
        if let Some(face) = self.preferred.iter().chain(&self.faces).find(|face| face.glyph(character).is_some()) {
            return face.clone();
        }
        self.fallback.as_ref().and_then(|fallback| fallback.face_for(character)).unwrap_or_else(|| self.faces[0].clone())
    }

    /// The first face that has a glyph for `character`, an Arabic letter, and joins it to its
    /// neighbors: the stack's own, then the fallback's, and `None` when there is none.
    pub(crate) fn joining_face_for(&self, character: char) -> Option<Arc<Face>> {
        let joins = |face: &Arc<Face>| face.glyph(character).is_some() && face.joins_arabic();
        let own = self.preferred.iter().chain(&self.faces).find(|face| joins(face)).cloned();
        own.or_else(|| self.fallback.as_ref()?.face_for(character).filter(joins))
    }

    /// The face with this PostScript, full or family name, in upper or lower case: the stack's own,
    /// or the fallback's, which is asked first for a style.
    pub fn face_named(&self, name: &str, bold: bool, italic: bool) -> Option<Arc<Face>> {
        let own = || self.faces.iter().find(|face| face.is_named(name)).cloned();
        let installed = || self.fallback.as_ref().and_then(|fallback| fallback.face_named(name, bold, italic));
        if bold || italic { installed().or_else(own) } else { own().or_else(installed) }
    }
}

/// The most characters whose fallback face is remembered.
#[cfg(feature = "system-fonts")]
const REMEMBERED_CHARACTERS: usize = 4_096;

/// Fallback from the operating system's fonts, through fontique: CoreText's cascade lists on
/// Apple platforms, fontconfig on Linux, DirectWrite on Windows.
#[cfg(feature = "system-fonts")]
pub struct SystemFonts {
    state: Mutex<SystemState>,
}

#[cfg(feature = "system-fonts")]
struct SystemState {
    collection: fontique::Collection,
    sources: fontique::SourceCache,
    families: HashMap<fontique::FamilyId, Option<Arc<Face>>>,
    characters: HashMap<char, Option<Arc<Face>>>,
    /// By name, bold and italic.
    named: HashMap<(String, bool, bool), Option<Arc<Face>>>,
    /// Every installed font by its names, read when the first name is asked for.
    installed: Option<Arc<[Installed]>>,
}

/// An installed font and the names that it can be asked for by, in each language that it has them in.
#[cfg(feature = "system-fonts")]
struct Installed {
    font: fontique::FontInfo,
    postscript: Vec<String>,
    full: Vec<String>,
    /// The name that groups up to four styles, which every font has.
    family: Vec<String>,
    /// The name that groups all the faces, where it is another.
    typographic_family: Vec<String>,
}

/// A face of an installed font: its style, and the variation settings that give it.
#[cfg(feature = "system-fonts")]
type Instance = (FaceStyle, Vec<(Tag, f64)>);

#[cfg(feature = "system-fonts")]
impl Installed {
    fn new(font: &fontique::FontInfo) -> Option<Self> {
        let bytes = font.load(None)?;
        let names = |id| super::face::names(bytes.as_ref(), font.index(), id);
        Some(Self {
            font: font.clone(),
            postscript: names(StringId::POSTSCRIPT_NAME),
            full: names(StringId::FULL_NAME),
            family: names(StringId::FAMILY_NAME),
            typographic_family: names(StringId::TYPOGRAPHIC_FAMILY_NAME),
        })
    }

    /// The family that its other styles are looked for in.
    fn families(&self) -> &[String] {
        if self.typographic_family.is_empty() { &self.family } else { &self.typographic_family }
    }

    fn axis(&self, tag: &[u8; 4]) -> Option<&fontique::AxisInfo> {
        self.font.axes().iter().find(|axis| axis.tag.to_be_bytes() == *tag)
    }

    /// The font as it is without variation settings.
    fn default_instance(&self) -> Instance {
        let default = |tag, value: f32| f64::from(self.axis(tag).map_or(value, |axis| axis.default));
        let is_italic = self.font.style() != fontique::FontStyle::Normal;
        (FaceStyle { weight: default(b"wght", self.font.weight().value()), width: default(b"wdth", self.font.width().percentage()), is_italic }, Vec::new())
    }

    /// The font as near to a weight and a width as its axes go, and made to slant by an axis if `is_slanted`.
    /// `None` where it slants without one, or cannot.
    fn instance(&self, weight: f64, width: f64, is_slanted: bool) -> Option<Instance> {
        let (mut style, mut settings) = self.default_instance();
        for (tag, value, wanted) in [(b"wght", &mut style.weight, weight), (b"wdth", &mut style.width, width)] {
            if let Some(axis) = self.axis(tag) {
                *value = wanted.max(axis.min.into()).min(axis.max.into());
                settings.push((Tag::new(tag), *value));
            }
        }
        if is_slanted {
            let italic = self.axis(b"ital").filter(|axis| axis.max >= 1.0).map(|_| (Tag::new(b"ital"), 1.0));
            // Its angles are counterclockwise.
            let slanted = || self.axis(b"slnt").filter(|axis| axis.min < 0.0).map(|axis| (Tag::new(b"slnt"), f64::from(axis.min.max(-14.0))));
            settings.push(italic.or_else(slanted).filter(|_| !style.is_italic)?);
            style.is_italic = true;
        }
        Some((style, settings))
    }
}

/// The most names whose face is remembered.
#[cfg(feature = "system-fonts")]
const REMEMBERED_NAMES: usize = 128;

/// Math fonts that systems come with or that people install, for characters other fonts lack.
#[cfg(feature = "system-fonts")]
const MATH_FAMILIES: [&str; 6] = ["STIX Two Math", "Cambria Math", "Latin Modern Math", "Noto Sans Math", "Katib Math", "DejaVu Math TeX Gyre"];

#[cfg(feature = "system-fonts")]
impl SystemFonts {
    /// A fallback over the system's fonts. It remembers the faces it has found, so stacks that
    /// share one find each face once.
    pub fn new() -> Self {
        let collection = fontique::Collection::new(fontique::CollectionOptions { shared: false, system_fonts: true });
        let sources = fontique::SourceCache::new(Default::default());
        Self {
            state: Mutex::new(SystemState { collection, sources, families: HashMap::new(), characters: HashMap::new(), named: HashMap::new(), installed: None }),
        }
    }
}

#[cfg(feature = "system-fonts")]
impl Default for SystemFonts {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "system-fonts")]
impl SystemState {
    /// The default face of a family, loaded once.
    fn family_face(&mut self, id: fontique::FamilyId) -> Option<Arc<Face>> {
        if let Some(known) = self.families.get(&id) {
            return known.clone();
        }
        let face = self.collection.family(id).and_then(|family| {
            let font = family.default_font()?.clone();
            let blob = font.load(Some(&mut self.sources))?;
            Face::from_bytes(Arc::new(blob), font.index(), &[]).ok().map(Arc::new)
        });
        self.families.insert(id, face.clone());
        face
    }

    /// Every installed font. fontique knows them by their families' names alone, so each is opened for the others.
    fn installed(&mut self) -> Arc<[Installed]> {
        if let Some(known) = &self.installed {
            return known.clone();
        }
        let families: Vec<_> = self.collection.family_ids().collect();
        let mut fonts: Vec<_> = families
            .into_iter()
            .filter_map(|id| self.collection.family(id))
            .flat_map(|family| family.fonts().iter().filter_map(Installed::new).collect::<Vec<_>>())
            .collect();
        // Of two that are alike the first is taken, so that they have to be in the same order each time.
        fonts.sort_by(|a, b| a.postscript.cmp(&b.postscript));
        let fonts: Arc<[Installed]> = fonts.into();
        self.installed = Some(fonts.clone());
        fonts
    }

    /// The font of this name, by the rule that the C interface's `MMLFallback` has in full.
    fn named_face(&mut self, name: &str, bold: bool, italic: bool) -> Option<Arc<Face>> {
        let fonts = self.installed();
        let is_in = |names: &[String]| names.iter().any(|known| is_same_name(known, name));
        let with = |names: fn(&Installed) -> &[String]| -> Vec<_> { fonts.iter().filter(|font| is_in(names(font))).map(|font| (font, font.default_instance())).collect() };
        let mut found = with(|font| &font.postscript);
        if found.is_empty() {
            found = with(|font| &font.full);
        }
        if found.is_empty() {
            let family = fonts.iter().filter(|font| is_in(&font.family) || is_in(&font.typographic_family));
            found = family.filter_map(|font| Some((font, font.instance(400.0, 100.0, false)?))).collect();
        }
        let styles = |faces: &[(&Installed, Instance)]| -> Vec<_> { faces.iter().map(|(_, (style, _))| *style).collect() };
        let named = found.swap_remove(plainest(&styles(&found))?);
        let style = named.1.0;
        let weight = if bold { 700.0 } else { style.weight };
        let mut family: Vec<_> = fonts
            .iter()
            .filter(|font| font.families().iter().any(|family| named.0.families().contains(family)))
            .flat_map(|font| [false, true].into_iter().filter_map(move |is_slanted| Some((font, font.instance(weight, style.width, is_slanted)?))))
            .collect();
        let (font, (_, settings)) = match styled(&styles(&family), style, bold, italic) {
            Some(index) => family.swap_remove(index),
            None => named,
        };
        let blob = font.font.load(Some(&mut self.sources))?;
        Face::from_bytes(Arc::new(blob), font.font.index(), &settings).ok().map(Arc::new)
    }

    fn find(&mut self, character: char) -> Option<Arc<Face>> {
        let tag = harfrust::unicode::script(character as u32).tag().to_be_bytes();
        let key = fontique::FallbackKey::new(fontique::Script::from_bytes(tag), None);
        let mut candidates: Vec<fontique::FamilyId> = self.collection.fallback_families(key).collect();
        for generic in [fontique::GenericFamily::SystemUi, fontique::GenericFamily::SansSerif] {
            candidates.extend(self.collection.generic_families(generic));
        }
        // No script's fonts have the mathematical alphabets and the rarer operators.
        candidates.extend(MATH_FAMILIES.iter().filter_map(|name| self.collection.family_by_name(name)).map(|family| family.id()));
        candidates.extend(self.collection.generic_families(fontique::GenericFamily::Emoji));
        candidates.into_iter().find_map(|id| self.family_face(id).filter(|face| face.glyph(character).is_some()))
    }
}

#[cfg(feature = "system-fonts")]
impl Fallback for SystemFonts {
    fn face_for(&self, character: char) -> Option<Arc<Face>> {
        let mut state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(known) = state.characters.get(&character) {
            return known.clone();
        }
        let face = state.find(character);
        if state.characters.len() >= REMEMBERED_CHARACTERS {
            state.characters.clear();
        }
        state.characters.insert(character, face.clone());
        face
    }

    fn face_named(&self, name: &str, bold: bool, italic: bool) -> Option<Arc<Face>> {
        let mut state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let key = (name.to_string(), bold, italic);
        if let Some(known) = state.named.get(&key) {
            return known.clone();
        }
        let face = state.named_face(name, bold, italic);
        if state.named.len() >= REMEMBERED_NAMES {
            state.named.clear();
        }
        state.named.insert(key, face.clone());
        face
    }
}
