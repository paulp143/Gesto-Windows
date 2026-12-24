/// Derives the profile key of an application from its executable path.
///
/// The key is the last path component, lowercased. `\` and `/` both act as separators.
/// Returns `None` if the input is empty or ends with a separator.
///
/// Costs one allocation. It runs once per recognized gesture, never on the mouse hook path.
pub fn app_key(image_path: &str) -> Option<String> {
    let name = image_path.rsplit(['\\', '/']).next().unwrap_or(image_path);
    if name.is_empty() {
        return None;
    }
    Some(name.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::app_key;

    #[test]
    fn full_windows_path_yields_lowercase_file_name() {
        assert_eq!(
            app_key(r"C:\Program Files\Google\Chrome\Application\Chrome.EXE"),
            Some("chrome.exe".to_string())
        );
    }

    #[test]
    fn bare_name_is_lowercased() {
        assert_eq!(app_key("Code.exe"), Some("code.exe".to_string()));
    }

    #[test]
    fn forward_slashes_are_separators() {
        assert_eq!(app_key("C:/Tools/App.exe"), Some("app.exe".to_string()));
    }

    #[test]
    fn extended_length_prefix_is_ignored() {
        assert_eq!(app_key(r"\\?\C:\x\Y.exe"), Some("y.exe".to_string()));
    }

    #[test]
    fn non_ascii_name_is_lowercased() {
        assert_eq!(app_key(r"C:\Apps\ÄPP.exe"), Some("äpp.exe".to_string()));
    }

    #[test]
    fn empty_input_has_no_key() {
        assert_eq!(app_key(""), None);
    }

    #[test]
    fn trailing_separator_has_no_key() {
        assert_eq!(app_key(r"C:\Apps\"), None);
    }
}
