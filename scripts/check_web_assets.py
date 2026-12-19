#!/usr/bin/env python3
"""Check that the report SPA's asset references resolve.

Checks:
1. Every literal `assets/...` reference in web/src points at a file in
   web/public (the single source for static binaries).
2. Every markdown asset link in docs/*.md exists in web/public.
3. docs/ looks like a clean synced build: docs/index.html references only
   existing files, exactly one index-*.js exists, and legacy directories
   (docs/css, docs/assets/js, docs/assets/app_demo) are gone.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB_SRC = ROOT / "web" / "src"
WEB_PUBLIC = ROOT / "web" / "public"
DOCS = ROOT / "docs"

# Quoted literal paths containing assets/... (skip template interpolation).
REF_RE = re.compile(r"""['"`](?:\./|/)?(assets/[^'"`\s)]+)""")
MARKDOWN_LINK_RE = re.compile(r"\]\((assets/[^)\s]+)\)")
HTML_ASSET_RE = re.compile(r'(?:src|href)="\./(assets/[^"]+)"')


def iter_web_sources() -> list[Path]:
    files: list[Path] = []
    for pattern in ("*.ts", "*.tsx"):
        files.extend(sorted(WEB_SRC.rglob(pattern)))
    return files


def check_web_sources() -> tuple[int, list[str], list[str]]:
    refs: dict[str, set[str]] = {}
    dynamic: list[str] = []
    for path in iter_web_sources():
        text = path.read_text(encoding="utf-8", errors="replace")
        for match in REF_RE.finditer(text):
            ref = match.group(1)
            if "${" in ref or not ref.startswith("assets/"):
                dynamic.append(f"{path.relative_to(ROOT)}: {ref}")
                continue
            refs.setdefault(ref, set()).add(str(path.relative_to(ROOT)))
    missing: list[str] = []
    for ref in sorted(refs):
        target = WEB_PUBLIC / ref
        if not target.is_file():
            where = ", ".join(sorted(refs[ref]))
            missing.append(f"missing web/public/{ref} (referenced by {where})")
    return len(refs), missing, dynamic


def check_markdown_links() -> tuple[int, list[str]]:
    count = 0
    missing: list[str] = []
    for path in sorted(DOCS.glob("*.md")):
        text = path.read_text(encoding="utf-8", errors="replace")
        for match in MARKDOWN_LINK_RE.finditer(text):
            ref = match.group(1)
            count += 1
            if not (WEB_PUBLIC / ref).is_file():
                missing.append(f"missing web/public/{ref} (linked by {path.name})")
    return count, missing


def check_docs_build() -> tuple[list[str], list[str]]:
    errors: list[str] = []
    notes: list[str] = []
    index_html = DOCS / "index.html"
    if not index_html.is_file():
        errors.append("docs/index.html is missing; run scripts/build_site.sh")
        return errors, notes
    html = index_html.read_text(encoding="utf-8", errors="replace")
    referenced = set(HTML_ASSET_RE.findall(html))
    # The index bundle is named separately in some builds; capture any assets in html.
    referenced |= set(re.findall(r"""(assets/[A-Za-z0-9_.\-/]+)""", html))
    for ref in sorted(referenced):
        if not (DOCS / ref).is_file():
            errors.append(f"docs/index.html references missing docs/{ref}")

    bundles = sorted((DOCS / "assets").glob("index-*.js"))
    if len(bundles) != 1:
        errors.append(
            f"expected exactly one index-*.js in docs/assets, found {len(bundles)}"
        )
    elif bundles[0].name not in html:
        errors.append(
            f"docs/index.html does not reference current bundle {bundles[0].name}"
        )

    for legacy in (
        "css",
        "assets/js",
        "assets/wasm",
        "assets/videos",
        "assets/app_demo",
    ):
        if (DOCS / legacy).exists():
            errors.append(
                f"legacy directory docs/{legacy} still present; run scripts/build_site.sh"
            )

    notes.append(
        f"docs references {len(referenced)} build assets, {len(bundles)} index bundle"
    )
    return errors, notes


def main() -> int:
    refs, web_missing, dynamic = check_web_sources()
    md_count, md_missing = check_markdown_links()
    docs_errors, docs_notes = check_docs_build()

    print(f"web/src: {refs} literal asset refs checked")
    if dynamic:
        print(f"web/src: {len(dynamic)} dynamic refs skipped (review manually):")
        for entry in dynamic[:10]:
            print(f"  {entry}")
    print(f"docs/*.md: {md_count} asset links checked")
    for note in docs_notes:
        print(f"docs: {note}")

    problems = web_missing + md_missing + docs_errors
    if problems:
        print(f"FAIL: {len(problems)} problem(s)")
        for problem in problems:
            print(f"  {problem}")
        return 1
    print("OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
