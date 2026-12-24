//! Curated entry model, parsing, validation and the embedded collection.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use anyhow::{Context, Result, anyhow, bail};
use std::fmt::Write as _;

use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

const RAW_ENTRIES: &str = include_str!("../data/curated/entries.jsonl");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Proverb,
    Saying,
    Expression,
    LiteraryQuote,
    LiteraryExcerpt,
    UsefulSentence,
    GradedMaterial,
}

impl Category {
    pub const ALL: [Self; 7] = [
        Self::Proverb,
        Self::Saying,
        Self::Expression,
        Self::LiteraryQuote,
        Self::LiteraryExcerpt,
        Self::UsefulSentence,
        Self::GradedMaterial,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proverb => "proverb",
            Self::Saying => "saying",
            Self::Expression => "expression",
            Self::LiteraryQuote => "literary_quote",
            Self::LiteraryExcerpt => "literary_excerpt",
            Self::UsefulSentence => "useful_sentence",
            Self::GradedMaterial => "graded_material",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "proverb" => Some(Self::Proverb),
            "saying" => Some(Self::Saying),
            "expression" => Some(Self::Expression),
            "literary_quote" => Some(Self::LiteraryQuote),
            "literary_excerpt" => Some(Self::LiteraryExcerpt),
            "useful_sentence" => Some(Self::UsefulSentence),
            "graded_material" => Some(Self::GradedMaterial),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TranslationStatus {
    Draft,
    Reviewed,
}

/// Grammatical class of a vocabulary term.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartOfSpeech {
    Noun,
    Verb,
    Adjective,
    Adverb,
    Pronoun,
    Determiner,
    Preposition,
    Conjunction,
    Interjection,
    Phrase,
}

impl PartOfSpeech {
    pub const ALL: [Self; 10] = [
        Self::Noun,
        Self::Verb,
        Self::Adjective,
        Self::Adverb,
        Self::Pronoun,
        Self::Determiner,
        Self::Preposition,
        Self::Conjunction,
        Self::Interjection,
        Self::Phrase,
    ];

    /// Resolve a user-provided name, ignoring case.
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim().to_lowercase();
        Self::ALL.into_iter().find(|class| class.name() == value)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Noun => "noun",
            Self::Verb => "verb",
            Self::Adjective => "adjective",
            Self::Adverb => "adverb",
            Self::Pronoun => "pronoun",
            Self::Determiner => "determiner",
            Self::Preposition => "preposition",
            Self::Conjunction => "conjunction",
            Self::Interjection => "interjection",
            Self::Phrase => "phrase",
        }
    }
}

/// Grammatical gender of a noun.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gender {
    Masculine,
    Feminine,
    Common,
}

impl Gender {
    pub const ALL: [Self; 3] = [Self::Masculine, Self::Feminine, Self::Common];

    /// Resolve a user-provided name, ignoring case.
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim().to_lowercase();
        Self::ALL.into_iter().find(|gender| gender.name() == value)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Masculine => "masculine",
            Self::Feminine => "feminine",
            Self::Common => "common",
        }
    }
}

/// Verb form or tense.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tense {
    Infinitive,
    Gerund,
    Participle,
    Present,
    Preterite,
    Imperfect,
    Future,
    Conditional,
    PresentSubjunctive,
    ImperfectSubjunctive,
    FutureSubjunctive,
    Imperative,
}

impl Tense {
    pub fn name(self) -> &'static str {
        match self {
            Self::Infinitive => "infinitive",
            Self::Gerund => "gerund",
            Self::Participle => "participle",
            Self::Present => "present",
            Self::Preterite => "preterite",
            Self::Imperfect => "imperfect",
            Self::Future => "future",
            Self::Conditional => "conditional",
            Self::PresentSubjunctive => "present subjunctive",
            Self::ImperfectSubjunctive => "imperfect subjunctive",
            Self::FutureSubjunctive => "future subjunctive",
            Self::Imperative => "imperative",
        }
    }

    /// Whether the form names a person and number.
    pub fn is_personal(self) -> bool {
        !matches!(self, Self::Infinitive | Self::Gerund | Self::Participle)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Person {
    First,
    Second,
    Third,
}

impl Person {
    pub fn name(self) -> &'static str {
        match self {
            Self::First => "1st",
            Self::Second => "2nd",
            Self::Third => "3rd",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Number {
    Singular,
    Plural,
}

impl Number {
    pub fn name(self) -> &'static str {
        match self {
            Self::Singular => "singular",
            Self::Plural => "plural",
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Vocabulary {
    pub term: String,
    pub meaning: String,
    #[serde(default)]
    pub alternatives: Vec<String>,
    pub note: Option<String>,
    /// Base form when the term is inflected.
    #[serde(default)]
    pub lemma: Option<String>,
    #[serde(default)]
    pub part_of_speech: Option<PartOfSpeech>,
    /// Only meaningful for nouns.
    #[serde(default)]
    pub gender: Option<Gender>,
    /// Verb form or tense.
    #[serde(default)]
    pub tense: Option<Tense>,
    #[serde(default)]
    pub person: Option<Person>,
    #[serde(default)]
    pub number: Option<Number>,
}

impl Vocabulary {
    /// Short grammatical labels: class, gender, then lemma.
    pub fn grammar(&self) -> Vec<String> {
        let mut parts = Vec::new();
        if let Some(class) = self.part_of_speech {
            parts.push(class.name().to_owned());
        }
        if let Some(gender) = self.gender {
            parts.push(gender.name().to_owned());
        }
        if let Some(tense) = self.tense {
            let mut label = tense.name().to_owned();
            if let (Some(person), Some(number)) = (self.person, self.number) {
                let _ = write!(label, ", {} {}", person.name(), number.name());
            }
            parts.push(label);
        }
        if let Some(lemma) = &self.lemma {
            parts.push(format!("from {lemma}"));
        }
        parts
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    pub es: String,
    pub en: String,
    pub category: Category,
    #[serde(default)]
    pub author: Option<String>,
    pub source: String,
    pub license: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub difficulty: Option<f32>,
    pub translation_status: TranslationStatus,
    #[serde(default)]
    pub vocabulary: Vec<Vocabulary>,
}

/// Load the embedded collection, ordered by stable identifier.
///
/// Sorting here keeps daily selection stable even if the source lines are
/// reordered.
pub fn load() -> Result<Vec<Entry>> {
    static EMBEDDED: OnceLock<Vec<Entry>> = OnceLock::new();
    if let Some(entries) = EMBEDDED.get() {
        return Ok(entries.clone());
    }
    let parsed = parse(RAW_ENTRIES)?;
    Ok(EMBEDDED.get_or_init(|| parsed).clone())
}

/// Load a curated collection from a file supplied as a content source.
pub fn load_from(path: &Path) -> Result<Vec<Entry>> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("cannot read content source {}", path.display()))?;
    parse(&text)
}

fn parse(raw: &str) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();

    for (index, line) in raw.lines().enumerate() {
        let line_number = index + 1;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let entry: Entry = serde_json::from_str(line)
            .with_context(|| format!("invalid curated entry on line {line_number}"))?;
        validate(&entry, line_number)?;

        if !seen.insert(entry.id.clone()) {
            bail!("duplicate entry id '{}' on line {line_number}", entry.id);
        }
        entries.push(entry);
    }

    if entries.is_empty() {
        bail!("curated collection is empty");
    }

    entries.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(entries)
}

fn validate(entry: &Entry, line_number: usize) -> Result<()> {
    let required = |field: &str| anyhow!("line {line_number}: {field} must not be empty");
    // Displayed text must not carry escape sequences or other control bytes.
    let clean = |field: &str, value: &str| -> Result<()> {
        if value.chars().any(char::is_control) {
            bail!("line {line_number}: {field} must not contain control characters");
        }
        Ok(())
    };
    for (field, value) in [
        ("id", entry.id.as_str()),
        ("es", &entry.es),
        ("en", &entry.en),
        ("source", &entry.source),
        ("license", &entry.license),
    ] {
        clean(field, value)?;
    }
    if let Some(author) = &entry.author {
        clean("author", author)?;
    }
    for item in &entry.vocabulary {
        clean("vocabulary term", &item.term)?;
        clean("vocabulary meaning", &item.meaning)?;
        for alternative in &item.alternatives {
            clean("vocabulary alternative", alternative)?;
        }
        if let Some(note) = &item.note {
            clean("vocabulary note", note)?;
        }
    }
    for tag in &entry.tags {
        clean("tag", tag)?;
    }

    if entry.id.trim().is_empty() {
        return Err(required("id"));
    }
    if entry.es.trim().is_empty() {
        return Err(required("es"));
    }
    if entry.en.trim().is_empty() {
        return Err(required("en"));
    }
    if entry.source.trim().is_empty() {
        return Err(required("source"));
    }
    if entry.license.trim().is_empty() {
        return Err(required("license"));
    }
    if let Some(difficulty) = entry.difficulty
        && !(0.0..=1.0).contains(&difficulty)
    {
        bail!("line {line_number}: difficulty must be between 0.0 and 1.0");
    }
    if entry.vocabulary.is_empty() {
        bail!("line {line_number}: vocabulary must not be empty");
    }
    validate_vocabulary(&entry.vocabulary, line_number)?;
    for tag in &entry.tags {
        if tag.trim().is_empty() {
            return Err(required("tag"));
        }
    }

    Ok(())
}

/// Check one entry's vocabulary records.
fn validate_vocabulary(items: &[Vocabulary], line_number: usize) -> Result<()> {
    let required = |field: &str| anyhow!("line {line_number}: {field} must not be empty");
    let clean = |field: &str, value: &str| -> Result<()> {
        if value.chars().any(char::is_control) {
            bail!("line {line_number}: {field} must not contain control characters");
        }
        Ok(())
    };
    for item in items {
        if item.term.trim().is_empty() {
            return Err(required("vocabulary term"));
        }
        if item.meaning.trim().is_empty() {
            return Err(required("vocabulary meaning"));
        }
        if item
            .note
            .as_ref()
            .is_some_and(|note| note.trim().is_empty())
        {
            return Err(required("vocabulary note"));
        }
        let mut answers = HashSet::new();
        for answer in std::iter::once(&item.meaning).chain(&item.alternatives) {
            if answer.trim().is_empty() {
                return Err(required("vocabulary alternative"));
            }
            if !answers.insert(answer.trim().nfc().collect::<String>().to_lowercase()) {
                bail!("line {line_number}: duplicate vocabulary answer: {answer}");
            }
        }
        if let Some(lemma) = &item.lemma {
            if lemma.trim().is_empty() {
                return Err(required("vocabulary lemma"));
            }
            clean("vocabulary lemma", lemma)?;
        }
        if item.gender.is_some() && item.part_of_speech != Some(PartOfSpeech::Noun) {
            bail!("line {line_number}: vocabulary gender is only valid for nouns");
        }
        if (item.tense.is_some() || item.person.is_some() || item.number.is_some())
            && item.part_of_speech != Some(PartOfSpeech::Verb)
        {
            bail!("line {line_number}: conjugation is only valid for verbs");
        }
        if item.person.is_some() || item.number.is_some() {
            let Some(tense) = item.tense else {
                bail!("line {line_number}: person and number need a tense");
            };
            if !tense.is_personal() {
                bail!(
                    "line {line_number}: {} has no person or number",
                    tense.name()
                );
            }
            if item.person.is_none() || item.number.is_none() {
                bail!("line {line_number}: personal tenses need both person and number");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"id":"test-001","es":"Hola.","en":"Hello.","category":"proverb","source":"Test","license":"Public domain","translation_status":"draft","vocabulary":[{"term":"hola","meaning":"hello"}]}"#;

    #[test]
    fn curated_vocabulary_records_grammar() {
        let entries = load().expect("embedded content");
        let vale = entries
            .iter()
            .find(|entry| entry.id == "refran-001")
            .expect("entry")
            .vocabulary[0]
            .clone();
        assert_eq!(vale.part_of_speech, Some(PartOfSpeech::Verb));
        assert_eq!(vale.lemma.as_deref(), Some("valer"));
        assert_eq!(vale.note, None);
        assert!(
            entries
                .iter()
                .flat_map(|entry| &entry.vocabulary)
                .any(|item| item.part_of_speech.is_some())
        );
    }

    #[test]
    fn conjugation_fields_are_validated() {
        let entry = load()
            .unwrap()
            .into_iter()
            .find(|entry| entry.id == "refran-001")
            .expect("entry");
        let item = &entry.vocabulary[0];
        assert_eq!(item.tense, Some(Tense::Present));
        assert_eq!(item.person, Some(Person::Third));
        assert_eq!(item.number, Some(Number::Singular));
        assert_eq!(
            item.grammar(),
            ["verb", "present, 3rd singular", "from valer"]
        );

        let check = |change: fn(&mut Vocabulary)| {
            let mut copy = entry.clone();
            change(&mut copy.vocabulary[0]);
            validate(&copy, 1)
        };
        assert!(check(|item| item.person = None).is_err());
        assert!(check(|item| item.tense = Some(Tense::Gerund)).is_err());
        assert!(check(|item| item.part_of_speech = Some(PartOfSpeech::Noun)).is_err());
        assert!(check(|item| item.number = Some(Number::Plural)).is_ok());
    }

    #[test]
    fn grammar_fields_are_validated() {
        let mut entry = load().unwrap().remove(0);
        entry.vocabulary[0].tense = None;
        entry.vocabulary[0].person = None;
        entry.vocabulary[0].number = None;
        entry.vocabulary[0].part_of_speech = Some(PartOfSpeech::Verb);
        entry.vocabulary[0].lemma = Some("valer".into());
        validate(&entry, 1).expect("verb with lemma");
        assert_eq!(entry.vocabulary[0].grammar(), ["verb", "from valer"]);

        entry.vocabulary[0].gender = Some(Gender::Feminine);
        let error = validate(&entry, 1).expect_err("gender needs a noun");
        assert!(error.to_string().contains("only valid for nouns"));
        entry.vocabulary[0].gender = None;
        entry.vocabulary[0].lemma = Some(" ".into());
        assert!(validate(&entry, 1).is_err());
    }

    #[test]
    fn broken_lines_are_reported_not_panicked() {
        let characters: Vec<char> = SAMPLE.chars().collect();
        for cut in [0, 1, 10, 50, characters.len() / 2, characters.len() - 1] {
            let line: String = characters[..cut].iter().collect();
            assert!(parse(&format!("{line}\n{line}\n")).is_err(), "cut {cut}");
        }
        // Any single substitution must still produce a value or an error.
        for index in 0..characters.len() {
            let original = characters[index];
            let mut changed = characters.clone();
            changed[index] = '"';
            if changed != characters {
                let text: String = changed.iter().collect();
                let _ = parse(&format!("{text}\n"));
            }
            assert_eq!(characters[index], original);
        }
    }

    #[test]
    fn control_characters_are_rejected() {
        let mut entry = load().unwrap().remove(0);
        entry.es = "Hola\u{1b}[31m.".into();
        let error = validate(&entry, 1).expect_err("escape sequence should be rejected");
        assert!(error.to_string().contains("control characters"));
        entry.es = "Hola.".into();
        entry.vocabulary[0].term = "vale\ttab".into();
        assert!(validate(&entry, 1).is_err());
    }

    #[test]
    fn vocabulary_alternatives_must_be_distinct_and_nonempty() {
        let mut entry = load().unwrap().remove(0);
        entry.vocabulary[0].meaning = "it is worth".into();
        for alternative in [" ", "IT IS WORTH", " worth "] {
            entry.vocabulary[0].alternatives = vec!["worth".into(), alternative.into()];
            assert!(validate(&entry, 1).is_err());
        }
    }

    #[test]
    fn collection_is_well_formed() {
        let entries = load().expect("embedded collection should parse");
        assert_eq!(entries.len(), 100);
    }

    #[test]
    fn identifiers_are_unique_and_sorted() {
        let entries = load().expect("embedded collection should parse");
        let mut ids: Vec<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
        ids.dedup();
        assert_eq!(ids.len(), entries.len());
        assert!(entries.windows(2).all(|pair| pair[0].id <= pair[1].id));
    }

    #[test]
    fn every_entry_has_featured_vocabulary() {
        let entries = load().expect("embedded collection should parse");
        assert!(entries.iter().all(|entry| !entry.vocabulary.is_empty()));
    }

    #[test]
    fn parse_rejects_an_empty_collection() {
        let error = parse("").expect_err("empty input should fail");
        assert!(error.to_string().contains("empty"));
    }

    #[test]
    fn parse_rejects_duplicate_ids() {
        let raw = format!("{SAMPLE}\n{SAMPLE}");
        let error = parse(&raw).expect_err("duplicate ids should fail");
        assert!(error.to_string().contains("duplicate"));
    }

    #[test]
    fn parse_rejects_missing_required_fields() {
        let raw = SAMPLE.replace("\"es\":\"Hola.\",", "");
        let error = parse(&raw).expect_err("missing field should fail");
        assert!(error.to_string().contains("line 1"));
    }

    #[test]
    fn parse_rejects_difficulty_out_of_range() {
        let raw = SAMPLE.replace(
            "\"translation_status\"",
            "\"difficulty\":1.5,\"translation_status\"",
        );
        let error = parse(&raw).expect_err("invalid difficulty should fail");
        assert!(error.to_string().contains("difficulty"));
    }

    #[test]
    fn parse_rejects_blank_required_fields() {
        let raw = SAMPLE.replace("\"es\":\"Hola.\"", "\"es\":\"\"");
        let error = parse(&raw).expect_err("blank field should fail");
        assert!(error.to_string().contains("es must not be empty"));
    }
}
