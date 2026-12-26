#!/usr/bin/env python3
"""Fail CI if any @tr() string in the Slint UI is missing from the
bundled Arabic/English gettext catalogs, or translated to empty."""
import pathlib, re, sys

root = pathlib.Path(__file__).resolve().parent.parent
ui = (root / "crates/supra-app/ui/app.slint").read_text(encoding="utf-8")
strings = sorted(set(re.findall(r'@tr\("([^"]+)"\)', ui)))
failed = False
for lang in ("ar", "en"):
    po = (root / f"translations/{lang}/LC_MESSAGES/supra-app.po").read_text(encoding="utf-8")
    entries = dict(re.findall(r'msgid "((?:[^"\\]|\\.)*)"\nmsgstr "((?:[^"\\]|\\.)*)"', po))
    for s in strings:
        if s not in entries or not entries[s].strip():
            print(f"MISSING [{lang}]: {s}")
            failed = True
print(f"{len(strings)} UI strings checked")
sys.exit(1 if failed else 0)
