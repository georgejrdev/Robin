//! Integration coverage for the embedded language table.

use std::collections::HashSet;

use robin_core::language;

/// The code column of SPEC Appendix A, in the order the table must keep.
const APPENDIX_A_ORDER: [&str; 159] = [
    "af", "sq", "am", "ar", "hy", "as", "ay", "az", "bm", "ba", "eu", "be", "bn", "bho", "bs",
    "bg", "yue", "ca", "ceb", "ny", "lzh", "zh-CN", "zh-TW", "cv", "co", "hr", "cs", "da", "prs",
    "dv", "doi", "nl", "mhr", "en", "eo", "et", "ee", "fo", "fj", "tl", "fi", "fr", "fr-CA", "fy",
    "gl", "ka", "de", "el", "gn", "gu", "ht", "ha", "haw", "he", "mrj", "hi", "hmn", "hu", "is",
    "ig", "ilo", "id", "ikt", "iu", "iu-Latn", "ga", "it", "ja", "jv", "kn", "kk", "km", "rw",
    "tlh-Latn", "gom", "ko", "kri", "ckb", "ku", "ky", "lo", "la", "lv", "ln", "lt", "lg", "lb",
    "mk", "mai", "mg", "ms", "ml", "mt", "mi", "mr", "mni-Mtei", "lus", "mn", "mn-Mong", "my",
    "ne", "no", "or", "om", "pap", "ps", "fa", "pl", "pt-BR", "pt-PT", "pa", "qu", "otq", "ro",
    "ru", "sm", "sa", "gd", "nso", "sr-Cyrl", "sr-Latn", "st", "sn", "sd", "si", "sk", "sl", "so",
    "es", "su", "sw", "sv", "ty", "tg", "ta", "tt", "te", "th", "bo", "ti", "to", "ts", "tr", "tk",
    "tw", "udm", "uk", "hsb", "ur", "ug", "uz", "vi", "cy", "xh", "sah", "yi", "yo", "yua", "zu",
];

/// Splits a `trans -list-all` row on runs of two or more spaces.
///
/// Single spaces belong to the data: both English names and endonyms contain
/// them. The fixture is column-aligned, so two or more spaces mark a boundary.
fn split_columns(line: &str) -> Vec<&str> {
    let mut columns = Vec::new();
    let mut start = 0;
    let mut index = 0;
    let bytes = line.as_bytes();

    while index < bytes.len() {
        if bytes[index] != b' ' || bytes.get(index + 1) != Some(&b' ') {
            index += 1;
            continue;
        }

        columns.push(line[start..index].trim_end());
        while bytes.get(index) == Some(&b' ') {
            index += 1;
        }
        start = index;
    }

    columns.push(line[start..].trim_end());
    columns
}

#[test]
fn should_match_the_committed_fixture_when_reading_the_embedded_table() {
    // Arrange
    let fixture = include_str!("../fixtures/trans-list-all.txt");
    let rows: Vec<Vec<&str>> = fixture.lines().map(split_columns).collect();

    // Assert
    assert_eq!(rows.len(), 159);
    assert!(rows.iter().all(|columns| columns.len() == 3));

    let embedded: Vec<(&str, &str, Option<&str>)> = language::all()
        .iter()
        .map(|language| {
            (
                language.code().as_str(),
                language.english_name(),
                language.native_name(),
            )
        })
        .collect();
    let expected: Vec<(&str, &str, Option<&str>)> = rows
        .iter()
        .map(|columns| (columns[0], columns[1], Some(columns[2])))
        .collect();

    assert_eq!(embedded, expected);
}

#[test]
fn should_report_159_languages_when_reading_the_embedded_table() {
    // Act
    let languages = language::all();

    // Assert
    assert_eq!(languages.len(), 159);
}

#[test]
fn should_keep_appendix_a_order_when_reading_the_embedded_table() {
    // Act
    let codes: Vec<&str> = language::all()
        .iter()
        .map(|language| language.code().as_str())
        .collect();

    // Assert
    assert_eq!(codes, APPENDIX_A_ORDER);
}

#[test]
fn should_have_no_duplicate_code_when_reading_the_embedded_table() {
    // Act
    let codes: HashSet<&str> = language::all()
        .iter()
        .map(|language| language.code().as_str())
        .collect();

    // Assert
    assert_eq!(codes.len(), 159);
}

#[test]
fn should_find_portuguese_brazilian_when_looking_up_pt_br() {
    // Act
    let found = language::find("pt-BR");

    // Assert
    let language = found.expect("pt-BR must be in the embedded table");
    assert_eq!(language.english_name(), "Portuguese (Brazilian)");
    assert_eq!(language.display(), "Portuguese (Brazilian) (pt-BR)");
}

#[test]
fn should_return_only_portuguese_brazilian_when_searching_braz() {
    // Act
    let found = language::search("braz");

    // Assert
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].code().as_str(), "pt-BR");
}
