"""yearFractions and convertRates with QuantLib's day counters and InterestRate: python -I native/quantlib.py
daycount|convert, run in bench/. The day counters are those tests/make/quantlib_check.py checks the cases against."""
import sys

import QuantLib as ql

sys.path.insert(0, "native")
import harness  # noqa: E402


def date(s):
    y, m, d = map(int, s.split("-"))
    return ql.Date(d, m, y)


def counter(conv, v):
    simple = {"act_360": ql.Actual360, "act_365_fixed": ql.Actual365Fixed, "one_one": ql.OneDayCounter}
    if conv in simple:
        return simple[conv]()
    if conv == "nl_365":
        return ql.Actual365Fixed(ql.Actual365Fixed.NoLeap)
    actual = {"act_act_isda": ql.ActualActual.ISDA, "act_act_afb": ql.ActualActual.AFB,
              "act_act_icma": ql.ActualActual.ISMA}
    if conv in actual:
        return ql.ActualActual(actual[conv])
    thirty = {"30_360": ql.Thirty360.BondBasis, "30e_360": ql.Thirty360.European, "30_360_us": ql.Thirty360.USA}
    if conv in thirty:
        return ql.Thirty360(thirty[conv])
    if conv == "30e_360_isda":
        return ql.Thirty360(ql.Thirty360.ISDA, date(v["maturity"]))
    if conv == "bus_252":
        cal = ql.BespokeCalendar("cases")
        cal.addWeekend(ql.Saturday)
        cal.addWeekend(ql.Sunday)
        for h in v.get("holidays", []):
            cal.addHoliday(date(h))
        return ql.Business252(cal)
    return None


def day_count(c):
    conv, v = c["params"]["convention"], c["value"]
    dc = counter(conv, v)
    if dc is None:
        return harness.UNSUPPORTED
    a, b = date(v["start"]), date(v["end"])
    if conv == "act_act_icma":
        yf = dc.yearFraction(a, b, date(v["reference_start"]), date(v["reference_end"]))
    else:
        yf = dc.yearFraction(a, b)
    return {"days": dc.dayCount(a, b), "year_fraction": repr(yf)}


DC = ql.Actual365Fixed()
FREQ = {1: ql.Annual, 2: ql.Semiannual, 4: ql.Quarterly, 12: ql.Monthly, 52: ql.Weekly, 365: ql.Daily}


def form(f):
    """The QuantLib compounding, frequency and time of a contract rate form, or None."""
    k = f["kind"]
    if k == "effective":
        return ql.Compounded, ql.Annual, 1.0, 1
    if k in ("nominal", "periodic") and f.get("periods") in FREQ:
        m = f["periods"]
        return ql.Compounded, FREQ[m], 1.0, m if k == "periodic" else 1
    if k == "continuous":
        return ql.Continuous, ql.Annual, 1.0, 1
    if k == "simple" and "years" in f:
        return ql.Simple, ql.Annual, float(f["years"]), 1
    return None


def convert(c):
    v = c["value"]
    a, b = form(v["from"]), form(v["to"])
    if a is None or b is None:
        return harness.UNSUPPORTED
    r = float(v["rate"]) * a[3]
    growth = ql.InterestRate(r, DC, a[0], a[1]).compoundFactor(a[2]) ** (1 / a[2])
    out = ql.InterestRate.impliedRate(growth ** b[2], DC, b[0], b[1], b[2]).rate() / b[3]
    return {"rate": harness.rate(out, c)}


if sys.argv[1] == "daycount":
    harness.main("year-fractions.json", day_count, harness.close)
else:
    harness.main("convert-rates.json", convert)
