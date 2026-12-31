//! Where the settings window opens.

/// A place in the settings window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartPage {
    /// The first page.
    #[default]
    Settings,
    /// The section about updates.
    Update,
    /// What is new after an update.
    News,
    /// The tutorial, for a new user.
    Tutorial,
}

impl StartPage {
    /// Every place.
    pub const ALL: [Self; 4] = [Self::Settings, Self::Update, Self::News, Self::Tutorial];

    /// The argument that opens the window there. The first page needs none.
    pub fn argument(self) -> Option<&'static str> {
        match self {
            Self::Settings => None,
            Self::Update => Some("--update"),
            Self::News => Some("--news"),
            Self::Tutorial => Some("--tutorial"),
        }
    }

    /// The place that the arguments of the program name. Unknown ones are passed over.
    pub fn from_arguments(arguments: impl IntoIterator<Item = String>) -> Self {
        arguments
            .into_iter()
            .find_map(|argument| {
                Self::ALL
                    .into_iter()
                    .find(|page| page.argument() == Some(argument.as_str()))
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_is_found_by_its_argument() {
        for page in StartPage::ALL {
            let arguments = page.argument().map(str::to_owned);
            assert_eq!(StartPage::from_arguments(arguments), page);
        }
    }

    #[test]
    fn the_news_have_an_argument() {
        assert_eq!(StartPage::News.argument(), Some("--news"));
        assert_eq!(
            StartPage::from_arguments(["--news".to_owned()]),
            StartPage::News
        );
    }

    #[test]
    fn the_tutorial_has_an_argument() {
        assert_eq!(StartPage::Tutorial.argument(), Some("--tutorial"));
        assert_eq!(
            StartPage::from_arguments(["--tutorial".to_owned()]),
            StartPage::Tutorial
        );
    }

    #[test]
    fn unknown_arguments_are_passed_over() {
        let arguments = ["--future", "--update"].map(str::to_owned);
        assert_eq!(StartPage::from_arguments(arguments), StartPage::Update);
        let arguments = ["update".to_owned()];
        assert_eq!(StartPage::from_arguments(arguments), StartPage::Settings);
    }
}
