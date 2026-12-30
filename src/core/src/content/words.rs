//! The words supplied by Content MathML, in the language of the formula or of its reading.

use std::collections::HashMap;

use crate::mathml::Node;
use crate::speech::base_language;

use super::Language;

/// Bytes of a language tag that are read. One that is longer has no words. RFC 5646 (4.4.1) finds 35 enough.
const TAG_LENGTH: usize = 256;

/// The two labels of a case and the names of operators written as words.
#[derive(PartialEq, Eq, Debug)]
pub(super) struct Words {
    pub condition: &'static str,
    pub otherwise: &'static str,
    pub truth: &'static str,
    pub falsehood: &'static str,
    pub domain: &'static str,
    pub codomain: &'static str,
    pub image: &'static str,
    pub median: &'static str,
    pub mode: &'static str,
    /// The abbreviations as drawn and as read.
    pub gcd: (&'static str, &'static str),
    pub lcm: (&'static str, &'static str),
}

static ENGLISH: Words = Words {
    condition: "if", otherwise: "otherwise", truth: "true", falsehood: "false",
    domain: "domain", codomain: "codomain", image: "image", median: "median", mode: "mode",
    gcd: ("gcd", "greatest common divisor"), lcm: ("lcm", "least common multiple"),
};
static FRENCH: Words = Words {
    condition: "si", otherwise: "sinon", truth: "vrai", falsehood: "faux",
    domain: "domaine", codomain: "codomaine", image: "image", median: "médiane", mode: "mode",
    gcd: ("PGCD", "plus grand commun diviseur"), lcm: ("PPCM", "plus petit commun multiple"),
};
static GERMAN: Words = Words {
    condition: "falls", otherwise: "sonst", truth: "wahr", falsehood: "falsch",
    domain: "Definitionsbereich", codomain: "Zielmenge", image: "Bild", median: "Median", mode: "Modalwert",
    gcd: ("ggT", "größter gemeinsamer Teiler"), lcm: ("kgV", "kleinstes gemeinsames Vielfaches"),
};
static SPANISH: Words = Words {
    condition: "si", otherwise: "en caso contrario", truth: "verdadero", falsehood: "falso",
    domain: "dominio", codomain: "codominio", image: "imagen", median: "mediana", mode: "moda",
    gcd: ("mcd", "máximo común divisor"), lcm: ("mcm", "mínimo común múltiplo"),
};
static ITALIAN: Words = Words {
    condition: "se", otherwise: "altrimenti", truth: "vero", falsehood: "falso",
    domain: "dominio", codomain: "codominio", image: "immagine", median: "mediana", mode: "moda",
    gcd: ("MCD", "massimo comune divisore"), lcm: ("mcm", "minimo comune multiplo"),
};

impl Words {
    /// The words for `tag`, whose region, script and variant make no difference. `None` for a language
    /// without words, and for a malformed tag.
    fn of(tag: &str) -> Option<&'static Words> {
        if tag.len() > TAG_LENGTH {
            return None;
        }
        Some(match base_language(tag)?.as_str() {
            "en" => &ENGLISH,
            "fr" => &FRENCH,
            "de" => &GERMAN,
            "es" => &SPANISH,
            "it" => &ITALIAN,
            _ => return None,
        })
    }
}

/// The language at each element that contributes words.
pub(super) struct Vocabulary {
    /// The words where the markup gives no language.
    default: &'static Words,
    /// Only elements with other words need an entry.
    others: HashMap<*const Node, &'static Words>,
}

impl Vocabulary {
    pub fn new(root: &Node, language: Language) -> Self {
        let (tag, is_read) = match language {
            Language::Drawn(tag) => (tag, true),
            Language::Spoken(tag) => (Some(tag), false),
        };
        let default = tag.and_then(Words::of).unwrap_or(&ENGLISH);
        let mut others = HashMap::new();
        let mut pending = if is_read { vec![(root, default)] } else { Vec::new() };
        while let Some((node, around)) = pending.pop() {
            // The parser gives `xml:lang` the name `lang`. An empty one takes back what is around it (XML 1.0, 2.12).
            let own = node.attributes.get("xml:lang").or_else(|| node.attributes.get("lang"));
            let words = own.map_or(around, |tag| Words::of(tag).unwrap_or(default));
            if !std::ptr::eq(words, default) && super::is_content(&node.name) {
                others.insert(std::ptr::from_ref(node), words);
            }
            pending.extend(node.children.iter().map(|child| (child, words)));
        }
        Vocabulary { default, others }
    }

    /// The words of `node`, a Content MathML element.
    pub fn words(&self, node: &Node) -> &'static Words {
        self.others.get(&std::ptr::from_ref(node)).copied().unwrap_or(self.default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::Catalog;

    #[test]
    fn every_language_of_speech_has_words() {
        for tag in Catalog::standard().languages() {
            assert!(Words::of(tag).is_some(), "{tag}");
        }
    }

    #[test]
    fn a_tag_is_matched_as_speech_matches_it() {
        for (tags, words) in [
            (["en", "EN-gb", "en-AU", "eng"], &ENGLISH),
            (["fr", "fr-CA", "FR_ca", "fra-Latn-CA"], &FRENCH),
            (["de", "de-1996", "de_CH@collation=phonebook", "de-u-co-phonebk"], &GERMAN),
            (["es", "es-419", "ES-mx", "spa"], &SPANISH),
            (["it", "it-CH", "ita", "it-x-private"], &ITALIAN),
        ] {
            for tag in tags {
                assert_eq!(Words::of(tag), Some(words), "{tag}");
            }
        }
        for tag in ["", "nl", "f", "french", "fr--CA", "fr CA", " fr", "-", "\u{E9}", "fr-CA-CA"] {
            assert_eq!(Words::of(tag), None, "{tag:?}");
        }
    }

    #[test]
    fn a_long_tag_is_not_read() {
        let tag = |length: usize| format!("fr-x-{}", "a".repeat(length - 5));
        assert_eq!(Words::of(&tag(TAG_LENGTH)), Some(&FRENCH));
        assert_eq!(Words::of(&tag(TAG_LENGTH + 1)), None);
    }
}
