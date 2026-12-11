//! Smart details for common text (#226): a text that is one date and time, one number, one email
//! address or one file path gets read-only details in the detail panel and copy actions for the
//! parts. Each recogniser is a plain function from the text to what it is, or None, and each
//! reads the whole text: a sentence with a date in it is not a date.
//!
//! Privacy: nothing here touches the network or the file system. A path is only split into
//! parts, so whether it exists is not known here (the app looks only when the person asks to
//! reveal it), and the text of a hidden item is never passed in (the caller's job, since this
//! crate does not know which items are hidden).

pub mod email;
pub mod json;
pub mod number;
pub mod path;
pub mod time;

use jiff::tz::TimeZone;

/// Which recognisers are on (Settings → Content types → Dates, numbers and addresses).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Enabled {
    pub time: bool,
    pub number: bool,
    pub email: bool,
    pub path: bool,
}

impl Enabled {
    pub const ALL: Enabled = Enabled {
        time: true,
        number: true,
        email: true,
        path: true,
    };
}

/// What a text is, for each kind that can be read from it. A text can be more than one: ten
/// digits are a number and, by their size, a Unix time as well.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Details {
    pub time: Option<time::Moment>,
    pub number: Option<number::Number>,
    pub email: Option<email::Email>,
    pub path: Option<path::Path>,
}

impl Details {
    /// Whether nothing was recognised.
    pub fn is_empty(&self) -> bool {
        self.time.is_none() && self.number.is_none() && self.email.is_none() && self.path.is_none()
    }
}

/// The longest text looked at: the recognisers want one short line, so a long text costs one
/// comparison.
const MAX_LEN: usize = 4096;

/// What `text` is. `zone` is where a date without a zone is read, `decimal_hint` the decimal
/// separator of the interface language (it settles `1,234`). Cheap: it looks at one short line.
pub fn recognise(text: &str, zone: &TimeZone, decimal_hint: char, on: Enabled) -> Details {
    let t = text.trim();
    if t.is_empty() || t.len() > MAX_LEN || t.contains('\n') {
        return Details::default();
    }
    Details {
        time: on.time.then(|| time::parse(t, zone)).flatten(),
        number: on.number.then(|| number::parse(t, decimal_hint)).flatten(),
        email: on.email.then(|| email::parse(t)).flatten(),
        path: on.path.then(|| path::parse(t)).flatten(),
    }
}

#[cfg(test)]
mod tests;
