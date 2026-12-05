"""solveTimeValues with numpy-financial or pyxirr (fv, pv, pmt, nper and rate; numpy-financial takes when
positionally, pyxirr pmt_at_beginning): python -I native/tvm.py numpy_financial|pyxirr, run in bench/."""
import sys

sys.path.insert(0, "native")
import harness  # noqa: E402

LIB = sys.argv[1]
lib = __import__(LIB)


def run(c):
    v = c["value"]
    f = {k: float(v[k]) for k in ("rate", "periods", "present_value", "payment", "future_value") if k in v}
    i, n = f.get("rate", 0.0), f.get("periods", 0.0)
    pv, pmt, fv = f.get("present_value", 0.0), f.get("payment", 0.0), f.get("future_value", 0.0)
    start = v.get("due") == "start"

    def call(fn, *args):
        if LIB == "pyxirr":
            return getattr(lib, fn)(*args, pmt_at_beginning=start)
        return getattr(lib, fn)(*args, 1 if start else 0)

    s = v["solve"]
    if s == "future_value":
        return {"result": harness.money(call("fv", i, n, pmt, pv), c)}
    if s == "present_value":
        return {"result": harness.money(call("pv", i, n, pmt, fv), c)}
    if s == "payment":
        return {"result": harness.money(call("pmt", i, n, pv, fv), c)}
    out = call("nper", i, pmt, pv, fv) if s == "periods" else call("rate", n, pmt, pv, fv)
    out = float(out) if out is not None else float("nan")
    if out != out or out in (float("inf"), float("-inf")):
        return {"problem": "no_solution"}
    return {"result": harness.rate(out, c)}


harness.main("solve-time-values.json", run)
