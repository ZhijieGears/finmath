"""Reference: internalRates, annualPercentageRates, convertRates, amortiseEffectiveInterest (contract/openapi.yaml)."""
from reference import *  # noqa: F403
from ops_assets import rules_on


def flows_dated(flows, timeof):
    if any("date" not in f for f in flows):
        raise Missing("date")
    fs = sorted(flows, key=lambda f: f["date"])
    first = day(fs[0]["date"])
    return [D(f["amount"]) for f in fs], [timeof(first, day(f["date"])) for f in fs], [f["date"] for f in fs]


def times(flows, timeof):
    """Each flow's time from the first date in years, in the order given (contract RateResult times)."""
    first = min(day(f["date"]) for f in flows)
    out = []
    for f in flows:
        t = timeof(first, day(f["date"]))
        out.append(sig(div(D(t.numerator), D(t.denominator))))
    return out


def dc_time(dc):
    return lambda a, b: year_fraction(dc, a, b, "annual")[1]


def rate_result(rs, places):
    if not rs:
        return {"problem": "no_rate"}
    if len(rs) == 1:
        return {"rate": fixed(rs[0], places)}
    return {"problem": "several_rates", "rates": [fixed(r, places) for r in rs]}


def find(amounts, times, places, mode):
    if sign_changes(amounts) == 0:
        return []
    return roots(npv_dated(amounts, times), places, mode)


def op_internal(params, v):
    rp, mode = params["rate_rounding"]["places"], params["rate_rounding"]["mode"]
    try:
        extra = {}
        if params["kind"] == "dated":
            if "day_count" not in params:
                raise Missing("day_count")
            timeof = dc_time(params["day_count"])
            am, ts, _ = flows_dated(v["flows"], timeof)
            extra = {"times": times(v["flows"], timeof)}
        else:
            am, ts = [D(f["amount"]) for f in v["flows"]], [Fraction(k) for k in range(len(v["flows"]))]
    except Missing as m:
        return {"problem": "missing_field", "field": m.field}
    return {**rate_result(find(am, ts, rp, mode), rp), **extra}


def eu_time(unit):
    def t(a, b):
        days = (b - a).days
        if unit == "months":
            m = 0
            while add_months(a, m + 1) <= b:
                m += 1
            return Fraction(m, 12) + Fraction((b - add_months(a, m)).days, 365)
        if unit == "weeks":
            return Fraction(days, 7 * 52)
        if unit == "days_365":
            return Fraction(days, 365)
        return year_fraction("act_act_isda", a, b)[1]
    return t


def op_apr(params, v):
    rp, mode = params["rate_rounding"]["places"], params["rate_rounding"]["mode"]
    m = params["method"]
    if m == "eu_ccd":
        if "applicable_on" not in params:
            return {"problem": "missing_field", "field": "applicable_on"}
        try:
            rules = rules_on("eu_ccd", day(params["applicable_on"]))
        except Problem as p:
            return {"problem": p.problem}
        am, ts, _ = flows_dated(v["flows"], eu_time(params.get("time_unit", "days_leap")))
        return {**rate_result(find(am, ts, rp, mode), rp), "rules": [rules],
                "times": times(v["flows"], eu_time(params.get("time_unit", "days_leap")))}
    if "frequency" not in params:
        return {"problem": "missing_field", "field": "frequency"}
    n = D(PPY[params["frequency"]])
    am = [D(f["amount"]) for f in v["flows"]]
    ts = [Fraction(k) for k in range(len(am))]
    if sign_changes(am) == 0:
        return {"problem": "no_rate"}
    npv = npv_dated(am, ts)
    if m == "irr_simple":
        def per(R): return div(R, n)
    else:
        def per(R): return sub(power(add(ONE, R), div(ONE, n)), ONE)
    rs = roots(lambda R: npv(per(R)), rp, mode)
    out = rate_result(rs, rp)
    if len(rs) == 1:
        pr = roots(npv, rp, mode)
        if len(pr) == 1:
            out["periodic_rate"] = format(pr[0], "f")
    return out


def growth(r, f):
    k = f["kind"]
    if k == "effective":
        return ONE + r
    if k == "continuous":
        return C.exp(r)
    if k in ("nominal", "periodic"):
        if "periods" not in f:
            raise Missing("periods")
        m = D(f["periods"])
        per = div(r, m) if k == "nominal" else r
        return power(add(ONE, per), m)
    if "years" not in f:
        raise Missing("years")
    t = D(f["years"])
    g = add(ONE, mul(r, t)) if k == "simple" else ONE + r
    return power(g, div(ONE, t))


def rate_of(g, f):
    k = f["kind"]
    if k == "effective":
        return g - 1
    if k == "continuous":
        return C.ln(g)
    if k in ("nominal", "periodic"):
        if "periods" not in f:
            raise Missing("periods")
        m = D(f["periods"])
        per = sub(power(g, div(ONE, m)), ONE)
        return mul(per, m) if k == "nominal" else per
    if "years" not in f:
        raise Missing("years")
    t = D(f["years"])
    over = power(g, t)
    return div(over - 1, t) if k == "simple" else over - 1


def op_convert(params, v):
    try:
        g = growth(D(v["rate"]), v["from"])
        r = rate_of(g, v["to"])
    except Missing as m:
        return {"problem": "missing_field", "field": m.field}
    return {"rate": fixed(r, params["rate_rounding"]["places"], params["rate_rounding"]["mode"])}


def op_eir(params, v):
    sc, mode = params["rounding"]["scale"], params["rounding"]["mode"]
    rp, rmode = params["rate_rounding"]["places"], params["rate_rounding"]["mode"]
    dated = params["kind"] == "dated"
    if dated and "day_count" not in params:
        return {"problem": "missing_field", "field": "day_count"}
    if dated:
        am, ts, dates = flows_dated(v["flows"], dc_time(params["day_count"]))
    else:
        am, ts = [D(f["amount"]) for f in v["flows"]], [Fraction(k) for k in range(len(v["flows"]))]
    if "rate" in v:
        rate = D(v["rate"])
    else:
        rs = find(am, ts, 30, "half_even")
        if not rs:
            return {"problem": "no_rate"}
        if len(rs) > 1:
            return {"problem": "several_rates", "rates": [fixed(r, rp, rmode) for r in rs]}
        rate = rs[0]
    out = {"rate": fixed(rate, rp, rmode), "rows": []}
    carry = -am[0]
    for k in range(1, len(am)):
        flow = am[k]
        if k == len(am) - 1:
            it = flow - carry
        elif dated:
            dtk = ts[k] - ts[k - 1]
            it = rnd(mul(carry, sub(power(add(ONE, rate), div(D(dtk.numerator), D(dtk.denominator))), ONE)), sc, mode)
        else:
            it = rnd(mul(carry, rate), sc, mode)
        closing = carry + it - flow
        row = {"period": k}
        if dated:
            row["date"] = dates[k]
        row.update({"opening": fixed(carry, sc, mode), "interest": fixed(it, sc, mode), "flow": fixed(flow, sc, mode),
                    "closing": fixed(closing, sc, mode)})
        out["rows"].append(row)
        carry = closing
    return out
