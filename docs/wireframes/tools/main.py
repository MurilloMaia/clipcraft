"""Entry point: python3 main.py out.json [page keys...]  (keys: ds history snippets secrets settings popup welcome dialogs toasts tray os themes a11y)"""
import json
import sys

import lib
from build import *
import pages_a
import pages_b
import pages_c
import pages_d

PAGES = [("ds", design_system), ("history", pages_a.history_page), ("snippets", pages_a.snippets_page), ("secrets", pages_a.secrets_page),
         ("settings", pages_b.settings_page), ("popup", pages_c.popup_page), ("welcome", pages_c.welcome_page),
         ("dialogs", pages_c.dialogs_page), ("toasts", pages_c.toasts_page), ("tray", pages_d.tray_page), ("os", pages_d.os_page),
         ("themes", pages_d.themes_page), ("a11y", pages_d.a11y_page)]

if __name__ == "__main__":
    out = sys.argv[1]
    only = sys.argv[2:]
    setup()
    components()
    for key, fn in PAGES:
        if not only or key in only:
            lib.LANG, lib.OS = "en", "mac"
            fn()
    finish()
    json.dump(lib.CMDS, open(out, "w"), ensure_ascii=False)
    json.dump(ui.BOARDS, open(out + ".frames", "w"))
    print(len(lib.CMDS), "commands,", len(lib.NOTES), "annotations,", len(ui.BOARDS), "frames")
    if lib.OFFSCALE:
        print("WARNING: off-scale spacing / radius values were snapped:", sorted(set(map(str, lib.OFFSCALE))), file=sys.stderr)
    for w in sorted(set(lib.WARN)):
        print("WARNING: Mac key symbol in a Windows / Linux frame:", w, file=sys.stderr)
