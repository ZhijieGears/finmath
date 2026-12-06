"""Native benchmark loop for devkit v0.13.0 gearbench (bench/native.yaml): prints "value <ns> <cpu-ns> <B>" per
sample, "mem <bytes>" when GEARBENCH_MEM=1 and "cases <passed>/<total>"; with FINMATH_VECTORS=1 the candidate's
output for each case that has a result (not a problem) and that it computes, the vectors of
tests/sources/<candidate>-<case file>. Allocations come from tracemalloc. Run in bench/ with a case file of
tests/cases; the candidate's run(case) returns the result as the cases hold it."""
import datetime as dt
import gc
import json
import os
import sys
import time
import tracemalloc
from decimal import ROUND_CEILING, ROUND_DOWN, ROUND_FLOOR, ROUND_HALF_DOWN, ROUND_HALF_EVEN, ROUND_HALF_UP, ROUND_UP
from decimal import Decimal, InvalidOperation
from fractions import Fraction

INPUTS = ("value", "params", "note", "source")
UNSUPPORTED = "unsupported"
MODES = {"half_up": ROUND_HALF_UP, "half_even": ROUND_HALF_EVEN, "half_down": ROUND_HALF_DOWN, "up": ROUND_UP,
         "down": ROUND_DOWN, "ceiling": ROUND_CEILING, "floor": ROUND_FLOOR}


def load(name):
    with open(os.path.join("..", "tests", "cases", name), encoding="utf-8") as f:
        return json.load(f)["cases"]


def want(case):
    return {k: v for k, v in case.items() if k not in INPUTS}


def same(got, case):
    return got == want(case)


def day(s):
    return dt.date.fromisoformat(s)


def fixed(x, rounding, key="scale"):
    """x (a float or Decimal) rounded to the case's places in its mode, as the cases write it."""
    mode = MODES.get(rounding["mode"])
    if mode is None or x is None:
        return UNSUPPORTED
    try:
        d = x if isinstance(x, Decimal) else Decimal(repr(float(x)))
        out = d.quantize(Decimal(1).scaleb(-rounding[key]), rounding=mode)
    except (InvalidOperation, ValueError, OverflowError):
        return UNSUPPORTED
    s = format(out, "f")
    return s[1:] if s.startswith("-") and s.strip("-0.") == "" else s


def money(x, case):
    return fixed(x, case["params"]["rounding"])


def rate(x, case):
    return fixed(x, case["params"]["rate_rounding"], "places")


def times(case):
    """A dated case's flow times on ACT/365 fixed, as the cases write them (34 significant digits)."""
    import decimal
    ds = [day(f["date"]) for f in case["value"]["flows"]]
    first = min(ds)
    with decimal.localcontext() as ctx:
        ctx.prec = 34
        return [format((Decimal((d - first).days) / Decimal(365)).normalize(), "f") for d in ds]


def close(got, case):
    """Days, problems and fields exactly, the year fraction to 1e-15 relative (bench/compare yearFractionCheck)."""
    w = want(case)
    if not isinstance(got, dict) or any(got.get(k) != w.get(k) for k in ("problem", "field", "days")):
        return False
    if "problem" in w:
        return True
    try:
        a, b = Fraction(got["year_fraction"]), Fraction(w["year_fraction"])
    except (KeyError, ValueError, TypeError):
        return False
    return a == b if b == 0 else abs((a - b) / b) <= Fraction(1, 10**15)


def safe(run, case):
    try:
        return run(case)
    except Exception:  # noqa: BLE001
        return None


def reference():
    """The candidate's distribution and version, as candidates.yaml names it."""
    from importlib import metadata
    dist = {"numpy_financial": "numpy-financial", "pyxirr": "pyxirr", "QuantLib": "QuantLib"}
    names = [d for m, d in dist.items() if m in sys.modules]
    return " ".join(f"{d} {metadata.version(d)}" for d in names)


def main(name, run, check=same, setup=lambda: None):
    if os.environ.get("FINMATH_VECTORS") == "1":
        setup()
        vectors = []
        for c in (c for c in load(name) if "problem" not in c):
            got = safe(run, c)
            if got is not None and f'"{UNSUPPORTED}"' not in json.dumps(got):
                vectors.append({"note": c.get("note"), "output": got})
        print(json.dumps({"reference": reference(), "cases": name, "vectors": vectors}, ensure_ascii=False, indent=1))
        return
    mem = os.environ.get("GEARBENCH_MEM") == "1"
    if mem:
        tracemalloc.start()
        before = tracemalloc.get_traced_memory()[0]
    setup()
    cases = load(name)
    if mem:
        for _ in range(100):
            for c in cases:
                safe(run, c)
        del cases
        gc.collect()
        print(f"mem {tracemalloc.get_traced_memory()[0] - before}")
        tracemalloc.stop()
        cases = load(name)
    print(f"cases {sum(check(safe(run, c), c) for c in cases)}/{len(cases)}")
    tracemalloc.start()
    allocated = 0
    for c in cases:
        start = tracemalloc.get_traced_memory()[0]
        tracemalloc.reset_peak()
        safe(run, c)
        allocated += tracemalloc.get_traced_memory()[1] - start
    tracemalloc.stop()
    count = int(os.environ.get("GEARBENCH_COUNT", "5"))
    for _ in range(count):
        n, wall0, cpu0 = 0, time.perf_counter_ns(), time.process_time_ns()
        while time.perf_counter_ns() - wall0 < 1_000_000_000:
            for c in cases:
                safe(run, c)
            n += len(cases)
        wall, cpu = time.perf_counter_ns() - wall0, time.process_time_ns() - cpu0
        print(f"value {wall / n:.0f} {cpu / n:.0f} {allocated / len(cases):.0f}")
