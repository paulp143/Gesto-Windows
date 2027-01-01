#!/usr/bin/env python3
"""Checks the website in the form in which GitHub Pages serves it.

Usage: check.py <docs folder> <start_set.rs>

Prints one line per problem and exits with 1 if there is any.
"""
import pathlib
import re
import sys
from html.parser import HTMLParser

POLICY = ("default-src 'none'; img-src 'self'; style-src 'self'; script-src 'self'; "
          "base-uri 'none'; form-action 'none'")
# Everything in the folder is public, so a new file needs a decision here.
FILES = {".nojekyll", "index.html", "style.css", "site.js", "installation.md", "settings.md", "building.md"}
LINKS = ("https://github.com/paulp143/", "https://paulp143.github.io/Gesto/",
         "https://docs.github.com/site-policy/")
FORBIDDEN_TAGS = {"iframe", "object", "embed", "form", "base", "style"}
FORBIDDEN_IN_SCRIPT = re.compile(
    r"https?:|['\"`]//|\b(location|open|fetch|XMLHttpRequest|WebSocket|EventSource|sendBeacon|importScripts|import|eval|Function"
    r"|localStorage|sessionStorage|indexedDB|cookie|cookieStore|innerHTML|outerHTML|insertAdjacentHTML)\b")
REPOSITORY = "https://github.com/paulp143/Gesto-Windows/blob/main/"
LETTERS = {"Up": "U", "Down": "D", "Left": "L", "Right": "R"}


class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.found = []
        self.ids = set()
        self.anchors = []
        self.images = []
        self.documents = []
        self.gestures = {}
        self.policies = []
        self.referrer = None

    def handle_starttag(self, tag, attrs):
        values = {name: value or "" for name, value in attrs}
        if tag in FORBIDDEN_TAGS:
            self.found.append(f"<{tag}> is not allowed")
        for name in values:
            if name.startswith("on") or name in ("style", "srcset"):
                self.found.append(f"attribute {name} on <{tag}> is not allowed")
        if "id" in values:
            if values["id"] in self.ids:
                self.found.append(f"id {values['id']} is used twice")
            self.ids.add(values["id"])
        if "data-gesture" in values:
            if values["data-gesture"] in self.gestures:
                self.found.append(f"gesture {values['data-gesture']} is shown twice")
            self.gestures[values["data-gesture"]] = values.get("data-action")
        # The policy only covers what comes after it.
        if tag in ("link", "script", "img", "image") and not self.policies:
            self.found.append(f"<{tag}> comes before the Content-Security-Policy")
        if tag == "meta" and "http-equiv" in values:
            if values["http-equiv"].lower() == "content-security-policy":
                self.policies.append(values.get("content"))
            else:
                self.found.append(f"<meta http-equiv={values['http-equiv']}> is not allowed")
        elif tag == "meta" and values.get("name") == "referrer":
            self.referrer = values.get("content")
        elif tag == "script" and values.get("src") != "site.js":
            self.found.append("the only script allowed is site.js")
        elif tag == "link" and values.get("href") not in ("style.css", "images/gesto-logo-128.png"):
            self.found.append(f"<link> to {values.get('href')} is not allowed")
        elif tag == "img":
            self.images.append(values.get("src", ""))
        elif tag == "image":
            self.images.append(values.get("href", ""))
        elif tag == "a":
            href = values.get("href", "")
            if href.startswith("#"):
                self.anchors.append(href[1:])
            elif not href.startswith(LINKS):
                self.found.append(f"link to {href} is not allowed")
            elif href.startswith(REPOSITORY):
                self.documents.append(href.removeprefix(REPOSITORY).partition("#")[0])


def start_set(rust):
    """The gestures of the app: {"UL": "Undo", ...}."""
    found = re.findall(r"\(\s*&\[([A-Za-z, ]+)\],\s*GestureAction::(\w+),?\s*\)", rust)
    return {"".join(LETTERS[name.strip()] for name in names.split(",")): action for names, action in found}


def problems(docs, rust):
    docs = pathlib.Path(docs)
    found = []
    for path in sorted(docs.rglob("*")):
        name = path.relative_to(docs).as_posix()
        # Neither is in the repository, see .gitignore.
        if path.is_dir() or name.startswith("agents/") or path.name == ".DS_Store":
            continue
        if name not in FILES and not re.fullmatch(r"images/[a-z0-9-]+\.(png|webp)", name):
            found.append(f"{name} is not on the list of public files")
    for name in (".nojekyll", "index.html", "style.css", "site.js"):
        if not (docs / name).is_file():
            found.append(f"{name} is missing")
    if found:
        return found

    page = Page()
    page.feed((docs / "index.html").read_text(encoding="utf-8"))
    found += page.found
    if page.policies != [POLICY]:
        found.append("the Content-Security-Policy is not the expected one")
    if page.referrer != "no-referrer":
        found.append("the referrer policy must be no-referrer")
    found += [f"#{name} has no target" for name in page.anchors if name not in page.ids]
    found += [f"{name} is linked but not in the repository" for name in page.documents
              if not (docs.parent / name).is_file()]
    for source in page.images:
        if ":" in source or source.startswith(("/", ".")) or not (docs / source).is_file():
            found.append(f"image {source} is not a file of the site")

    script = (docs / "site.js").read_text(encoding="utf-8")
    found += [f"site.js needs #{name}, which is not on the page"
              for name in re.findall(r"getElementById\('([^']+)'\)", script) if name not in page.ids]
    match = FORBIDDEN_IN_SCRIPT.search(script)
    if match:
        found.append(f"site.js uses {match.group()}")
    if re.search(r"@import|url\(\s*['\"]?\s*(https?:|//|data:)", (docs / "style.css").read_text(encoding="utf-8")):
        found.append("style.css loads something from elsewhere")

    expected = start_set(rust)
    # The array of start_set.rs names its length, so an entry that is not understood is noticed.
    length = re.search(r"GestureAction\); (\d+)\]", rust)
    if not length or len(expected) != int(length.group(1)):
        found.append("the gestures in start_set.rs could not be read")
    if page.gestures != expected:
        found.append(f"the page shows {page.gestures}, the app has {expected}")
    return found


if __name__ == "__main__":
    result = problems(sys.argv[1], pathlib.Path(sys.argv[2]).read_text(encoding="utf-8"))
    print("\n".join(result) or "The site is fine.")
    sys.exit(1 if result else 0)
