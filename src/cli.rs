use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

use crate::history::EventKind;
use crate::lesson_state::{LessonMode, LessonTheme};

#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    clap::ValueEnum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Direction {
    /// Spanish prompt, English answer
    #[serde(rename = "es-en", alias = "es_en")]
    EsEn,
    /// English prompt, Spanish answer
    #[default]
    #[serde(rename = "en-es", alias = "en_es")]
    EnEs,
    /// Alternate by UTC date and entry
    #[serde(rename = "mixed")]
    Mixed,
}

impl Direction {
    pub fn name(self) -> &'static str {
        match self {
            Self::EsEn => "es-en",
            Self::EnEs => "en-es",
            Self::Mixed => "mixed",
        }
    }
}

/// Activities that can be reviewed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ReviewMode {
    Recall,
    Vocabulary,
    Choice,
    Cloze,
    Matching,
    Order,
    Guess,
}

impl From<ReviewMode> for LessonMode {
    fn from(mode: ReviewMode) -> Self {
        match mode {
            ReviewMode::Recall => Self::Recall,
            ReviewMode::Vocabulary => Self::Vocabulary,
            ReviewMode::Choice => Self::Choice,
            ReviewMode::Cloze => Self::Cloze,
            ReviewMode::Matching => Self::Matching,
            ReviewMode::Order => Self::Order,
            ReviewMode::Guess => Self::Guess,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Deck {
    /// Entries saved with `dicho save`
    Saved,
    /// Entries linked to personal vocabulary
    Vocab,
}

#[derive(Debug, Parser)]
#[command(
    name = "dicho",
    version,
    about,
    after_help = "\
Daily use:
  dicho                          Start or resume today's lesson in a terminal
  dicho lesson --status          Check today's lesson without changing it
  dicho lesson --mode recall     Choose a mode when starting today's lesson
  dicho lesson --theme words     Change the activity mix for a new lesson
  dicho lesson --restart         Start today's lesson over
  dicho lesson --practice        Try a lesson without changing progress
  dicho review                   Revisit weak material or a personal deck
  dicho next                     Suggest what to do next
  dicho review --from saved      Review saved entries
  dicho review --cards           See scheduled reviews
  dicho daily                    Show today's entry without a prompt
  After the lesson, bare dicho shows rotating encounters.
  Bare invocations with redirected input or output show entries without prompting.

Discovery:
  dicho browse --category proverb
  dicho search buenos días
  dicho related refran-001        Find entries sharing vocabulary or tags
  dicho analyze refran-001      Split words into syllables with their stress

Saved entries:
  dicho save refran-001
  dicho browse --saved

Personal vocabulary:
  dicho vocab add hola --meaning hello
  dicho vocab practice
  dicho vocab list

Settings:
  dicho config"
)]
pub struct Cli {
    /// Load a curated JSONL collection from a file instead of the embedded one
    #[arg(long, global = true)]
    pub source: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Clone, Subcommand)]
pub enum VocabCommand {
    /// Add a word or expression
    Add {
        /// Spanish word or expression
        #[arg(conflicts_with = "from_entry")]
        term: Option<String>,
        /// Meaning in English
        #[arg(
            long,
            required_unless_present = "from_entry",
            conflicts_with = "from_entry"
        )]
        meaning: Option<String>,
        /// Example sentence
        #[arg(long)]
        example: Option<String>,
        /// Personal note
        #[arg(long)]
        notes: Option<String>,
        /// Curated entry identifier to associate
        #[arg(long = "entry")]
        entry_ids: Vec<String>,
        /// Capture a featured term from this curated entry
        #[arg(long, value_name = "ID", conflicts_with = "entry_ids")]
        from_entry: Option<String>,
        /// Featured term to capture (with --from-entry)
        #[arg(long = "term", value_name = "TERM", requires = "from_entry")]
        term_filter: Option<String>,
    },
    /// Practise personal vocabulary
    Practice {
        /// Only saved items
        #[arg(long)]
        saved: bool,
        /// Practise at most this many items
        #[arg(long, value_name = "N")]
        limit: Option<usize>,
    },
    /// List personal vocabulary
    #[command(after_help = "Shorthand: 'dicho vocab search <query>' filters by text.")]
    List {
        /// Filter by text
        #[arg(long)]
        search: Option<String>,
        /// Only saved items
        #[arg(long)]
        saved: bool,
        /// Only items associated with this entry
        #[arg(long = "entry")]
        entry: Option<String>,
        #[command(flatten)]
        paging: Paging,
    },
    /// Search personal vocabulary
    Search {
        /// Text to find
        query: String,
    },
    /// Show one vocabulary item
    Show {
        /// Stable vocabulary identifier
        id: String,
    },
    /// Edit a vocabulary item
    Edit {
        /// Stable vocabulary identifier
        id: String,
        /// Replacement meaning
        #[arg(long)]
        meaning: Option<String>,
        /// Replacement example sentence
        #[arg(long)]
        example: Option<String>,
        /// Replacement personal note
        #[arg(long)]
        notes: Option<String>,
        /// Clear the example sentence
        #[arg(long)]
        clear_example: bool,
        /// Clear the personal note
        #[arg(long)]
        clear_notes: bool,
        /// Curated entry identifier to associate
        #[arg(long = "add-entry")]
        add_entries: Vec<String>,
        /// Curated entry identifier to disassociate
        #[arg(long = "remove-entry")]
        remove_entries: Vec<String>,
    },
    /// Remove stale curated entry references
    Clean,
    /// Remove a vocabulary item
    Remove {
        /// Stable vocabulary identifier
        id: String,
    },
    /// Mark a vocabulary item as saved
    Save {
        /// Stable vocabulary identifier
        id: String,
    },
    /// Remove the saved flag from a vocabulary item
    Unsave {
        /// Stable vocabulary identifier
        id: String,
    },
}

/// Slice a list of results.
#[derive(Debug, Clone, Default, Args)]
pub struct Paging {
    /// Show at most this many results
    #[arg(long, value_name = "N")]
    pub limit: Option<usize>,
    /// Skip this many results
    #[arg(long, value_name = "N", default_value_t = 0)]
    pub offset: usize,
}

/// Order of listed entries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Sort {
    /// By stable identifier
    #[default]
    Id,
    /// Easiest first
    Difficulty,
    /// Shortest Spanish text first
    Length,
}

#[derive(Debug, Clone, Default, Args)]
pub struct Filters {
    /// Only entries in this category
    #[arg(long, value_name = "CATEGORY")]
    pub category: Option<String>,
    /// Only entries with this tag
    #[arg(long, value_name = "TAG")]
    pub tag: Option<String>,
    /// Only entries at or above this difficulty
    #[arg(long, value_name = "VALUE")]
    pub min_difficulty: Option<f32>,
    /// Only entries at or below this difficulty
    #[arg(long, value_name = "VALUE")]
    pub max_difficulty: Option<f32>,
    /// Only entries with vocabulary of this class
    #[arg(long = "class", value_name = "CLASS")]
    pub class: Option<String>,
    /// Only entries with a noun of this gender
    #[arg(long, value_name = "GENDER")]
    pub gender: Option<String>,
}

#[derive(Debug, Clone, Subcommand)]
pub enum Command {
    /// Start or restart today's lesson
    Lesson {
        /// Focus one activity instead of the theme mix
        #[arg(long, value_enum, conflicts_with = "theme", help_heading = "Start")]
        mode: Option<LessonMode>,
        /// Activity mix for a mixed session
        #[arg(long, value_enum, help_heading = "Start")]
        theme: Option<LessonTheme>,
        /// Practise one entry
        #[arg(
            long,
            value_name = "ID",
            conflicts_with = "from",
            help_heading = "Start"
        )]
        entry: Option<String>,
        /// Draw a new lesson from personal material (saved or vocab)
        #[arg(long, value_enum, conflicts_with = "entry", help_heading = "Start")]
        from: Option<Deck>,
        /// Prompt language for recall and cloze (default: en-es)
        #[arg(long, value_enum, help_heading = "Start")]
        direction: Option<Direction>,
        /// Show today's lesson state without changing it
        #[arg(
            long,
            conflicts_with_all = ["mode", "theme", "entry", "from", "direction", "restart", "practice"],
            help_heading = "Today's lesson"
        )]
        status: bool,
        /// Discard today's lesson and start again
        #[arg(long, conflicts_with = "practice", help_heading = "Today's lesson")]
        restart: bool,
        /// Try the lesson without affecting today's progress
        #[arg(long, help_heading = "Today's lesson")]
        practice: bool,
    },
    /// Revisit weak material or review a personal deck
    Review {
        /// Look back this many days for missed lesson work
        #[arg(long, default_value_t = 7, help_heading = "Queue")]
        days: u32,
        /// Review at most this many activities
        #[arg(long, default_value_t = 5, help_heading = "Queue")]
        limit: usize,
        /// Only review this activity
        #[arg(long, value_enum, help_heading = "Queue")]
        mode: Option<ReviewMode>,
        /// List what would be reviewed without starting
        #[arg(long, help_heading = "Queue")]
        list: bool,
        /// Show every scheduled card
        #[arg(long, help_heading = "Cards")]
        cards: bool,
        /// Drop the cards for this entry (with --mode, only that activity)
        #[arg(long, value_name = "ID", help_heading = "Cards")]
        forget: Option<String>,
        /// Review a personal deck instead of missed lesson work
        #[arg(long, value_enum, help_heading = "Decks")]
        from: Option<Deck>,
    },
    /// Practise restoring written accents in context
    Accent {
        /// Practise words from this entry
        #[arg(long, value_name = "ID")]
        entry: Option<String>,
        /// Practise at most this many words
        #[arg(long, default_value_t = 5)]
        limit: usize,
    },
    /// Suggest what to do next
    Next,
    /// Show today's entry without a prompt
    #[command(
        alias = "repeat",
        after_help = "Shorthand: 'dicho repeat' shows today's entry again."
    )]
    Daily,
    /// Show a random entry
    Random,
    /// List entries in compact form
    #[command(after_help = "Shorthand: 'dicho saved' lists only saved entries.")]
    Browse {
        /// Only entries saved with 'dicho save', in collection order
        #[arg(long)]
        saved: bool,
        /// Read entries one page at a time
        #[arg(long, short)]
        interactive: bool,
        /// Order of the listed entries
        #[arg(long, value_enum, default_value_t)]
        sort: Sort,
        #[command(flatten)]
        paging: Paging,
        #[command(flatten)]
        filters: Filters,
    },
    /// Analyse Spanish words: syllables, stress and accents
    Analyze {
        /// Spanish text or a curated entry identifier
        #[arg(required = true)]
        text: Vec<String>,
    },
    /// Show one entry in full
    Show {
        /// Stable entry identifier
        id: String,
    },
    /// List entries related to one by shared vocabulary, tags or category
    Related {
        /// Stable entry identifier
        id: String,
        /// Show at most this many entries
        #[arg(long, default_value_t = 5)]
        limit: usize,
    },
    /// List categories with entry counts
    Categories,
    /// List tags with entry counts
    Tags,
    /// Search entries across text, translation, tags, source, and vocabulary
    Search {
        /// Terms to search for
        #[arg(required = true)]
        query: Vec<String>,
        /// Match inside words instead of whole words
        #[arg(long)]
        substring: bool,
        /// Only entries saved with 'dicho save'
        #[arg(long)]
        saved: bool,
        /// Order of the found entries
        #[arg(long, value_enum, default_value_t)]
        sort: Sort,
        #[command(flatten)]
        paging: Paging,
        #[command(flatten)]
        filters: Filters,
    },
    /// Save an entry for later
    Save {
        /// Stable entry identifier
        id: String,
    },
    /// Remove an entry from saved items
    Unsave {
        /// Stable entry identifier
        id: String,
    },
    /// List entries saved with 'dicho save'
    #[command(hide = true)]
    Saved,
    /// Show recent learning events
    #[command(after_help = "With --source <path>, only events from that collection are shown.")]
    History {
        /// Maximum number of events to show
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Only events of this kind
        #[arg(long, value_enum)]
        kind: Option<EventKind>,
        /// Only events for this entry
        #[arg(long, value_name = "ID")]
        entry: Option<String>,
        /// Only events on or after this UTC date
        #[arg(long, value_name = "YYYY-MM-DD")]
        since: Option<String>,
        /// Count events by kind instead of listing them
        #[arg(long)]
        stats: bool,
    },
    /// Browse entries on the full screen (experimental)
    Tui,
    /// Check local state and configuration
    Doctor,
    /// Show resolved paths and settings
    Config,
    /// Print shell completions
    Completions {
        /// Shell to generate completions for
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
    /// Manage personal vocabulary
    #[command(after_help = "Shorthand: 'dicho vocab search <query>' filters by text.")]
    Vocab {
        #[command(subcommand)]
        command: VocabCommand,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_option_parses() {
        let cli = Cli::try_parse_from(["dicho", "--source", "custom.jsonl", "daily"])
            .expect("source option should parse");
        assert!(cli.source.is_some());
    }

    #[test]
    fn root_has_no_explicit_command() {
        let cli = Cli::try_parse_from(["dicho"]).expect("root command should parse");
        assert!(cli.command.is_none());
    }

    #[test]
    fn subcommands_parse() {
        for name in [
            "lesson",
            "daily",
            "random",
            "repeat",
            "browse",
            "categories",
            "tags",
            "saved",
            "history",
        ] {
            let cli = Cli::try_parse_from(["dicho", name])
                .unwrap_or_else(|_| panic!("{name} should parse"));
            assert!(cli.command.is_some());
        }
    }

    #[test]
    fn review_accepts_only_answerable_modes() {
        assert!(Cli::try_parse_from(["dicho", "review", "--mode", "recall"]).is_ok());
        assert!(Cli::try_parse_from(["dicho", "review", "--mode", "read"]).is_err());
        assert!(Cli::try_parse_from(["dicho", "review", "--from", "saved"]).is_ok());
        assert!(Cli::try_parse_from(["dicho", "review", "--cards"]).is_ok());
    }

    #[test]
    fn lesson_flags_parse_and_status_conflicts() {
        assert!(Cli::try_parse_from(["dicho", "lesson", "--restart", "--mode", "recall"]).is_ok());
        assert!(Cli::try_parse_from(["dicho", "lesson", "--status"]).is_ok());
        assert!(Cli::try_parse_from(["dicho", "lesson", "--practice", "--mode", "choice"]).is_ok());
        assert!(Cli::try_parse_from(["dicho", "lesson", "--mode", "cloze"]).is_ok());
        assert!(Cli::try_parse_from(["dicho", "lesson", "--mode", "mixed"]).is_err());
        assert!(Cli::try_parse_from(["dicho", "lesson", "--status", "--mode", "read"]).is_err());
        for (flag, value) in [
            ("--theme", "words"),
            ("--entry", "refran-001"),
            ("--from", "saved"),
            ("--direction", "en-es"),
        ] {
            let err =
                Cli::try_parse_from(["dicho", "lesson", "--status", flag, value]).unwrap_err();
            assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
        }
        assert!(
            Cli::try_parse_from(["dicho", "lesson", "--mode", "read", "--theme", "words"]).is_err()
        );
        assert!(Cli::try_parse_from(["dicho", "lesson", "--status", "--restart"]).is_err());
        assert!(Cli::try_parse_from(["dicho", "lesson", "--status", "--practice"]).is_err());
        assert!(Cli::try_parse_from(["dicho", "lesson", "--restart", "--practice"]).is_err());
    }

    #[test]
    fn search_requires_a_query() {
        assert!(Cli::try_parse_from(["dicho", "search"]).is_err());
        assert!(Cli::try_parse_from(["dicho", "search", "un", "clavo"]).is_ok());
    }

    #[test]
    fn show_requires_an_identifier() {
        assert!(Cli::try_parse_from(["dicho", "show"]).is_err());
        assert!(Cli::try_parse_from(["dicho", "show", "refran-001"]).is_ok());
    }

    #[test]
    fn browse_filters_parse() {
        let cli = Cli::try_parse_from([
            "dicho",
            "browse",
            "--category",
            "proverb",
            "--tag",
            "time",
            "--min-difficulty",
            "0.2",
            "--max-difficulty",
            "0.8",
            "--class",
            "noun",
            "--sort",
            "length",
        ])
        .expect("filters should parse");
        let Command::Browse {
            saved,
            interactive,
            sort,
            paging,
            filters,
        } = cli.command.expect("command")
        else {
            panic!("expected browse");
        };
        assert!(!saved);
        assert!(!interactive);
        assert_eq!(sort, Sort::Length);
        assert_eq!(paging.limit, None);
        assert_eq!(paging.offset, 0);
        assert_eq!(filters.class.as_deref(), Some("noun"));
        assert_eq!(filters.category.as_deref(), Some("proverb"));
        assert_eq!(filters.tag.as_deref(), Some("time"));
        assert_eq!(filters.min_difficulty, Some(0.2));
        assert_eq!(filters.max_difficulty, Some(0.8));
    }
}
