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
        entry("af", "Afrikaans", "Afrikaans"),
        entry("sq", "Albanian", "Shqip"),
        entry("am", "Amharic", "አማርኛ"),
        entry("ar", "Arabic", "ﺔﻴﺑﺮﻌﻟﺍ"),
        entry("hy", "Armenian", "Հայերեն"),
        entry("as", "Assamese", "অসমীয়া"),
        entry("ay", "Aymara", "Aymar aru"),
        entry("az", "Azerbaijani", "Azərbaycanca"),
        entry("bm", "Bambara", "Bamanankan"),
        entry("ba", "Bashkir", "Башҡортса"),
        entry("eu", "Basque", "Euskara"),
        entry("be", "Belarusian", "беларуская"),
        entry("bn", "Bengali", "বাংলা"),
        entry("bho", "Bhojpuri", "भोजपुरी"),
        entry("bs", "Bosnian", "Bosanski"),
        entry("bg", "Bulgarian", "български"),
        entry("yue", "Cantonese", "粵語"),
        entry("ca", "Catalan", "Català"),
        entry("ceb", "Cebuano", "Cebuano"),
        entry("ny", "Chichewa", "Nyanja"),
        entry("lzh", "Chinese (Literary)", "文言"),
        entry("zh-CN", "Chinese (Simplified)", "简体中文"),
        entry("zh-TW", "Chinese (Traditional)", "繁體中文"),
        entry("cv", "Chuvash", "Чӑвашла"),
        entry("co", "Corsican", "Corsu"),
        entry("hr", "Croatian", "Hrvatski"),
        entry("cs", "Czech", "Čeština"),
        entry("da", "Danish", "Dansk"),
        entry("prs", "Dari", "ﯼﺭﺩ"),
        entry("dv", "Dhivehi", "ހިވެދި"),
        entry("doi", "Dogri", "डोगरी"),
        entry("nl", "Dutch", "Nederlands"),
        entry("mhr", "Eastern Mari", "Олык марий"),
        entry("en", "English", "English"),
        entry("eo", "Esperanto", "Esperanto"),
        entry("et", "Estonian", "Eesti"),
        entry("ee", "Ewe", "Eʋegbe"),
        entry("fo", "Faroese", "Føroyskt"),
        entry("fj", "Fijian", "Vosa Vakaviti"),
        entry("tl", "Filipino", "Filipino"),
        entry("fi", "Finnish", "Suomi"),
        entry("fr", "French", "Français"),
        entry("fr-CA", "French (Canadian)", "Français canadien"),
        entry("fy", "Frisian", "Frysk"),
        entry("gl", "Galician", "Galego"),
        entry("ka", "Georgian", "ქართული"),
        entry("de", "German", "Deutsch"),
        entry("el", "Greek", "Ελληνικά"),
        entry("gn", "Guarani", "Avañe'ẽ"),
        entry("gu", "Gujarati", "ગુજરાતી"),
        entry("ht", "Haitian Creole", "Kreyòl Ayisyen"),
        entry("ha", "Hausa", "Hausa"),
        entry("haw", "Hawaiian", "ʻŌlelo Hawaiʻi"),
        entry("he", "Hebrew", "תירִבְעִ"),
        entry("mrj", "Hill Mari", "Кырык мары"),
        entry("hi", "Hindi", "हिन्दी"),
        entry("hmn", "Hmong", "Hmoob"),
        entry("hu", "Hungarian", "Magyar"),
        entry("is", "Icelandic", "Íslenska"),
        entry("ig", "Igbo", "Igbo"),
        entry("ilo", "Ilocano", "Ilokano"),
        entry("id", "Indonesian", "Bahasa Indonesia"),
        entry("ikt", "Inuinnaqtun", "Inuinnaqtun"),
        entry("iu", "Inuktitut", "ᐃᓄᒃᑎᑐᑦ"),
        entry("iu-Latn", "Inuktitut (Latin)", "Inuktitut"),
        entry("ga", "Irish", "Gaeilge"),
        entry("it", "Italian", "Italiano"),
        entry("ja", "Japanese", "日本語"),
        entry("jv", "Javanese", "Basa Jawa"),
        entry("kn", "Kannada", "ಕನ್ನಡ"),
        entry("kk", "Kazakh", "Қазақ тілі"),
        entry("km", "Khmer", "ភាសាខ្មែរ"),
        entry("rw", "Kinyarwanda", "Ikinyarwanda"),
        entry("tlh-Latn", "Klingon", "tlhIngan Hol"),
        entry("gom", "Konkani", "कोंकणी"),
        entry("ko", "Korean", "한국어"),
        entry("kri", "Krio", "Krio"),
        entry("ckb", "Kurdish (Central)", "ﯽﻧﺍﺭﯚﺳ"),
        entry("ku", "Kurdish (Northern)", "Kurmancî"),
        entry("ky", "Kyrgyz", "Кыргызча"),
        entry("lo", "Lao", "ລາວ"),
        entry("la", "Latin", "Latina"),
        entry("lv", "Latvian", "Latviešu"),
        entry("ln", "Lingala", "Lingála"),
        entry("lt", "Lithuanian", "Lietuvių"),
        entry("lg", "Luganda", "Luganda"),
        entry("lb", "Luxembourgish", "Lëtzebuergesch"),
        entry("mk", "Macedonian", "Македонски"),
        entry("mai", "Maithili", "मैथिली"),
        entry("mg", "Malagasy", "Malagasy"),
        entry("ms", "Malay", "Bahasa Melayu"),
        entry("ml", "Malayalam", "മലയാളം"),
        entry("mt", "Maltese", "Malti"),
        entry("mi", "Maori", "Māori"),
        entry("mr", "Marathi", "मराठी"),
        entry("mni-Mtei", "Meiteilon", "ꯃꯤꯇꯩꯂꯣꯟ"),
        entry("lus", "Mizo", "Mizo ṭawng"),
        entry("mn", "Mongolian", "Монгол"),
        entry("mn-Mong", "Mongolian (Traditional)", "ᠮᠣᠩᠭᠣᠯ"),
        entry("my", "Myanmar", "မြန်မာစာ"),
        entry("ne", "Nepali", "नेपाली"),
        entry("no", "Norwegian", "Norsk"),
        entry("or", "Odia", "ଓଡ଼ିଆ"),
        entry("om", "Oromo", "Afaan Oromoo"),
        entry("pap", "Papiamento", "Papiamentu"),
        entry("ps", "Pashto", "ﻮﺘښﭘ"),
        entry("fa", "Persian", "ﯽﺳﺭﺎﻓ"),
        entry("pl", "Polish", "Polski"),
        entry("pt-BR", "Portuguese (Brazilian)", "Português Brasileiro"),
        entry("pt-PT", "Portuguese (European)", "Português Europeu"),
        entry("pa", "Punjabi", "ਪੰਜਾਬੀ"),
        entry("qu", "Quechua", "Runasimi"),
        entry("otq", "Querétaro Otomi", "Hñąñho"),
        entry("ro", "Romanian", "Română"),
        entry("ru", "Russian", "Русский"),
        entry("sm", "Samoan", "Gagana Sāmoa"),
        entry("sa", "Sanskrit", "संस्कृतम्"),
        entry("gd", "Scots Gaelic", "Gàidhlig"),
        entry("nso", "Sepedi", "Sepedi"),
        entry("sr-Cyrl", "Serbian (Cyrillic)", "Српски"),
        entry("sr-Latn", "Serbian (Latin)", "Srpski"),
        entry("st", "Sesotho", "Sesotho"),
        entry("sn", "Shona", "chiShona"),
        entry("sd", "Sindhi", "ﻱﮅﻨﺳ"),
        entry("si", "Sinhala", "සිංහල"),
        entry("sk", "Slovak", "Slovenčina"),
        entry("sl", "Slovenian", "Slovenščina"),
        entry("so", "Somali", "Soomaali"),
        entry("es", "Spanish", "Español"),
        entry("su", "Sundanese", "Basa Sunda"),
        entry("sw", "Swahili", "Kiswahili"),
        entry("sv", "Swedish", "Svenska"),
        entry("ty", "Tahitian", "Reo Tahiti"),
        entry("tg", "Tajik", "Тоҷикӣ"),
        entry("ta", "Tamil", "தமிழ்"),
        entry("tt", "Tatar", "татарча"),
        entry("te", "Telugu", "తెలుగు"),
        entry("th", "Thai", "ไทย"),
        entry("bo", "Tibetan", "བོད་ཡིག"),
        entry("ti", "Tigrinya", "ትግርኛ"),
        entry("to", "Tongan", "Lea faka-Tonga"),
        entry("ts", "Tsonga", "Xitsonga"),
        entry("tr", "Turkish", "Türkçe"),
        entry("tk", "Turkmen", "Türkmen"),
        entry("tw", "Twi", "Twi"),
        entry("udm", "Udmurt", "Удмурт"),
        entry("uk", "Ukrainian", "Українська"),
        entry("hsb", "Upper Sorbian", "Hornjoserbšćina"),
        entry("ur", "Urdu", "ﻭﺩُﺭﺍُ"),
        entry("ug", "Uyghur", "ﻰﻠﯩﺗ ﺭﯘﻐﻳﯘﺋ"),
        entry("uz", "Uzbek", "Oʻzbek tili"),
        entry("vi", "Vietnamese", "Tiếng Việt"),
        entry("cy", "Welsh", "Cymraeg"),
        entry("xh", "Xhosa", "isiXhosa"),
        entry("sah", "Yakut", "Sakha"),
        entry("yi", "Yiddish", "שידיִי"),
        entry("yo", "Yoruba", "Yorùbá"),
        entry("yua", "Yucatec Maya", "Màaya T'àan"),
        entry("zu", "Zulu", "isiZulu"),
    ]
}

fn entry(code: &'static str, english_name: &'static str, native_name: &'static str) -> Language {
    Language {
        code: LanguageCode::parse(code).expect("the embedded table holds only valid codes"),
        english_name,
        native_name: Some(native_name),
    }
}
