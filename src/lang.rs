//! Interface language. English is the default; Vietnamese is one key away.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(true);

pub fn en() -> bool {
    FORCED
        .with(|cell| cell.get())
        .unwrap_or_else(|| ENGLISH.load(Ordering::Relaxed))
}

pub fn set_en(english: bool) {
    ENGLISH.store(english, Ordering::Relaxed);
}

/// 0 for Vietnamese, 1 for English: an index into `[vi, en]` pairs.
pub fn idx() -> usize {
    usize::from(en())
}

pub fn code() -> &'static str {
    if en() { "en" } else { "vi" }
}

/// `tr!(vietnamese, english)`: evaluates only the branch for the current language.
macro_rules! tr {
    ($vi:expr, $en:expr $(,)?) => {
        if $crate::lang::en() { $en } else { $vi }
    };
}

/// `bi!(expr)`: evaluates `expr` once per language into a `lang::Text`.
macro_rules! bi {
    ($text:expr) => {
        $crate::lang::Text {
            vi: $crate::lang::force(false, || ::std::string::String::from($text)),
            en: $crate::lang::force(true, || ::std::string::String::from($text)),
        }
    };
}

thread_local! {
    /// While set, `en()` answers this instead of the player's choice.
    static FORCED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` as if the interface were in English (`true`) or Vietnamese.
pub fn force<T>(english: bool, f: impl FnOnce() -> T) -> T {
    let before = FORCED.with(|cell| cell.replace(Some(english)));
    let value = f();
    FORCED.with(|cell| cell.set(before));
    value
}

/// Text kept in both languages, shown in the current one. Journal lines and
/// payment reasons use it so switching language retranslates the whole log.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Text {
    pub vi: String,
    pub en: String,
}

impl Text {
    pub fn get(&self) -> &str {
        if en() { &self.en } else { &self.vi }
    }

    pub fn is_empty(&self) -> bool {
        self.vi.is_empty() && self.en.is_empty()
    }
}

impl std::ops::Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        self.get()
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.get())
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        Self {
            vi: text.to_owned(),
            en: text.to_owned(),
        }
    }
}

impl From<String> for Text {
    fn from(text: String) -> Self {
        Self {
            vi: text.clone(),
            en: text,
        }
    }
}

impl<'de> serde::Deserialize<'de> for Text {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Binary network frames always carry both languages.
        if !deserializer.is_human_readable() {
            #[derive(serde::Deserialize)]
            struct Both {
                vi: String,
                en: String,
            }
            let Both { vi, en } = Both::deserialize(deserializer)?;
            return Ok(Self { vi, en });
        }
        // Older saves and browser saves hold a single (Vietnamese) string.
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Wire {
            One(String),
            Both { vi: String, en: String },
        }
        Ok(match Wire::deserialize(deserializer)? {
            Wire::One(text) => text.into(),
            Wire::Both { vi, en } => Self { vi, en },
        })
    }
}
