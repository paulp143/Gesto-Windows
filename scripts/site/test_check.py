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
    let gestures = [
        (&[Left], GestureAction::Back),
        (&[Up, Left], GestureAction::Undo),
    ];
"""


class CheckTests(unittest.TestCase):
    def problems(self, page=PAGE, script="var a = 1;", style="body { margin: 0 }", extra=None):
        with tempfile.TemporaryDirectory() as folder:
            docs = pathlib.Path(folder)
            (docs / "images").mkdir()
            (docs / "images/logo.png").write_bytes(b"png")
            (docs / ".nojekyll").touch()
            (docs / "index.html").write_text(page, encoding="utf-8")
            (docs / "site.js").write_text(script, encoding="utf-8")
            (docs / "style.css").write_text(style, encoding="utf-8")
            if extra:
                (docs / extra).write_text("x", encoding="utf-8")
            return check.problems(docs, RUST)

    def test_a_good_page_passes(self):
        self.assertEqual(self.problems(), [])

    def test_a_foreign_resource_fails(self):
        self.assertTrue(self.problems(PAGE.replace("images/logo.png", "https://example.com/a.png")))

    def test_a_foreign_style_resource_fails(self):
        self.assertTrue(self.problems(style="body { background: url(https://example.com/a.png) }"))

    def test_a_changed_policy_fails(self):
        self.assertTrue(self.problems(PAGE.replace("default-src 'none'", "default-src *")))

    def test_an_anchor_without_target_fails(self):
        self.assertTrue(self.problems(PAGE.replace('href="#top"', 'href="#nowhere"')))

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
