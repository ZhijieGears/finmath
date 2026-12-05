"""Checks tests/cases/year-fractions.json against QuantLib 1.44 where it has the convention: QuantLib's dayCount
must equal days and its yearFraction (binary floating point) must be within 1e-14 of year_fraction. Prints each
difference and the count. Run: uv run --no-project --with QuantLib==1.44 python -I tests/make/quantlib_check.py"""
import json
import os

import QuantLib as ql

CASES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "cases", "year-fractions.json")


def date(s):
    y, m, d = map(int, s.split("-"))
    return ql.Date(d, m, y)


def counter(conv, v):
    if conv == "act_360":
        return ql.Actual360()
    if conv == "act_365_fixed":
        return ql.Actual365Fixed()
    if conv == "nl_365":
        return ql.Actual365Fixed(ql.Actual365Fixed.NoLeap)
    if conv == "act_act_isda":
        return ql.ActualActual(ql.ActualActual.ISDA)
    if conv == "act_act_afb":
        return ql.ActualActual(ql.ActualActual.AFB)
    if conv == "act_act_icma":
        return ql.ActualActual(ql.ActualActual.ISMA)
    if conv == "30_360":
        return ql.Thirty360(ql.Thirty360.BondBasis)
    if conv == "30e_360":
        return ql.Thirty360(ql.Thirty360.European)
    if conv == "30e_360_isda":
        if "maturity" not in v:
            return None
        return ql.Thirty360(ql.Thirty360.ISDA, date(v["maturity"]))
    if conv == "30_360_us":
        return ql.Thirty360(ql.Thirty360.USA)
    if conv == "one_one":
        return ql.OneDayCounter()
    if conv == "bus_252":
        cal = ql.BespokeCalendar("cases")
        cal.addWeekend(ql.Saturday)
        cal.addWeekend(ql.Sunday)
        for h in v.get("holidays", []):
            cal.addHoliday(date(h))
        return ql.Business252(cal)
    return None


bad = checked = 0
for c in json.load(open(CASES))["cases"]:
    conv, v = c["params"]["convention"], c["value"]
    if "problem" in c:
        continue
    dc = counter(conv, v)
    if dc is None:
        continue
    a, b = date(v["start"]), date(v["end"])
    if conv == "act_act_icma":
        yf = dc.yearFraction(a, b, date(v["reference_start"]), date(v["reference_end"]))
    else:
        yf = dc.yearFraction(a, b)
    days = dc.dayCount(a, b)
    checked += 1
    if (conv != "one_one" and days != c["days"]) or abs(yf - float(c["year_fraction"])) > 1e-14:
        bad += 1
        print(conv, v["start"], v["end"], "QuantLib", days, yf, "case", c["days"], c["year_fraction"], c.get("note", ""))
print(f"{bad} of {checked} cases differ from QuantLib {ql.__version__}")
