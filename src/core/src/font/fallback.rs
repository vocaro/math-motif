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

/// A source of faces for characters a stack's own faces lack.
pub trait Fallback: Send + Sync {
    /// A face with a glyph for `character`, or `None` when there is none. It is also asked for the
    /// letters of an Arabic word that a stack's own faces have and cannot join.
    fn face_for(&self, character: char) -> Option<Arc<Face>>;

    /// The installed font with this whole name, in upper or lower case, in the style asked for where it has one: what an
    /// `font-family` and a `fontfamily` draw text with, and an `mglyph`'s `fontfamily` and `index` a
    /// glyph of. Never another font in its place.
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
            state: Mutex::new(SystemState { collection, sources, families: HashMap::new(), characters: HashMap::new(), named: HashMap::new() }),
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

    /// A family's face in a style, by the family's name in upper or lower case: fontique knows fonts by
    /// no other.
    fn named_face(&mut self, name: &str, bold: bool, italic: bool) -> Option<Arc<Face>> {
        let family = self.collection.family_by_name(name).filter(|family| family.name().to_lowercase() == name.to_lowercase())?;
        let weight = if bold { fontique::FontWeight::BOLD } else { fontique::FontWeight::NORMAL };
        let style = if italic { fontique::FontStyle::Italic } else { fontique::FontStyle::Normal };
        let width = fontique::FontWidth::NORMAL;
        let font = family.match_font(width, style, weight, false)?;
        let blob = font.load(Some(&mut self.sources))?;
        let synthesis = font.synthesis(width, style, weight);
        let variations: Vec<_> = synthesis.variation_settings().iter().map(|&(tag, value)| (super::Tag::new(&tag.into_bytes()), f64::from(value))).collect();
        Face::from_bytes(Arc::new(blob), font.index(), &variations).ok().map(Arc::new)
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
