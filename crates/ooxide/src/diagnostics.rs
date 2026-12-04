//! What a render could not represent exactly, reported once per kind.

use serde::Serialize;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Approximated, still close to the source (an `rgba()` color blended on its background).
    Info,
    /// Visibly different from the source, or dropped (a `position: absolute` box placed in the flow).
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Diagnostic {
    pub level: Level,
    /// A stable code, e.g. `layout.position` or `image.format`.
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct Diagnostics {
    seen: HashSet<(&'static str, String)>,
    list: Vec<Diagnostic>,
}

impl Diagnostics {
    pub fn info(&mut self, code: &'static str, message: impl Into<String>) {
        self.push(Level::Info, code, message.into());
    }

    pub fn warn(&mut self, code: &'static str, message: impl Into<String>) {
        self.push(Level::Warning, code, message.into());
    }

    fn push(&mut self, level: Level, code: &'static str, message: String) {
        if self.list.len() >= 200 || !self.seen.insert((code, message.clone())) {
            return;
        }
        self.list.push(Diagnostic {
            level,
            code,
            message,
        });
    }

    pub fn into_vec(self) -> Vec<Diagnostic> {
        self.list
    }

    pub fn has_warnings(&self) -> bool {
        self.list
            .iter()
            .any(|diagnostic| diagnostic.level == Level::Warning)
    }
}
