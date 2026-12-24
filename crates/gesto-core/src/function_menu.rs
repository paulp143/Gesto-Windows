use serde_json::Value;

use crate::profile::{decode_shortcut, trim, wrong_type};
use crate::{KeyCombination, ProfileError, ProfileErrorReason, ProfileSection};

/// More entries of one menu are ignored.
const MAXIMUM_ENTRIES: usize = 20;
/// Longer titles are cut.
const MAXIMUM_TITLE_LENGTH: usize = 100;
/// Bounds how much of a title is read, before it is trimmed and cut.
const MAXIMUM_TITLE_SCALARS: usize = 256;
const MAXIMUM_ICON_LENGTH: usize = 64;

/// The characters of the general category `Cf` (format) in Unicode 17.0.0, which `std` cannot
/// test for. Generated with Python's `unicodedata`.
const FORMAT_CHARACTERS: [(char, char); 21] = [
    ('\u{00AD}', '\u{00AD}'),
    ('\u{0600}', '\u{0605}'),
    ('\u{061C}', '\u{061C}'),
    ('\u{06DD}', '\u{06DD}'),
    ('\u{070F}', '\u{070F}'),
    ('\u{0890}', '\u{0891}'),
    ('\u{08E2}', '\u{08E2}'),
    ('\u{180E}', '\u{180E}'),
    ('\u{200B}', '\u{200F}'),
    ('\u{202A}', '\u{202E}'),
    ('\u{2060}', '\u{2064}'),
    ('\u{2066}', '\u{206F}'),
    ('\u{FEFF}', '\u{FEFF}'),
    ('\u{FFF9}', '\u{FFFB}'),
    ('\u{110BD}', '\u{110BD}'),
    ('\u{110CD}', '\u{110CD}'),
    ('\u{13430}', '\u{1343F}'),
    ('\u{1BCA0}', '\u{1BCA3}'),
    ('\u{1D173}', '\u{1D17A}'),
    ('\u{E0001}', '\u{E0001}'),
    ('\u{E0020}', '\u{E007F}'),
];

/// One row of an app's function menu.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionMenuEntry {
    /// Trimmed, never empty.
    pub title: String,
    /// Symbol name of the icon, if any.
    pub icon: Option<String>,
    /// The shortcut the entry sends.
    pub keys: KeyCombination,
}

/// Decodes the optional `menu` of a profile. A problem here never rejects the file.
///
/// The menu is `None` if the value is absent, `null` or not an array, and also for a non-empty
/// array without any valid entry, so that a typo does not switch the menu off.
pub(crate) fn decode(value: Option<&Value>) -> (Option<Vec<FunctionMenuEntry>>, Vec<ProfileError>) {
    let error = |entry_index, reason| ProfileError {
        section: ProfileSection::Menu,
        entry_index,
        reason,
    };
    let items = match value {
        None | Some(Value::Null) => return (None, Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => {
            let reason = wrong_type("menu", "an array of objects");
            return (None, vec![error(None, reason)]);
        }
    };

    let mut entries = Vec::new();
    let mut errors = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if index == MAXIMUM_ENTRIES {
            let reason = ProfileErrorReason::TooManyMenuEntries {
                maximum: MAXIMUM_ENTRIES,
            };
            errors.push(error(Some(index), reason));
            break;
        }
        match decode_entry(item) {
            Ok(entry) => entries.push(entry),
            Err(reason) => errors.push(error(Some(index), reason)),
        }
    }
    let menu = (!entries.is_empty() || items.is_empty()).then_some(entries);
    (menu, errors)
}

/// Checks one entry in schema order (object, title, icon, shortcut) and stops at the first problem.
fn decode_entry(item: &Value) -> Result<FunctionMenuEntry, ProfileErrorReason> {
    use ProfileErrorReason as Reason;

    let fields = item.as_object().ok_or(Reason::InvalidEntry)?;

    let title = fields
        .get("title")
        .ok_or(Reason::MissingField("title"))?
        .as_str()
        .ok_or_else(|| wrong_type("title", "a string"))?;
    let title = sanitized_title(title);
    if title.is_empty() {
        return Err(Reason::MissingTitle);
    }

    let icon = match fields.get("icon") {
        None | Some(Value::Null) => None,
        Some(Value::String(icon)) => Some(trim(icon))
            .filter(|icon| is_symbol_name(icon))
            .map(str::to_owned),
        Some(_) => return Err(wrong_type("icon", "a string")),
    };

    let keys = decode_shortcut(fields.get("shortcut"))?;
    Ok(FunctionMenuEntry { title, icon, keys })
}

/// The title without control and format characters, trimmed and cut. Tabs, line breaks and line
/// separators become spaces. The zero width joiner and non-joiner stay, because emoji and some
/// scripts need them.
///
/// One accepted deviation from Gesto: the final cut counts Unicode scalars, Gesto counts
/// grapheme clusters, which `std` cannot do.
fn sanitized_title(raw: &str) -> String {
    let kept: String = raw
        .chars()
        .filter_map(|character| match character {
            '\t' | '\n' | '\r' | '\u{2028}' | '\u{2029}' => Some(' '),
            '\u{200C}' | '\u{200D}' => Some(character),
            _ if character.is_control() || is_format(character) => None,
            _ => Some(character),
        })
        .take(MAXIMUM_TITLE_SCALARS)
        .collect();
    trim(&kept).chars().take(MAXIMUM_TITLE_LENGTH).collect()
}

fn is_format(character: char) -> bool {
    FORMAT_CHARACTERS
        .iter()
        .any(|&(first, last)| (first..=last).contains(&character))
}

/// ASCII letters, digits, `.` and `_` only, so an icon can never carry spaces or markup.
fn is_symbol_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAXIMUM_ICON_LENGTH
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'_')
}
