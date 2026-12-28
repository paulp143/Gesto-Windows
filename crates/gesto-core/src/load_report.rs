use std::fmt;

use crate::ProfileErrorReason;

/// Most lines a report has, the last one counting the problems that did not fit.
const MAXIMUM_LINES: usize = 200;

/// One problem found while loading a file. It names the file, the place and the reason. It never
/// carries a value from the file, so the report cannot leak what the user typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The file, such as `settings.json` or `profiles/work.json`.
    pub file: String,
    /// The place in the file, such as `globalBindingOverrides[2]`.
    pub place: String,
    /// What is wrong, in English.
    pub reason: String,
}

impl Problem {
    /// Creates a problem.
    pub fn new(
        file: impl Into<String>,
        place: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            file: file.into(),
            place: place.into(),
            reason: reason.into(),
        }
    }
}

/// Everything that was skipped, replaced or ignored while loading. Written as text next to the
/// settings, one line per problem.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadReport {
    problems: Vec<Problem>,
}

impl LoadReport {
    /// Creates a report of `problems`, in the order they were found.
    pub fn new(problems: Vec<Problem>) -> Self {
        Self { problems }
    }

    /// The problems, in the order they were found.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }
}

impl fmt::Display for LoadReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines = self.problems.len();
        let shown = if lines > MAXIMUM_LINES {
            MAXIMUM_LINES - 1
        } else {
            lines
        };
        for problem in &self.problems[..shown] {
            writeln!(
                formatter,
                "{}: {}: {}",
                problem.file, problem.place, problem.reason
            )?;
        }
        if shown < lines {
            writeln!(formatter, "... {} more problems not listed", lines - shown)?;
        }
        Ok(())
    }
}

/// The text of a problem that the shared profile rules found. Names no value from the file.
pub(crate) fn describe(reason: &ProfileErrorReason) -> String {
    use ProfileErrorReason as Reason;

    match reason {
        Reason::InvalidJson => "not a JSON object".to_owned(),
        Reason::UnsupportedFormatVersion => "formatVersion must be 1".to_owned(),
        Reason::MissingBundleIdentifier => "bundleIdentifier is missing or blank".to_owned(),
        Reason::MissingBindings => "bindings is missing or not an array".to_owned(),
        Reason::InvalidEntry => "entry is not an object".to_owned(),
        Reason::MissingField(field) => format!("{field} is missing"),
        Reason::WrongType { field, expected } => format!("{field} must be {expected}"),
        Reason::EmptyGesture => "gesture has no direction".to_owned(),
        Reason::UnknownDirection(_) => "gesture names an unknown direction".to_owned(),
        Reason::RepeatedDirection(_) => "gesture repeats a direction".to_owned(),
        Reason::GestureTooLong { maximum, .. } => {
            format!("gesture has more than {maximum} directions")
        }
        Reason::MissingAction => "needs action or shortcut".to_owned(),
        Reason::ConflictingAction => "has both action and shortcut".to_owned(),
        Reason::UnknownAction(_) => "unknown action".to_owned(),
        Reason::UnexpectedTitle => "title is only allowed together with shortcut".to_owned(),
        Reason::MissingTitle => "title is missing or blank".to_owned(),
        Reason::UnsupportedKey(_) => "shortcut uses an unsupported key".to_owned(),
        Reason::UnknownModifier(_) => "shortcut names an unknown modifier".to_owned(),
        Reason::MissingCommandModifier => "shortcut key needs command or control".to_owned(),
        Reason::DuplicateGesture { .. } => {
            "gesture is repeated, the first entry is kept".to_owned()
        }
        Reason::TooManyMenuEntries { maximum } => {
            format!("menu has more than {maximum} entries, the rest is ignored")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_report_writes_nothing() {
        assert_eq!(LoadReport::default().to_string(), "");
    }

    #[test]
    fn each_problem_is_one_line_with_file_and_place() {
        let report = LoadReport::new(vec![
            Problem::new(
                "settings.json",
                "globalBindingOverrides[2]",
                "unknown action",
            ),
            Problem::new("settings.json", "top level", "not a JSON object"),
        ]);

        assert_eq!(
            report.to_string(),
            "settings.json: globalBindingOverrides[2]: unknown action\n\
             settings.json: top level: not a JSON object\n"
        );
    }

    #[test]
    fn report_stops_at_two_hundred_lines() {
        let problems = (0..500)
            .map(|index| Problem::new("settings.json", format!("entry {index}"), "unknown action"))
            .collect();
        let text = LoadReport::new(problems).to_string();
        let lines: Vec<&str> = text.lines().collect();

        assert_eq!(lines.len(), 200);
        assert_eq!(lines[198], "settings.json: entry 198: unknown action");
        assert_eq!(lines[199], "... 301 more problems not listed");
    }

    #[test]
    fn exactly_the_maximum_is_not_cut() {
        let problems = (0..200)
            .map(|index| Problem::new("settings.json", format!("entry {index}"), "unknown action"))
            .collect();
        let text = LoadReport::new(problems).to_string();

        assert_eq!(text.lines().count(), 200);
        assert!(!text.contains("more problems"));
    }
}
