"""Asks LibreOffice for its financial functions, with a sheet of its own making: python office.py WORK-FOLDER

Each line of office.txt is a function, its arguments and what the sheet shows.
"""
import csv
import datetime as dt
import random
import subprocess
import sys
from html import escape
from pathlib import Path

HERE, WORK = Path(__file__).parent, Path(sys.argv[1])
r = random.Random(20)
asked = []


def ask(name, *args):
    asked.append((name, [str(a) for a in args]))


def date(year=2020):
    return dt.date(year, r.randrange(1, 13), r.randrange(1, 29)) + dt.timedelta(r.randrange(0, 400))


for _ in range(60):
    rate, n = r.choice(["0", "0.0025", "0.01", "0.045"]), r.choice([1, 12, 60, 240])
    pay, pv, fv, first = -r.randrange(0, 10**6), r.randrange(1, 10**8), r.randrange(-(10**6), 10**6), r.randrange(2)
    ask("PMT", rate, n, pv, fv, first)
    ask("FV", rate, n, pay, pv, first)
    ask("PV", rate, n, pay, fv, first)
    ask("NPER", rate, -r.randrange(5 * 10**6, 10**7), pv, 0, first)
    ask("RATE", n, -(pv // n + r.randrange(1, pv // n + 2)), pv, 0, first)
    ask("RRI", n, pv, pv + r.randrange(0, pv))
    ask("PDURATION", "0.045", pv, pv + r.randrange(1, pv))
    ask("CUMIPMT", "0.01", 60, pv, 1, r.randrange(1, 61), 0)
    ask("EFFECT", rate if rate != "0" else "0.3", r.choice([1, 4, 12, 365]))
    ask("NOMINAL", rate if rate != "0" else "0.3", r.choice([1, 4, 12, 365]))
    flows = [-r.randrange(10**5, 10**6)] + [r.randrange(1, 10**6) for _ in range(r.randrange(1, 9))]
    ask("NPV", rate, *flows)
    ask("IRR", "{" + "|".join(map(str, flows)) + "}")
    ask("MIRR", "{" + "|".join(map(str, flows)) + "}", "0.08", "0.03")
    cost, life = r.randrange(10**5, 10**8), r.choice([3, 5, 8, 10])
    left = cost // r.choice([5, 10, 20])
    year = r.randrange(1, life + 1)
    ask("SLN", cost, left, life)
    ask("SYD", cost, left, life, year)
    ask("DDB", cost, left, life, year, r.choice(["1.5", "2"]))
    ask("VDB", cost, left, life, year - 1, year, r.choice(["1.5", "2"]))
    ask("DB", cost, left, life, year, r.randrange(1, 13))
    a, b = date(), date(2022)
    for basis in (0, 2, 3, 4):
        ask("YEARFRAC", a, b, basis)

rows = []
for name, args in asked:
    said = ";".join(f"DATE({a.replace('-', ';').replace(';0', ';')})" if a[:2] == "20" and a.count("-") == 2 else a for a in args)
    formula = escape(f"of:={name}({said})", quote=True)
    rows.append(f'<table:table-row><table:table-cell table:formula="{formula}" table:style-name="n"/></table:table-row>')
sheet = f"""<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
 xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"
 xmlns:number="urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0" xmlns:of="urn:oasis:names:tc:opendocument:xmlns:of:1.2"
 office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.spreadsheet">
<office:automatic-styles><number:number-style style:name="N"><number:scientific-number number:decimal-places="14"
 number:min-integer-digits="1" number:min-exponent-digits="2"/></number:number-style>
<style:style style:name="n" style:family="table-cell" style:data-style-name="N"/></office:automatic-styles>
<office:body><office:spreadsheet><table:table table:name="a">{''.join(rows)}</table:table></office:spreadsheet></office:body>
</office:document>"""
(WORK / "office.fods").write_text(sheet)
subprocess.run(
    ["soffice", f"-env:UserInstallation=file://{WORK}/profile", "--headless", "--convert-to", "csv", "--outdir", WORK, WORK / "office.fods"],
    check=True,
)
shown = [row[0] if row else "" for row in csv.reader(open(WORK / "office.csv"))]
assert len(shown) == len(asked), (len(shown), len(asked))
(HERE / "office.txt").write_text("".join(f"{n} {' '.join(a)} = {s}\n" for (n, a), s in zip(asked, shown)))
