#!/usr/bin/env bash
# Regenerates crates/core/src/language/table.rs from the committed
# `trans -list-all` fixture (SPEC D59, AC-24).
#
# Run from anywhere: the script resolves the repository root itself.
# The fixture is the only input; no language data is ever typed by hand.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fixture="$root/crates/core/fixtures/trans-list-all.txt"
output="$root/crates/core/src/language/table.rs"
expected=159

if [[ ! -f "$fixture" ]]; then
    echo "missing fixture: $fixture" >&2
    exit 1
fi

count="$(wc -l < "$fixture" | tr -d ' ')"
if [[ "$count" -ne "$expected" ]]; then
    echo "fixture has $count lines, expected $expected" >&2
    exit 1
fi

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT

{
    cat <<'RUST'
//! The embedded language table (SPEC Appendix A).
//!
//! GENERATED FILE — do not edit by hand. Regenerate with
//! `scripts/generate-language-table.sh`; the only input is the committed
//! fixture `crates/core/fixtures/trans-list-all.txt` (SPEC D59, AC-24).
//!
//! Order is the order `trans -list-all` reports. The native name is indexed
//! for search but never rendered (SPEC D61, D66).

use std::sync::LazyLock;

use super::{Language, LanguageCode};

/// Every language reported by `trans -list-all`, in the tool's own order.
///
/// Read it through [`all`], which returns the table as a static slice. The
/// table is built once, on first access, because each code owns its `String`.
pub static LANGUAGES: LazyLock<Vec<Language>> = LazyLock::new(build);

/// Folded search keys, one per language, in table order.
///
/// Folding the haystack once keeps the per-keystroke filter allocation-free
/// for everything except the needle (SPEC D66, R24).
static SEARCH_KEYS: LazyLock<Vec<SearchKeys>> =
    LazyLock::new(|| LANGUAGES.iter().map(SearchKeys::from_language).collect());

/// Returns the embedded table.
pub fn all() -> &'static [Language] {
    LANGUAGES.as_slice()
}

/// Returns the language used as the source when the user has not chosen one:
/// English (`en`).
pub fn default_source() -> &'static Language {
    default("en")
}

/// Returns the language used as the target when the user has not chosen one:
/// Portuguese (Brazilian) (`pt-BR`).
pub fn default_target() -> &'static Language {
    default("pt-BR")
}

/// Finds a language by its code, exactly as `trans` spells it.
///
/// The match is case-sensitive: `pt-BR` matches, `pt-br` does not (SPEC D67).
pub fn find(code: &str) -> Option<&'static Language> {
    all()
        .iter()
        .find(|language| language.code().as_str() == code)
}

/// Returns the languages whose code, English name, or native name contains the
/// needle, ignoring case and diacritics.
///
/// The result keeps table order. An empty needle matches every language.
pub fn search(needle: &str) -> Vec<&'static Language> {
    let needle = fold(needle);

    LANGUAGES
        .iter()
        .zip(SEARCH_KEYS.iter())
        .filter(|(_, keys)| keys.matches(&needle))
        .map(|(language, _)| language)
        .collect()
}

fn default(code: &str) -> &'static Language {
    find(code).expect("the embedded table must contain the default languages")
}

struct SearchKeys {
    code: String,
    english: String,
    native: Option<String>,
}

impl SearchKeys {
    fn from_language(language: &Language) -> Self {
        Self {
            code: fold(language.code().as_str()),
            english: fold(language.english_name()),
            native: language.native_name().map(fold),
        }
    }

    fn matches(&self, needle: &str) -> bool {
        self.code.contains(needle)
            || self.english.contains(needle)
            || self
                .native
                .as_deref()
                .is_some_and(|name| name.contains(needle))
    }
}

fn fold(input: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    use unicode_normalization::char::is_combining_mark;

    input
        .nfkd()
        .filter(|character| !is_combining_mark(*character))
        .collect::<String>()
        .to_lowercase()
}

fn build() -> Vec<Language> {
    vec![
RUST

    awk -v expected="$expected" '
        function escape(value) {
            gsub(/\\/, "\\\\", value)
            gsub(/"/, "\\\"", value)
            return value
        }
        {
            line = $0
            gsub(/  +/, "\t", line)
            fields = split(line, part, "\t")
            if (fields != 3) {
                printf "line %d: expected 3 fields, got %d: %s\n", NR, fields, $0 > "/dev/stderr"
                failed = 1
                exit 1
            }
            code = part[1]
            english = part[2]
            native = part[3]
            gsub(/^[ \t]+|[ \t]+$/, "", code)
            gsub(/^[ \t]+|[ \t]+$/, "", english)
            gsub(/^[ \t]+|[ \t]+$/, "", native)
            printf "        entry(\"%s\", \"%s\", \"%s\"),\n",
                escape(code), escape(english), escape(native)
        }
        END {
            if (failed) exit 1
            if (NR != expected) {
                printf "expected %d entries, got %d\n", expected, NR > "/dev/stderr"
                exit 1
            }
        }
    ' "$fixture"

    cat <<'RUST'
    ]
}

fn entry(code: &'static str, english_name: &'static str, native_name: &'static str) -> Language {
    Language {
        code: LanguageCode::parse(code).expect("the embedded table holds only valid codes"),
        english_name,
        native_name: Some(native_name),
    }
}
RUST
} > "$tmp"

mv "$tmp" "$output"
trap - EXIT
echo "wrote ${output#"$root"/} from ${fixture#"$root"/} ($count languages)"
