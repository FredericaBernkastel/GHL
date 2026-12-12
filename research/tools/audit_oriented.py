"""The layout audit of a figure with turned text, in a headless Chrome or Edge with its own fonts.

    python research/tools/audit_oriented.py FIGURE.svg [--json]

Runs audit_oriented.js beside this file: text on text, text off the canvas and lines through text,
with every text taken as its own box turned with it (the skill's figcheck.py audit takes the square
around a text, which for text turned by 45 degrees is far larger than its ink). Exit status 1 when a
reader would trip over something. The browser: DDFIG_BROWSER, else the usual places.
"""
import html
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
PLACES = [
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
]


def browser():
    given = os.environ.get("DDFIG_BROWSER")
    if given:
        return given
    for p in PLACES:
        if os.path.exists(p):
            return p
    for name in ("google-chrome", "chromium", "chromium-browser", "chrome", "msedge", "microsoft-edge"):
        found = shutil.which(name)
        if found:
            return found
    raise SystemExit("no Chrome, Chromium or Edge found: name one with DDFIG_BROWSER")


def audit(path):
    svg = re.sub(r"^\s*<\?xml[^>]*\?>", "", Path(path).read_text(encoding="utf-8"))
    js = (HERE / "audit_oriented.js").read_text(encoding="utf-8").strip()
    tmp = Path(tempfile.mkdtemp(prefix="audit-oriented-"))
    try:
        page = tmp / "audit.html"
        page.write_text('<!doctype html><html><head><meta charset="utf-8"></head><body style="margin:0">' + svg
                        + '<pre id="audit"></pre><script>document.getElementById("audit").textContent = ' + js + ";</script></body></html>", encoding="utf-8")
        cmd = [browser(), "--headless", "--disable-gpu", "--no-first-run", "--no-default-browser-check", "--disable-extensions",
               "--force-device-scale-factor=1", f"--user-data-dir={tmp / 'profile'}", "--dump-dom", page.as_uri()]
        dom = subprocess.run(cmd, capture_output=True, timeout=120).stdout.decode("utf-8", "replace")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    m = re.search(r'<pre id="audit">(.*?)</pre>', dom, re.S)
    if not m or not m.group(1).strip():
        raise SystemExit("the browser returned no audit")
    return json.loads(html.unescape(m.group(1)))


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    r = audit(sys.argv[1])
    if "--json" in sys.argv:
        print(json.dumps(r, ensure_ascii=False, indent=1))
    fatal = len(r["overlaps"]) + len(r["off"]) + len(r["lines"])
    print(f"{sys.argv[1]}: {r['width']:.0f} x {r['height']:.0f} px, {r['texts']} texts")
    for key, what in (("overlaps", "texts overlap"), ("off", "text leaves the canvas"), ("lines", "a line runs through text")):
        print(f"  {what}: {len(r[key])}")
        for e in r[key][:25]:
            print("      " + (f"{e['a']!r} and {e['b']!r}" if "a" in e else repr(e["text"])) + f"  at {tuple(e['at'])}")
    print("  " + ("FAILED" if fatal else "passed") + f": {fatal} problem(s) a reader would trip over")
    sys.exit(1 if fatal else 0)


if __name__ == "__main__":
    main()
