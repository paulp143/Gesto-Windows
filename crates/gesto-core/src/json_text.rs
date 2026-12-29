//! Changes single values in the text of a JSON file and keeps every other byte: the order of the
//! keys, unknown keys, white space and line endings.

use std::ops::Range;

use serde_json::Value;

/// One step from the top of the file to a value inside it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Step<'a> {
    /// The member of an object with this name. Of repeated names the last one counts, as it does
    /// for `serde_json`.
    Key(&'a str),
    /// The item of an array at this position.
    Index(usize),
}

/// The text of a JSON file with an object on top. A byte order mark is part of the text.
///
/// Every change walks through the text from the top, so a position is never out of date.
#[derive(Clone, Debug)]
pub(crate) struct JsonText {
    text: String,
}

impl JsonText {
    /// `None` unless `text` is valid JSON with an object on top.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let body = text.strip_prefix('\u{FEFF}').unwrap_or(text);
        let value: Value = serde_json::from_str(body).ok()?;
        value.is_object().then(|| Self {
            text: text.to_owned(),
        })
    }

    /// Sets the value at `path`, which has at least one step. What is missing on the way is
    /// created, and a value on the way that is not an object is replaced by one. A new member goes
    /// first in its object. An item that does not exist changes nothing.
    pub(crate) fn set(&mut self, path: &[Step<'_>], value: &Value) {
        let mut span = self.root();
        for (depth, step) in path.iter().enumerate() {
            match *step {
                Step::Key(name) => {
                    if self.text.as_bytes().get(span.start) != Some(&b'{') {
                        self.replace(span, &nested(&path[depth..], value));
                        return;
                    }
                    match member(&self.text, &span, name) {
                        Some(found) => span = found,
                        None => {
                            self.insert_first(&span, name, &nested(&path[depth + 1..], value));
                            return;
                        }
                    }
                }
                Step::Index(index) => match items(&self.text, &span).into_iter().nth(index) {
                    Some(found) => span = found,
                    None => return,
                },
            }
        }
        self.replace(span, &value.to_string());
    }

    /// Removes the member or the item at `path` with its comma. Repeated members all go. What
    /// does not exist changes nothing.
    pub(crate) fn remove(&mut self, path: &[Step<'_>]) {
        let Some((last, parent)) = path.split_last() else {
            return;
        };
        loop {
            let Some(container) = self.find(parent) else {
                return;
            };
            let (spans, found) = match *last {
                Step::Key(name) => {
                    let members = members(&self.text, &container);
                    let found = members.iter().position(|member| member.name == name);
                    let spans: Vec<Range<usize>> = members
                        .into_iter()
                        .map(|member| member.start..member.value.end)
                        .collect();
                    (spans, found)
                }
                Step::Index(index) => {
                    let spans = items(&self.text, &container);
                    let found = (index < spans.len()).then_some(index);
                    (spans, found)
                }
            };
            let Some(found) = found else {
                return;
            };
            let cut = match (spans.get(found + 1), found.checked_sub(1)) {
                (Some(next), _) => spans[found].start..next.start,
                (None, Some(previous)) => spans[previous].end..spans[found].end,
                (None, None) => spans[found].clone(),
            };
            self.replace(cut, "");
            if matches!(last, Step::Index(_)) {
                return;
            }
        }
    }

    /// Adds `value` at the end of the array at `path`, on a line of its own if the first item has
    /// one. Anything but an array there is replaced by one.
    pub(crate) fn push(&mut self, path: &[Step<'_>], value: &Value) {
        let array = self
            .find(path)
            .filter(|span| self.text.as_bytes().get(span.start) == Some(&b'['));
        let Some(array) = array else {
            self.set(path, &Value::Array(vec![value.clone()]));
            return;
        };
        let items = items(&self.text, &array);
        match (items.first(), items.last()) {
            (Some(first), Some(last)) => {
                let lead = self
                    .text
                    .get(array.start + 1..first.start)
                    .unwrap_or_default();
                let item = format!(",{lead}{value}");
                self.text.insert_str(last.end, &item);
            }
            _ => self.replace(array, &format!("[{value}]")),
        }
    }

    /// Where the value at `path` stands, `None` if there is none.
    fn find(&self, path: &[Step<'_>]) -> Option<Range<usize>> {
        path.iter().try_fold(self.root(), |span, step| match *step {
            Step::Key(name) => member(&self.text, &span, name),
            Step::Index(index) => items(&self.text, &span).into_iter().nth(index),
        })
    }

    /// The complete text.
    pub(crate) fn into_text(self) -> String {
        self.text
    }

    /// Where the object on top stands.
    fn root(&self) -> Range<usize> {
        let mark = if self.text.starts_with('\u{FEFF}') {
            '\u{FEFF}'.len_utf8()
        } else {
            0
        };
        let start = skip_space(&self.text, mark);
        start..value_end(&self.text, start)
    }

    fn replace(&mut self, span: Range<usize>, new: &str) {
        self.text.replace_range(span, new);
    }

    /// Puts a member in front of the others of `object`. It gets a line of its own if the first
    /// member has one.
    fn insert_first(&mut self, object: &Range<usize>, name: &str, value: &str) {
        let inside = object.start + 1;
        let first = skip_space(&self.text, inside);
        let space = self.text.get(inside..first).unwrap_or_default();
        let is_empty = self.text.as_bytes().get(first) == Some(&b'}');
        let lead = match (space.contains('\n'), is_empty) {
            (true, true) => "\n  ",
            (true, false) => space,
            (false, _) => "",
        };
        let separator = if is_empty { "" } else { "," };
        let member = format!("{lead}{}: {value}{separator}", quoted(name));
        self.text.insert_str(inside, &member);
    }
}

/// A member of an object.
struct Member {
    /// The name with its escapes resolved.
    name: String,
    /// Where the name begins, at its opening quote.
    start: usize,
    /// Where the value stands.
    value: Range<usize>,
}

/// The members of the object at `object`, in file order. Any other value has none.
fn members(text: &str, object: &Range<usize>) -> Vec<Member> {
    let mut found = Vec::new();
    if text.as_bytes().get(object.start) != Some(&b'{') {
        return found;
    }
    let mut at = object.start + 1;
    loop {
        at = skip_space(text, at);
        // Anything but a name is the closing brace.
        if text.as_bytes().get(at) != Some(&b'"') {
            return found;
        }
        let name_start = at;
        let name_end = string_end(text, at);
        let name = text
            .get(at..name_end)
            .and_then(|name| serde_json::from_str::<String>(name).ok())
            .unwrap_or_default();
        let colon = skip_space(text, name_end);
        let start = skip_space(text, colon + 1);
        let end = value_end(text, start);
        found.push(Member {
            name,
            start: name_start,
            value: start..end,
        });
        at = skip_space(text, end);
        if text.as_bytes().get(at) == Some(&b',') {
            at += 1;
        }
    }
}

/// The items of the array at `array`. Any other value has none.
fn items(text: &str, array: &Range<usize>) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    if text.as_bytes().get(array.start) != Some(&b'[') {
        return found;
    }
    let mut at = array.start + 1;
    loop {
        at = skip_space(text, at);
        if matches!(text.as_bytes().get(at), None | Some(b']')) {
            return found;
        }
        let end = value_end(text, at);
        found.push(at..end);
        at = skip_space(text, end);
        if text.as_bytes().get(at) == Some(&b',') {
            at += 1;
        }
    }
}

/// Where the value of the last member called `name` stands.
fn member(text: &str, object: &Range<usize>, name: &str) -> Option<Range<usize>> {
    members(text, object)
        .into_iter()
        .rfind(|member| member.name == name)
        .map(|member| member.value)
}

/// The first position from `at` on that is not white space.
fn skip_space(text: &str, mut at: usize) -> usize {
    while matches!(text.as_bytes().get(at), Some(b' ' | b'\t' | b'\n' | b'\r')) {
        at += 1;
    }
    at
}

/// The position after the closing quote of the string that begins at `start`.
fn string_end(text: &str, start: usize) -> usize {
    let mut at = start + 1;
    loop {
        match text.as_bytes().get(at) {
            None => return text.len(),
            Some(b'"') => return at + 1,
            // The next character is escaped, so a quote there does not end the string.
            Some(b'\\') => at += 2,
            Some(_) => at += 1,
        }
    }
}

/// The position after the value that begins at `start`.
fn value_end(text: &str, start: usize) -> usize {
    let mut depth = 0_usize;
    let mut at = start;
    loop {
        match text.as_bytes().get(at) {
            None => return text.len(),
            Some(b'"') => {
                at = string_end(text, at);
                if depth == 0 {
                    return at;
                }
            }
            Some(b'{' | b'[') => {
                depth += 1;
                at += 1;
            }
            Some(b'}' | b']') => {
                // The end of the container around a number or a word.
                if depth == 0 {
                    return at;
                }
                depth -= 1;
                at += 1;
                if depth == 0 {
                    return at;
                }
            }
            Some(b',' | b' ' | b'\t' | b'\n' | b'\r') if depth == 0 => return at,
            Some(_) => at += 1,
        }
    }
}

/// `value` inside the objects and arrays that `path` names, as JSON text.
fn nested(path: &[Step<'_>], value: &Value) -> String {
    path.iter()
        .rev()
        .fold(value.to_string(), |inner, step| match *step {
            Step::Key(name) => format!("{{{}: {inner}}}", quoted(name)),
            Step::Index(_) => format!("[{inner}]"),
        })
}

/// `text` as a JSON string.
fn quoted(text: &str) -> String {
    Value::from(text).to_string()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn set(text: &str, path: &[&str], value: Value) -> String {
        let steps: Vec<Step<'_>> = path.iter().map(|name| Step::Key(name)).collect();
        let mut json = JsonText::parse(text).expect("the text is a JSON object");
        json.set(&steps, &value);
        json.into_text()
    }

    #[test]
    fn only_an_object_on_top_is_accepted() {
        for text in ["", "[]", "null", "{", "{} x", "{\"a\": 1,}"] {
            assert!(JsonText::parse(text).is_none(), "{text}");
        }
        for text in ["{}", " {\"a\": 1} \n", "\u{FEFF}{}"] {
            assert!(JsonText::parse(text).is_some(), "{text}");
        }
    }

    #[test]
    fn existing_value_is_replaced_and_the_rest_stays() {
        assert_eq!(
            set("{ \"a\" : [1, 2] ,\r\n\t\"b\":2}", &["a"], json!(true)),
            "{ \"a\" : true ,\r\n\t\"b\":2}"
        );
        assert_eq!(set("{\"a\":1}", &["a"], json!(2)), "{\"a\":2}");
    }

    #[test]
    fn braces_and_quotes_in_strings_do_not_mislead() {
        assert_eq!(
            set(
                r#"{"x": "}],{\"a\": 1", "a": {"b": "]\\"}, "c": 3}"#,
                &["a"],
                json!(null)
            ),
            r#"{"x": "}],{\"a\": 1", "a": null, "c": 3}"#
        );
    }

    #[test]
    fn text_outside_ascii_is_kept() {
        assert_eq!(
            set("{\"ü\": \"Größe\", \"a\": 1}", &["a"], json!("ä")),
            "{\"ü\": \"Größe\", \"a\": \"ä\"}"
        );
    }

    #[test]
    fn new_member_goes_first_and_takes_over_the_line_break() {
        assert_eq!(set("{}", &["a"], json!(1)), "{\"a\": 1}");
        assert_eq!(set("{\n}\n", &["a"], json!(1)), "{\n  \"a\": 1\n}\n");
        assert_eq!(set("{\"b\": 2}", &["a"], json!(1)), "{\"a\": 1,\"b\": 2}");
        assert_eq!(
            set("{\r\n    \"b\": 2\r\n}", &["a"], json!(1)),
            "{\r\n    \"a\": 1,\r\n    \"b\": 2\r\n}"
        );
    }

    #[test]
    fn nested_value_is_changed_in_place() {
        assert_eq!(
            set(
                "{\"look\": {\"color\": \"accent\", \"width\": 4}}",
                &["look", "width"],
                json!(7)
            ),
            "{\"look\": {\"color\": \"accent\", \"width\": 7}}"
        );
        assert_eq!(
            set(
                "{\"look\": {\"color\": \"accent\"}}",
                &["look", "width"],
                json!(7)
            ),
            "{\"look\": {\"width\": 7,\"color\": \"accent\"}}"
        );
    }

    #[test]
    fn missing_or_unusable_way_is_built() {
        assert_eq!(
            set("{}", &["look", "width"], json!(7)),
            "{\"look\": {\"width\": 7}}"
        );
        assert_eq!(
            set("{\"look\": null}", &["look", "width"], json!(7)),
            "{\"look\": {\"width\": 7}}"
        );
    }

    fn removed(text: &str, path: &[Step<'_>]) -> String {
        let mut json = JsonText::parse(text).expect("the text is a JSON object");
        json.remove(path);
        json.into_text()
    }

    fn pushed(text: &str, path: &[Step<'_>], value: Value) -> String {
        let mut json = JsonText::parse(text).expect("the text is a JSON object");
        json.push(path, &value);
        json.into_text()
    }

    #[test]
    fn items_are_removed_with_one_comma() {
        let text = "{\"a\": [1, \"],\", [3]]}";
        let item = |index| [Step::Key("a"), Step::Index(index)];

        assert_eq!(removed(text, &item(0)), "{\"a\": [\"],\", [3]]}");
        assert_eq!(removed(text, &item(1)), "{\"a\": [1, [3]]}");
        assert_eq!(removed(text, &item(2)), "{\"a\": [1, \"],\"]}");
        assert_eq!(removed("{\"a\": [ 1 ]}", &item(0)), "{\"a\": [  ]}");
    }

    #[test]
    fn members_are_removed_with_every_repetition() {
        assert_eq!(
            removed("{\"a\": 1, \"b\": 2, \"a\": 3}", &[Step::Key("a")]),
            "{\"b\": 2}"
        );
        assert_eq!(removed("{\"a\": 1}", &[Step::Key("a")]), "{}");
    }

    #[test]
    fn removing_what_is_missing_changes_nothing() {
        let text = "{\"a\": [1]}";

        for path in [
            vec![Step::Key("b")],
            vec![Step::Key("a"), Step::Index(1)],
            vec![Step::Key("a"), Step::Key("x")],
            vec![Step::Key("b"), Step::Index(0)],
        ] {
            assert_eq!(removed(text, &path), text, "{path:?}");
        }
    }

    #[test]
    fn pushed_item_takes_over_the_line_break() {
        let path = [Step::Key("a")];

        assert_eq!(pushed("{\"a\": [1]}", &path, json!(2)), "{\"a\": [1,2]}");
        assert_eq!(
            pushed("{\"a\": [\r\n    1\r\n  ]}", &path, json!(2)),
            "{\"a\": [\r\n    1,\r\n    2\r\n  ]}"
        );
        assert_eq!(pushed("{\"a\": [ ]}", &path, json!(2)), "{\"a\": [2]}");
    }

    #[test]
    fn pushing_into_what_is_no_array_starts_one() {
        let path = [Step::Key("a")];

        assert_eq!(pushed("{}", &path, json!(2)), "{\"a\": [2]}");
        assert_eq!(pushed("{\"a\": null}", &path, json!(2)), "{\"a\": [2]}");
        assert_eq!(pushed("{\"a\": 5}", &path, json!(2)), "{\"a\": [2]}");
    }

    #[test]
    fn value_inside_an_item_is_set() {
        let mut json = JsonText::parse("{\"a\": [{\"b\": 1}, {\"b\": 2}]}").expect("an object");

        json.set(&[Step::Key("a"), Step::Index(1), Step::Key("b")], &json!(7));
        json.set(&[Step::Key("a"), Step::Index(5), Step::Key("b")], &json!(9));

        assert_eq!(json.into_text(), "{\"a\": [{\"b\": 1}, {\"b\": 7}]}");
    }
}
