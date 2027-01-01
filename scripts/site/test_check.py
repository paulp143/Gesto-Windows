"""Tests for check.py. Every case changes one thing on a page that passes."""
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import check  # noqa: E402

PAGE = """<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="%s">
<meta name="referrer" content="no-referrer"><title>x</title>
<link rel="stylesheet" href="style.css"><script src="site.js" defer></script></head>
<body><a href="#top">x</a><main id="top"><img src="images/logo.png" alt="">
<p data-gesture="L" data-action="Back">x</p><p data-gesture="UL" data-action="Undo">x</p></main></body></html>
""" % check.POLICY
RUST = """
    let gestures: [(&[Direction], GestureAction); 2] = [
        (&[Left], GestureAction::Back),
        (
            &[Up, Left],
            GestureAction::Undo,
        ),
    ];
"""


class CheckTests(unittest.TestCase):
    def problems(self, page=PAGE, script="var a = 1;", style="body { margin: 0 }", extra=None, rust=RUST):
        with tempfile.TemporaryDirectory() as folder:
            docs = pathlib.Path(folder) / "docs"
            (docs / "images").mkdir(parents=True)
            (docs / "images/logo.png").write_bytes(b"png")
            (docs / ".nojekyll").touch()
            (docs / "index.html").write_text(page, encoding="utf-8")
            (docs / "site.js").write_text(script, encoding="utf-8")
            (docs / "style.css").write_text(style, encoding="utf-8")
            if extra:
                (docs / extra).write_text("x", encoding="utf-8")
            return check.problems(docs, rust)

    def test_a_good_page_passes(self):
        self.assertEqual(self.problems(), [])

    def test_a_foreign_resource_fails(self):
        self.assertTrue(self.problems(PAGE.replace("images/logo.png", "https://example.com/a.png")))
        image = '<svg><image href="https://example.com/a.png"/></svg></main>'
        self.assertTrue(self.problems(PAGE.replace("</main>", image)))

    def test_a_foreign_style_resource_fails(self):
        self.assertTrue(self.problems(style="body { background: url(https://example.com/a.png) }"))

    def test_a_changed_policy_fails(self):
        self.assertTrue(self.problems(PAGE.replace("default-src 'none'", "default-src *")))

    def test_a_policy_after_the_script_fails(self):
        policy = PAGE[PAGE.index("<meta http-equiv"):PAGE.index('<meta name="referrer"')]
        self.assertTrue(self.problems(PAGE.replace(policy, "").replace("</head>", policy + "</head>")))

    def test_leading_visitors_elsewhere_fails(self):
        refresh = '<meta http-equiv="refresh" content="0;url=https://example.com/"></head>'
        self.assertTrue(self.problems(PAGE.replace("</head>", refresh)))
        self.assertTrue(self.problems(script="window.location = '/x';"))
        self.assertTrue(self.problems(script="var a = '//example.com';"))

    def test_an_anchor_without_target_fails(self):
        self.assertTrue(self.problems(PAGE.replace('href="#top"', 'href="#nowhere"')))

    def test_a_link_to_a_missing_file_of_the_repository_fails(self):
        link = '<a href="https://github.com/paulp143/Gesto-Windows/blob/main/docs/%s#top">x</a></main>'
        self.assertEqual(self.problems(PAGE.replace("</main>", link % "installation.md"), extra="installation.md"), [])
        self.assertTrue(self.problems(PAGE.replace("</main>", link % "installation.md")))

    def test_a_foreign_link_fails(self):
        self.assertTrue(self.problems(PAGE.replace('href="#top"', 'href="https://example.com/"')))

    def test_a_script_that_needs_a_missing_element_fails(self):
        self.assertTrue(self.problems(script="document.getElementById('pad');"))

    def test_an_entry_of_the_app_that_cannot_be_read_fails(self):
        self.assertTrue(self.problems(rust=RUST.replace("); 2]", "); 3]")))

    def test_network_and_storage_fail(self):
        for script in ("fetch('/x')", "localStorage.a = 1", "document.cookie = 'a'"):
            self.assertTrue(self.problems(script=script), script)

    def test_inline_code_fails(self):
        self.assertTrue(self.problems(PAGE.replace("</main>", "<script>var a;</script></main>")))
        self.assertTrue(self.problems(PAGE.replace('<p data-gesture="L"', '<p onclick="a()" data-gesture="L"')))

    def test_an_internal_file_fails(self):
        self.assertTrue(self.problems(extra="vm-pruefung-phase-9.md"))

    def test_wrong_missing_and_invented_gestures_fail(self):
        self.assertTrue(self.problems(PAGE.replace('data-action="Back"', 'data-action="Redo"')))
        self.assertTrue(self.problems(PAGE.replace('data-gesture="UL"', 'data-gesture="DD"')))
        self.assertTrue(self.problems(PAGE.replace('<p data-gesture="UL" data-action="Undo">x</p>', "")))


if __name__ == "__main__":
    unittest.main()
