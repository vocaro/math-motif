//! Which vocabulary reads a formula for a locale.

use std::sync::{Arc, LazyLock};

use crate::grapheme::graphemes;

use super::{English, French, German, Italian, Spanish, Vocabulary};

/// The vocabularies a reading may choose from: a host's, then the built-in ones. The first complete
/// one for a tag wins. A catalog belongs to the calls it is given to; nothing is registered for the
/// process.
#[derive(Clone)]
pub struct Catalog {
    entries: Vec<(String, Arc<dyn Vocabulary>)>,
}

impl Catalog {
    /// Vocabularies with a malformed tag, a name missing or an empty name among their
    /// [`Vocabulary::ordinals`] are left out, so selection falls back before the tree is read. A tag has
    /// a language, and may have a script, a region and BCP 47 variants.
    pub fn new(vocabularies: impl IntoIterator<Item = Arc<dyn Vocabulary>>) -> Self {
        let built_in: [Arc<dyn Vocabulary>; 6] =
            [Arc::new(English::General), Arc::new(French), Arc::new(German), Arc::new(Spanish), Arc::new(Italian), Arc::new(English::UnitedKingdom)];
        let mut entries: Vec<(String, Arc<dyn Vocabulary>)> = Vec::new();
        for words in vocabularies.into_iter().chain(built_in) {
            let Some(tag) = canonical(words.language()) else { continue };
            if entries.iter().all(|(known, _)| *known != tag) && is_complete(words.as_ref()) {
                entries.push((tag, words));
            }
        }
        Catalog { entries }
    }

    /// The built-in vocabularies.
    pub fn standard() -> &'static Catalog {
        static STANDARD: LazyLock<Catalog> = LazyLock::new(|| Catalog::new([]));
        &STANDARD
    }

    /// The tags to choose from, in the order they are tried.
    pub fn languages(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(tag, _)| tag.as_str())
    }

    /// An exact canonical tag, without language or English fallback.
    pub fn exact(&self, tag: &str) -> Option<&dyn Vocabulary> {
        let tag = canonical(tag)?;
        self.entries.iter().find(|(known, _)| *known == tag).map(|(_, words)| words.as_ref())
    }

    /// The vocabulary for exactly `locale`, else for its language alone, else English. No other
    /// region is guessed. `locale` is a BCP 47 tag or a POSIX or ICU identifier, whose extensions
    /// and keywords say nothing about words and are ignored.
    pub(super) fn vocabulary(&self, locale: &str) -> (&str, &dyn Vocabulary) {
        let find = |tag: &str| self.entries.iter().find(|(known, _)| known == tag);
        let found = canonical(without_extensions(locale)).and_then(|tag| find(&tag).or_else(|| find(tag.split('-').next()?)));
        found.map_or(("en", &English::General), |(tag, words)| (tag, words.as_ref()))
    }
}

/// The language alone of `locale`, a tag that is read as [`Catalog::vocabulary`] reads it, `None` for a malformed one.
pub(crate) fn base_language(locale: &str) -> Option<String> {
    let mut tag = canonical(without_extensions(locale))?;
    tag.truncate(tag.find('-').unwrap_or(tag.len()));
    Some(tag)
}

/// Whether nothing that `words` must name is empty: its further symbols and accents may be. An index of a root may have no ordinal, and is then said
/// itself. One whose ordinal is empty would be said by nothing, and the root would lose it.
fn is_complete(words: &dyn Vocabulary) -> bool {
    words.symbols().is_complete()
        && words.accents().is_complete()
        && words.spatial().is_complete()
        && [words.end_stack(), words.line(), words.blank(), words.end_long_division()].iter().all(|name| !name.is_empty())
        && words.ordinals().iter().all(|(_, name)| !name.is_empty())
}

/// `locale` up to its first single-character subtag or its ICU keywords.
fn without_extensions(locale: &str) -> &str {
    let locale = locale.split('@').next().unwrap_or_default();
    let mut start = 0;
    for (index, part) in locale.split(['-', '_']).enumerate() {
        if index > 0 && graphemes(part).count() == 1 {
            return &locale[..start - 1];
        }
        start += part.len() + 1;
    }
    locale
}

/// A tag's subtags in their usual case, with a two-letter language where there is one, `None` for a
/// malformed tag. Likely scripts and regions are not added: `en` does not become a region's.
fn canonical(tag: &str) -> Option<String> {
    let letters = |part: &str| part.bytes().all(|byte| byte.is_ascii_alphabetic());
    let mut parts = tag.split(['-', '_']).peekable();
    let language = parts.next().filter(|part| (2..=8).contains(&part.len()) && letters(part))?.to_ascii_lowercase();
    let mut result = vec![two_letters(&language).map_or(language.clone(), str::to_string)];
    if let Some(script) = parts.next_if(|part| part.len() == 4 && letters(part)) {
        result.push(script[..1].to_ascii_uppercase() + &script[1..].to_ascii_lowercase());
    }
    let is_region = |part: &&str| part.len() == 2 && letters(part) || part.len() == 3 && part.bytes().all(|byte| byte.is_ascii_digit());
    if let Some(region) = parts.next_if(is_region) {
        result.push(region.to_ascii_uppercase());
    }
    let variants = result.len();
    for part in parts {
        let variant = part.to_ascii_lowercase();
        let is_variant = part.bytes().all(|byte| byte.is_ascii_alphanumeric())
            && ((5..=8).contains(&part.len()) || part.len() == 4 && part.as_bytes()[0].is_ascii_digit());
        if !is_variant || result[variants..].contains(&variant) {
            return None;
        }
        result.push(variant);
    }
    Some(result.join("-"))
}

/// ISO 639-1's code for a language with one, by its ISO 639-2 code, as Foundation has them.
fn two_letters(language: &str) -> Option<&'static str> {
    LANGUAGES.split_ascii_whitespace().find_map(|pair| pair.strip_prefix(language)?.strip_prefix('>'))
}

const LANGUAGES: &str = "\
aar>aa abk>ab afr>af aka>ak amh>am ara>ar arg>an asm>as ava>av ave>ae aym>ay aze>az bak>ba bam>bm bel>be ben>bn \
bis>bi bod>bo bos>bs bre>br bul>bg cat>ca ces>cs cha>ch che>ce chu>cu chv>cv cor>kw cos>co cre>cr cym>cy dan>da \
deu>de div>dv dzo>dz ell>el eng>en epo>eo est>et eus>eu ewe>ee fao>fo fas>fa fij>fj fin>fi fra>fr fry>fy ful>ff \
gla>gd gle>ga glg>gl glv>gv grn>gn guj>gu hat>ht hau>ha heb>he her>hz hin>hi hmo>ho hrv>hr hun>hu hye>hy ibo>ig \
ido>io iii>ii iku>iu ile>ie ina>ia ind>id ipk>ik isl>is ita>it jav>jv jaw>jw jpn>ja kal>kl kan>kn kas>ks kat>ka \
kau>kr kaz>kk khm>km kik>ki kin>rw kir>ky kom>kv kon>kg kor>ko kua>kj kur>ku lao>lo lat>la lav>lv lim>li lin>ln \
lit>lt ltz>lb lub>lu lug>lg mah>mh mal>ml mar>mr mkd>mk mlg>mg mlt>mt mol>mo mon>mn mri>mi msa>ms mya>my nau>na \
nav>nv nbl>nr nde>nd ndo>ng nep>ne nld>nl nno>nn nob>nb nor>no nya>ny oci>oc oji>oj ori>or orm>om oss>os pan>pa \
pli>pi pol>pl por>pt pus>ps que>qu roh>rm ron>ro run>rn rus>ru sag>sg san>sa sin>si slk>sk slv>sl sme>se smo>sm \
sna>sn snd>sd som>so sot>st spa>es sqi>sq srd>sc srp>sr ssw>ss sun>su swa>sw swe>sv tah>ty tam>ta tat>tt tel>te \
tgk>tg tgl>tl tha>th tir>ti ton>to tsn>tn tso>ts tuk>tk tur>tr twi>tw uig>ug ukr>uk urd>ur uzb>uz ven>ve vie>vi \
vol>vo wln>wa wol>wo xho>xh yid>yi yor>yo zha>za zho>zh zul>zu";
