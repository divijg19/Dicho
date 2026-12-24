//! Rule-based Spanish word analysis: syllables, stress and written accents.

use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stress {
    Aguda,
    Llana,
    Esdrujula,
    Sobreesdrujula,
    Monosyllable,
}

impl Stress {
    pub fn name(self) -> &'static str {
        match self {
            Self::Aguda => "aguda",
            Self::Llana => "llana",
            Self::Esdrujula => "esdrújula",
            Self::Sobreesdrujula => "sobreesdrújula",
            Self::Monosyllable => "monosyllable",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Word {
    /// The word as written, without surrounding punctuation.
    pub text: String,
    pub syllables: Vec<String>,
    /// Syllables joined again, with the stressed one in capitals.
    pub marked: String,
    pub stress: Stress,
    /// Whether any vowel carries a written accent.
    pub accented: bool,
    /// Why the word does or does not carry a written accent.
    pub rule: String,
}

/// Analyse one word. Returns `None` when it has no letters.
pub fn analyze(word: &str) -> Option<Word> {
    let text: String = word.nfc().collect();
    let letters: Vec<char> = text
        .chars()
        .skip_while(|c| !c.is_alphabetic())
        .take_while(|c| c.is_alphabetic())
        .collect();
    if letters.is_empty() {
        return None;
    }
    let syllables = split(&letters);
    let accented = letters.iter().any(|c| has_accent(*c));
    let ending = fold(letters.last().copied().unwrap_or(' '));
    let position = letters
        .iter()
        .position(|c| has_accent(*c))
        .and_then(|index| {
            let mut seen = 0;
            for (position, syllable) in syllables.iter().enumerate() {
                seen += syllable.chars().count();
                if index < seen {
                    return Some(position);
                }
            }
            None
        });
    let count = syllables.len();
    let (stress, stressed) = if count == 1 {
        (Stress::Monosyllable, 0)
    } else if let Some(position) = position {
        (by_distance(count - position), position)
    } else {
        let last = letters
            .last()
            .is_some_and(|c| !matches!(c, 'n' | 's') && !is_vowel_base(*c));
        let stressed = if last { count - 1 } else { count - 2 };
        (by_distance(count - stressed), stressed)
    };
    let marked = syllables
        .iter()
        .enumerate()
        .map(|(index, syllable)| {
            if index == stressed {
                syllable.chars().flat_map(char::to_uppercase).collect()
            } else {
                syllable.clone()
            }
        })
        .collect::<Vec<String>>()
        .join("-");
    let vowel_like = matches!(ending, 'n' | 's' | 'y') || is_vowel_base(ending);
    let rule = if count == 1 {
        if accented {
            "accent distinguishes the word".to_owned()
        } else {
            "no accent needed".to_owned()
        }
    } else if accented {
        let required = match stress {
            Stress::Aguda => vowel_like,
            Stress::Llana => !vowel_like,
            _ => true,
        };
        if required {
            match stress {
                Stress::Aguda | Stress::Llana => {
                    format!("accent required: {} ending in {ending}", stress.name())
                }
                other => format!("accent required: {}", other.name()),
            }
        } else if letters.iter().any(|c| matches!(c, 'í' | 'ú')) {
            "accent splits the diphthong".to_owned()
        } else {
            "accent distinguishes the word".to_owned()
        }
    } else {
        "no accent needed".to_owned()
    };
    Some(Word {
        text: letters.iter().collect(),
        syllables,
        marked,
        stress,
        accented,
        rule,
    })
}

fn by_distance(remaining: usize) -> Stress {
    match remaining {
        1 => Stress::Aguda,
        2 => Stress::Llana,
        3 => Stress::Esdrujula,
        _ => Stress::Sobreesdrujula,
    }
}

/// Lowercase one Unicode letter for spelling checks; syllables keep original case.
fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn has_accent(c: char) -> bool {
    matches!(fold(c), 'á' | 'é' | 'í' | 'ó' | 'ú')
}

fn is_vowel_base(c: char) -> bool {
    matches!(
        fold(c),
        'a' | 'e' | 'i' | 'o' | 'u' | 'á' | 'é' | 'í' | 'ó' | 'ú' | 'ü'
    )
}

/// Whether `u` at `index` is silent in a `qu`/`gu` digraph before e or i.
fn is_digraph_u(letters: &[char], index: usize) -> bool {
    if fold(letters[index]) != 'u' || index == 0 {
        return false;
    }
    match fold(letters[index - 1]) {
        'q' => true,
        'g' => matches!(
            letters.get(index + 1).map(|c| fold(*c)),
            Some('e' | 'i' | 'é' | 'í')
        ),
        _ => false,
    }
}

/// Whether the character is a vowel here. `y` only sounds as one at the end
/// of a word after a vowel, as in `hoy`; `u` in `qu`/`gu` and `ü` in `gü` are
/// part of the consonant sound.
fn is_vowel(letters: &[char], index: usize) -> bool {
    let c = fold(letters[index]);
    if c == 'y' {
        return index + 1 == letters.len() && index > 0 && is_vowel_base(letters[index - 1]);
    }
    if c == 'ü' || (c == 'u' && is_digraph_u(letters, index)) {
        return false;
    }
    is_vowel_base(c)
}

fn is_strong(c: char) -> bool {
    matches!(fold(c), 'a' | 'e' | 'o' | 'á' | 'é' | 'ó')
}

/// Words where neighbouring vowels form a hiatus in careful speech, against
/// the general diphthong rule. Kept short and explicit rather than guessed.
const HIATUS: [&str; 6] = ["cruel", "fluir", "huir", "incluir", "instruir", "guion"];

/// Split letters into syllables, keeping their original characters.
fn split(letters: &[char]) -> Vec<String> {
    let folded: String = letters
        .iter()
        .flat_map(|c| c.to_lowercase())
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect();
    let hiatus = HIATUS.contains(&folded.as_str());
    // Vowel groups, split where two vowels belong to different syllables.
    let mut nuclei: Vec<(usize, usize)> = Vec::new();
    let mut index = 0;
    while index < letters.len() {
        if !is_vowel(letters, index) {
            index += 1;
            continue;
        }
        let start = index;
        index += 1;
        while index < letters.len() && is_vowel(letters, index) {
            let previous = letters[index - 1];
            let current = letters[index];
            let triphthong_break =
                index - start == 2 && is_strong(letters[start]) && is_strong(current);
            let break_here = hiatus
                || (is_strong(previous) && is_strong(current))
                || matches!(current, 'í' | 'ú')
                || matches!(previous, 'í' | 'ú')
                || triphthong_break;
            if break_here {
                break;
            }
            index += 1;
        }
        nuclei.push((start, index));
    }
    if nuclei.is_empty() {
        return vec![letters.iter().collect()];
    }

    let mut starts = vec![0];
    for pair in nuclei.windows(2) {
        let cluster = &letters[pair[0].1..pair[1].0];
        let units = units(cluster);
        let to_previous = match units.len() {
            0 | 1 => 0,
            2 => usize::from(!onset(cluster[units[0].0], cluster[units[1].0])),
            3 => {
                if onset(cluster[units[1].0], cluster[units[2].0]) {
                    1
                } else {
                    2
                }
            }
            len => len - 2,
        };
        let offset = units.get(to_previous).map_or(cluster.len(), |unit| unit.0);
        starts.push(pair[0].1 + offset);
    }
    starts.push(letters.len());
    starts
        .windows(2)
        .map(|window| letters[window[0]..window[1]].iter().collect())
        .collect()
}

/// Consonant units of a cluster, merging Spanish digraphs.
fn units(cluster: &[char]) -> Vec<(usize, usize)> {
    let mut units = Vec::new();
    let mut index = 0;
    while index < cluster.len() {
        let pair = [
            fold(cluster[index]),
            cluster.get(index + 1).copied().map_or(' ', fold),
        ];
        let length = if matches!(
            pair,
            ['c', 'h'] | ['l', 'l'] | ['r', 'r'] | ['q' | 'g', 'u'] | ['g', 'ü']
        ) {
            2
        } else {
            1
        };
        units.push((index, index + length));
        index += length;
    }
    units
}

/// Whether two consonants can begin a Spanish syllable together.
fn onset(first: char, second: char) -> bool {
    match fold(second) {
        'l' => matches!(fold(first), 'b' | 'c' | 'f' | 'g' | 'p'),
        'r' => matches!(fold(first), 'b' | 'c' | 'd' | 'f' | 'g' | 'p' | 't'),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marked(word: &str) -> (String, usize, Stress) {
        let word = analyze(word).expect("letters");
        (word.marked, word.syllables.len(), word.stress)
    }

    #[test]
    fn common_words_split_and_carry_stress() {
        for (word, expected, syllables, stress) in [
            ("vale", "VA-le", 2, Stress::Llana),
            ("tarde", "TAR-de", 2, Stress::Llana),
            ("canción", "can-CIÓN", 2, Stress::Aguda),
            ("árbol", "ÁR-bol", 2, Stress::Llana),
            ("música", "MÚ-si-ca", 3, Stress::Esdrujula),
            ("mañana", "ma-ÑA-na", 3, Stress::Llana),
            ("día", "DÍ-a", 2, Stress::Llana),
            ("país", "pa-ÍS", 2, Stress::Aguda),
            ("hoy", "HOY", 1, Stress::Monosyllable),
            ("volverán", "vol-ve-RÁN", 3, Stress::Aguda),
            ("golondrinas", "go-lon-DRI-nas", 4, Stress::Llana),
            ("ciudad", "ciu-DAD", 2, Stress::Aguda),
        ] {
            assert_eq!(
                marked(word),
                (expected.to_owned(), syllables, stress),
                "{word}"
            );
        }
    }

    #[test]
    fn consonant_clusters_keep_their_traditional_splits() {
        for (word, expected) in [
            ("libro", "LI-bro"),
            ("padre", "PA-dre"),
            ("comprar", "com-PRAR"),
            ("coche", "CO-che"),
            ("calle", "CA-lle"),
            ("perro", "PE-rro"),
            ("desde", "DES-de"),
            ("ahí", "a-HÍ"),
            ("huir", "hu-IR"),
            ("instruir", "ins-tru-IR"),
            ("cruel", "cru-EL"),
        ] {
            assert_eq!(analyze(word).unwrap().marked, expected, "{word}");
        }
    }

    #[test]
    fn accent_rules_are_explained() {
        for (word, expected) in [
            ("canción", "accent required: aguda ending in n"),
            ("árbol", "accent required: llana ending in l"),
            ("música", "accent required: esdrújula"),
            ("día", "accent splits the diphthong"),
            ("más", "accent distinguishes the word"),
            ("tarde", "no accent needed"),
            ("hoy", "no accent needed"),
        ] {
            assert_eq!(analyze(word).unwrap().rule, expected, "{word}");
        }
    }

    #[test]
    fn every_corpus_word_rejoins_from_its_syllables() {
        let entries = crate::content::load().expect("embedded content");
        let words = entries
            .iter()
            .flat_map(|entry| entry.es.split_whitespace())
            .chain(
                entries
                    .iter()
                    .flat_map(|entry| entry.vocabulary.iter().map(|item| item.term.as_str())),
            );
        let mut checked = 0;
        for token in words {
            let Some(word) = analyze(token) else { continue };
            checked += 1;
            assert_eq!(word.syllables.concat(), word.text, "{token}");
            assert!(
                word.syllables.iter().all(|syllable| !syllable.is_empty()),
                "{token}"
            );
            let marked: Vec<&str> = word.marked.split('-').collect();
            assert_eq!(marked.len(), word.syllables.len(), "{token}");
            let stressed = marked
                .iter()
                .position(|syllable| syllable.chars().any(char::is_uppercase));
            assert!(stressed.is_some(), "{token}");
        }
        assert!(checked > 500, "checked {checked} words");
    }

    #[test]
    fn case_digraphs_and_hiatus_are_handled() {
        for (word, expected, syllables, stress) in [
            ("HOLA", "HO-LA", 2, Stress::Llana),
            ("Canción", "Can-CIÓN", 2, Stress::Aguda),
            ("AQUÍ", "A-QUÍ", 2, Stress::Aguda),
            ("aquí", "a-QUÍ", 2, Stress::Aguda),
            ("guía", "GUÍ-a", 2, Stress::Llana),
            ("querer", "que-RER", 2, Stress::Aguda),
            ("guerra", "GUE-rra", 2, Stress::Llana),
            ("guiso", "GUI-so", 2, Stress::Llana),
            ("guión", "gui-ÓN", 2, Stress::Aguda),
            ("guiones", "GUIO-nes", 2, Stress::Llana),
            ("lingüística", "lin-GÜÍS-ti-ca", 4, Stress::Esdrujula),
            ("pingüino", "pin-GÜI-no", 3, Stress::Llana),
        ] {
            assert_eq!(
                marked(word),
                (expected.to_owned(), syllables, stress),
                "{word}"
            );
        }
        assert_eq!(
            analyze("guión").unwrap().rule,
            "accent required: aguda ending in n"
        );
    }

    #[test]
    fn punctuation_is_ignored() {
        let word = analyze("¡Hola!").unwrap();
        assert_eq!(word.text, "Hola");
        assert_eq!(word.marked, "HO-la");
        assert!(analyze("¿?").is_none());
        assert!(analyze("123").is_none());
    }

    #[test]
    fn arbitrary_text_is_analysed_without_panicking() {
        let alphabet: Vec<char> = "aáeéiíoóuúüñhlrsctnqygBC- .,ÁÑ1h".chars().collect();
        let mut seed = 0x1234_5678_u64;
        let mut next = || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            seed
        };
        for _ in 0..2000 {
            let length = crate::id::index(next() >> 33, 12) + 1;
            let text: String = (0..length)
                .map(|_| alphabet[crate::id::index(next() >> 33, alphabet.len())])
                .collect();
            if let Some(word) = analyze(&text) {
                assert_eq!(word.syllables.concat(), word.text, "{text:?}");
                assert!(
                    word.syllables.iter().all(|syllable| !syllable.is_empty()),
                    "{text:?}"
                );
                assert_eq!(
                    word.marked.split('-').count(),
                    word.syllables.len(),
                    "{text:?}"
                );
            }
        }
    }
}
