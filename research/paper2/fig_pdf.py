"""Turn the paper's SVG figures into the PDF files that pdflatex and arXiv take, cutting the tall
overview figure into parts that each fit an A4 page.

Usage, from the repository's root:

    python research/paper2/fig_pdf.py OUT_DIR [--png]

Chrome (or Edge) prints each SVG to a one-page PDF of the SVG's own size, as vectors with the
fonts embedded. A part of ghl_overview.svg is the same file with its viewBox narrowed to a band
of panels; nothing in the drawing changes. --png also writes a screenshot of every output for
checking by eye.
"""
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
FIGS = ROOT / "research" / "figures"

# The overview's panels are separated by thin rules at y = 1343.7, 2406 and 3648.8 (in SVG units), and
# panel 4 has a blank band from y = 3020 to 3058 above its block diagram ("Where the cells travel").
# Three parts, one page each, as tall as a page allows: (header, panels 1 and 2), (panel 3 and panel 4
# down to that band), (the block diagram and panel 5).
OVERVIEW_PARTS = [
    ("ghl_overview_1", 0, 1342),
    ("ghl_overview_2", 1347, 3038),
    ("ghl_overview_3", 3046, 4144),
]

WHOLE = ["fig_rule_cost", "fig_circuits", "fig_cpu_cells", "fig_gpu", "fig_race", "fig_suite", "fig_bench_xl"]


def browser():
    for p in (os.environ.get("CHROME"),
              r"C:\Program Files\Google\Chrome\Application\chrome.exe",
              r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
              shutil.which("chrome"), shutil.which("google-chrome"), shutil.which("chromium")):
        if p and os.path.exists(p):
            return p
    sys.exit("no Chrome or Edge found; set CHROME to its executable")


def svg_size(text):
    m = re.search(r"<svg\b[^>]*>", text)
    tag = m.group(0)
    w = float(re.search(r'\swidth="([\d.]+)', tag)[1])
    h = float(re.search(r'\sheight="([\d.]+)', tag)[1])
    return tag, w, h


def crop(text, y0, y1):
    """The same SVG showing only the band y0..y1 of its drawing."""
    tag, w, _ = svg_size(text)
    h = y1 - y0
    new = re.sub(r'\sheight="[\d.]+"', f' height="{h:g}"', tag, count=1)
    new = re.sub(r'\sviewBox="[^"]*"', f' viewBox="0 {y0:g} {w:g} {h:g}"', new, count=1)
    return text.replace(tag, new, 1)


def render(chrome, svg_path, out_pdf, png=None):
    text = svg_path.read_text(encoding="utf-8")
    _, w, h = svg_size(text)
    work = pathlib.Path(tempfile.mkdtemp(prefix="figpdf"))
    html = work / "page.html"
    html.write_text(
        "<!doctype html><html><head><meta charset='utf-8'><style>"
        f"@page {{ size: {w:g}px {h:g}px; margin: 0 }}"
        "html, body { margin: 0; padding: 0; background: #fff; overflow: hidden }"
        f"img {{ display: block; width: {w:g}px; height: {h:g}px }}"
        f"</style></head><body><img src='{svg_path.as_uri()}'></body></html>",
        encoding="utf-8")
    common = [chrome, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--allow-file-access-from-files",
              f"--user-data-dir={work / 'profile'}"]
    subprocess.run(common + ["--no-pdf-header-footer", f"--print-to-pdf={out_pdf}", html.as_uri()],
                   check=True, capture_output=True)
    if png:
        subprocess.run(common + [f"--window-size={int(w)},{int(h)}", f"--screenshot={png}", html.as_uri()],
                       check=True, capture_output=True)
    shutil.rmtree(work, ignore_errors=True)
    return w, h


def main():
    out = pathlib.Path(sys.argv[1]).resolve()
    want_png = "--png" in sys.argv
    out.mkdir(parents=True, exist_ok=True)
    chrome = browser()
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="figparts"))
    jobs = []
    overview = (FIGS / "ghl_overview.svg").read_text(encoding="utf-8")
    for name, y0, y1 in OVERVIEW_PARTS:
        part = tmp / f"{name}.svg"
        part.write_text(crop(overview, y0, y1), encoding="utf-8")
        jobs.append((name, part))
    jobs += [(name, FIGS / f"{name}.svg") for name in WHOLE]
    for name, svg in jobs:
        pdf = out / f"{name}.pdf"
        png = out / f"{name}.png" if want_png else None
        w, h = render(chrome, svg, pdf, png)
        info = subprocess.run(["pdfinfo", str(pdf)], capture_output=True, text=True).stdout
        pages = re.search(r"Pages:\s+(\d+)", info)
        print(f"{name}: {w:g} x {h:g} px, {pdf.stat().st_size / 1e6:.2f} MB, pages {pages[1] if pages else '?'}")
    shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    main()
