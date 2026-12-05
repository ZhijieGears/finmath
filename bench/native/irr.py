"""internalRates with numpy-financial (irr, periodic flows) or pyxirr (irr and xirr): python -I native/irr.py
numpy_financial|pyxirr, run in bench/."""
import sys

sys.path.insert(0, "native")
import harness  # noqa: E402

LIB = sys.argv[1]
lib = __import__(LIB)


# pyxirr 0.10.8 also has ACT/360, ACT/ACT ISDA and NL/365; harness.times writes ACT/365 fixed times only.
DAY_COUNTS = {"act_365_fixed": "ACT/365F"}


def run(c):
    p, flows = c["params"], c["value"]["flows"]
    amounts = [float(f["amount"]) for f in flows]
    if p["kind"] == "dated":
        dc = DAY_COUNTS.get(p.get("day_count", "act_365_fixed"))
        if LIB != "pyxirr" or dc is None:
            return harness.UNSUPPORTED
        if any("date" not in f for f in flows):
            return {"problem": "missing_field", "field": "date"}
        r = lib.xirr([harness.day(f["date"]) for f in flows], amounts, day_count=dc)
    else:
        r = lib.irr(amounts)
    r = float(r) if r is not None else float("nan")
    out = {"problem": "no_rate"} if r != r or r in (float("inf"), float("-inf")) else {"rate": harness.rate(r, c)}
    if p["kind"] == "dated":
        out["times"] = harness.times(c)
    return out


harness.main("internal-rates.json", run)
