"""Reference: yearFractions, buildSchedules, solveTimeValues, accrueInterest (contract/openapi.yaml)."""
from reference import *  # noqa: F403


def op_year_fraction(params, v):
    try:
        ref = None
        if ("reference_start" in v) != ("reference_end" in v):
            raise Missing("reference_end" if "reference_start" in v else "reference_start")
        if "reference_start" in v:
            ref = (day(v["reference_start"]), day(v["reference_end"]))
        n, f = year_fraction(params["convention"], day(v["start"]), day(v["end"]), v.get("frequency"),
                             day(v["maturity"]) if "maturity" in v else None, ref,
                             {day(h) for h in v.get("holidays", [])})
    except Missing as m:
        return {"problem": "missing_field", "field": m.field}
    except Problem as p:
        return {"problem": p.problem}
    return {"days": n, "year_fraction": sig(div(D(f.numerator), D(f.denominator)))}


def rates_of(rs, first):
    out = []
    for r in rs:
        out.append((day(r["from"]), D(r["rate"])))
    for i in range(1, len(out)):
        if out[i][0] <= out[i - 1][0]:
            raise Problem("dates_out_of_order", "rates")
    if out[0][0] > first:
        raise Problem("rates_start_late")
    return out


def rate_index(rs, d):
    i = 0
    while i + 1 < len(rs) and rs[i + 1][0] <= d:
        i += 1
    return i


def op_schedule(params, v, limit=1200):
    try:
        return schedule(params, v, limit)
    except Missing as m:
        return {"problem": "missing_field", "field": m.field}
    except Problem as p:
        out = {"problem": p.problem}
        if p.field:
            out["field"] = p.field
        return out


def schedule(params, v, limit):
    sc, mode = params["rounding"]["scale"], params["rounding"]["mode"]
    dc = params.get("day_count")
    P = D(v["principal"])
    if P <= 0:
        raise Problem("nonpositive", "principal")
    start = day(v["start"])
    for k in ("interest", "frequency"):
        if k not in v:
            raise Missing(k)
    if len(v["rates"]) > 1 and "rate_change" not in v:
        raise Missing("rate_change")
    freq = v["frequency"]
    actual = v["interest"] == "actual_days"
    split = v.get("rate_change") == "split_days"
    keep = False
    if v["method"] == "annuity" and len(v["rates"]) > 1:
        if "instalment_on_rate_change" not in v:
            raise Missing("instalment_on_rate_change")
        keep = v["instalment_on_rate_change"] == "keep"
    if "dates" in v:
        dates = [day(x) for x in v["dates"]]
        if len(dates) > limit:
            raise Problem("over_limit")
        prev = start
        for d in dates:
            if d <= prev:
                raise Problem("dates_out_of_order", "dates")
            prev = d
        more = lambda j: step(dates_given[-1], freq, j)  # noqa: E731
    else:
        if "periods" not in v:
            raise Missing("periods")
        if v["periods"] > limit:
            raise Problem("over_limit")
        if "first_payment" in v:
            dates = [step(day(v["first_payment"]), freq, k) for k in range(v["periods"])]
            more = lambda j: step(day(v["first_payment"]), freq, n - 1 + j)  # noqa: E731
        else:
            dates = [step(start, freq, k + 1) for k in range(v["periods"])]
            more = lambda j: step(start, freq, n + j)  # noqa: E731
    dates_given = list(dates)
    rs = rates_of(v["rates"], start)
    ppy = D(PPY[freq])
    n = len(dates)

    def interest(bal, k, a, b):
        i, j = rate_index(rs, a), rate_index(rs, b - dt.timedelta(1))
        regular = k > 0 or step(a, freq, 1) == b or step(b, freq, -1) == a
        if not actual and regular and (i == j or not split):
            return div(mul(bal, rs[i][1]), ppy)
        if dc is None:
            raise Missing("day_count")
        if not split:
            j = i
        s = ZERO
        for x in range(i, j + 1):
            f0 = rs[x][0] if x > i else a
            t0 = rs[x + 1][0] if x < j else b
            _, f = year_fraction(dc, f0, t0, freq, dates[-1])
            s = add(s, frac_times(f, mul(bal, rs[x][1])))
        return s

    bal, rows = P, []
    out = {}
    tot_pay = tot_int = ZERO
    prev_rate = None
    inst = fixed_p = None
    a = start
    bullet = ZERO
    changed = False
    k = -1
    while k + 1 < len(dates):
        k += 1
        b = dates[k]
        ri = rate_index(rs, a)
        raw = interest(bal, k, a, b)
        last = k == n - 1 and not (keep and changed)
        if v["method"] == "bullet":
            bullet = add(bullet, raw)
            if not last:
                a = b
                continue
        it = rnd(raw, sc, mode)
        if v["method"] == "annuity":
            r = rs[ri][1]
            if prev_rate is not None and r != prev_rate and keep:
                changed = True
            elif prev_rate is None or r != prev_rate:
                i = div(r, ppy)
                m = n - k
                if i == 0:
                    inst = rnd(div(bal, D(m)), sc, mode)
                else:
                    inst = rnd(div(mul(bal, i), sub(ONE, power(add(ONE, i), D(-m)))), sc, mode)
                if k == 0:
                    out["instalment"] = format(inst, "f")
            prev_rate = r
            pr = inst - it
            if keep and changed:
                if pr <= 0:
                    raise Problem("payment_below_interest")
                last = pr >= bal
                if not last and k == len(dates) - 1:
                    if len(dates) >= limit:
                        raise Problem("over_limit")
                    dates.append(more(len(dates) - n + 1))
            if pr < 0 and not last:
                raise Problem("payment_below_interest")
        elif v["method"] == "equal_principal":
            if k == 0:
                fixed_p = rnd(div(P, D(n)), sc, mode)
            pr = min(fixed_p, bal)
        elif v["method"] == "bullet":
            it = rnd(bullet, sc, mode)
            pr = ZERO
        else:
            pr = ZERO
        if last:
            pr = bal
        pay = pr + it
        if k == 0 and v["method"] == "equal_principal":
            out["instalment"] = fixed(pay, sc)
        bal = bal - pr
        tot_pay += pay
        tot_int += it
        rows.append({"period": len(rows) + 1, "date": iso(b), "rate": trim(rs[ri][1]), "payment": fixed(pay, sc, mode),
                     "principal": fixed(pr, sc, mode), "interest": fixed(it, sc, mode), "balance": fixed(bal, sc, mode)})
        if last:
            break
        a = b
    out["rows"] = rows
    out["total_payment"] = fixed(tot_pay, sc, mode)
    out["total_interest"] = fixed(tot_int, sc, mode)
    return out


def op_time_value(params, v):
    sc, mode = params["rounding"]["scale"], params["rounding"]["mode"]
    rp, rmode = params["rate_rounding"]["places"], params["rate_rounding"]["mode"]
    solve = v["solve"]
    vals = {}
    for k in ("rate", "periods", "present_value", "payment", "future_value"):
        if k in v:
            vals[k] = D(v[k])
        elif (k == "rate" and solve != "rate") or (k == "periods" and solve != "periods"):
            return {"problem": "missing_field", "field": k}
        else:
            vals[k] = ZERO
    if "due" not in v and ("payment" in v or solve == "payment"):
        return {"problem": "missing_field", "field": "due"}
    due = ONE if v.get("due") == "start" else ZERO
    i, n, pv, pmt, fv = (vals[k] for k in ("rate", "periods", "present_value", "payment", "future_value"))
    if solve != "rate" and 1 + i <= 0:
        return {"problem": "no_solution", "field": "rate"}

    def growth(i):
        g = power(add(ONE, i), n)
        if i == 0:
            return g, n
        return g, mul(add(ONE, mul(i, due)), div(sub(g, ONE), i))

    if solve == "future_value":
        g, a = growth(i)
        return {"result": fixed(-add(mul(pv, g), mul(pmt, a)), sc, mode)}
    if solve == "present_value":
        g, a = growth(i)
        return {"result": fixed(-div(add(fv, mul(pmt, a)), g), sc, mode)}
    if solve == "payment":
        g, a = growth(i)
        if a == 0:
            return {"problem": "no_solution"}
        return {"result": fixed(-div(add(fv, mul(pv, g)), a), sc, mode)}
    if solve == "periods":
        if i == 0:
            if pmt == 0:
                return {"problem": "no_solution"}
            return {"result": fixed(-div(pv + fv, pmt), rp, rmode)}
        p = mul(pmt, add(ONE, mul(i, due)))
        num, den = sub(p, mul(fv, i)), add(p, mul(pv, i))
        if den == 0 or num == 0 or (num > 0) != (den > 0):
            return {"problem": "no_solution"}
        return {"result": fixed(div(C.ln(div(num, den)), C.ln(add(ONE, i))), rp, rmode)}
    first = pv + (pmt if due else 0)
    lastv = fv + (pmt if not due else 0)
    if n <= 0 or sign_changes([first, pmt, lastv]) == 0:
        return {"problem": "no_solution"}

    def f(r):
        if 1 + r <= 0:
            return ZERO
        g = power(add(ONE, r), n)
        a = n if r == 0 else mul(add(ONE, mul(r, due)), div(sub(g, ONE), r))
        return add(add(mul(pv, g), mul(pmt, a)), fv)

    rs = roots(f, rp, rmode)
    if not rs:
        return {"problem": "no_solution"}
    if len(rs) > 1:
        return {"problem": "several_rates", "rates": [format(r, "f") for r in rs]}
    return {"result": format(rs[0], "f")}


DAILY = {"act_360": 360, "act_365_fixed": 365, "nl_365": 365}


def op_accrue(params, v):
    sc, mode = params["rounding"]["scale"], params["rounding"]["mode"]
    dc, how = params["day_count"], params["round"]
    a0, b0 = day(v["from"]), day(v["to"])
    if b0 < a0:
        return {"problem": "end_before_start"}
    bals = [(day(x["from"]), D(x["amount"])) for x in v["balances"]]
    if bals[0][0] > a0:
        return {"problem": "rates_start_late", "field": "balances"}
    try:
        rs = rates_of(v["rates"], a0)
    except Problem as p:
        return {"problem": p.problem}
    if how == "day" and dc not in DAILY and dc != "act_act_isda":
        return {"problem": "per_day_undefined"}
    cuts = {a0, b0}
    cuts |= {d for d, _ in bals if a0 < d < b0} | {d for d, _ in rs if a0 < d < b0}
    caps, prev = set(), a0
    for c in v.get("capitalise", []):
        d = day(c)
        if d <= prev or d > b0:
            return {"problem": "dates_out_of_order", "field": "capitalise"}
        caps.add(d)
        cuts.add(d)
        prev = d
    if dc == "act_act_isda":
        cuts |= {dt.date(y, 1, 1) for y in range(a0.year + 1, b0.year + 1) if a0 < dt.date(y, 1, 1) < b0}
    days = sorted(cuts)
    segs, capd = [], []
    added = total = since = ZERO
    raw_since = raw_total = ZERO
    for a, b in zip(days, days[1:]):
        bal = bals[rate_index(bals, a)][1] + added
        rate = rs[rate_index(rs, a)][1]
        n, f = year_fraction(dc, a, b, "annual", b0)
        raw = frac_times(f, mul(bal, rate))
        if how == "day":
            basis = DAILY.get(dc) or (366 if leap(a.year) else 365)
            daily = rnd(div(mul(bal, rate), D(basis)), sc, mode)
            raw = daily * n
            shown = raw
        else:
            shown = rnd(raw, sc, mode)
        segs.append({"from": iso(a), "to": iso(b), "days": n, "balance": trim(bal), "rate": trim(rate),
                     "interest": format(shown, "f")})
        since += shown
        raw_since = add(raw_since, raw)
        total += shown
        raw_total = add(raw_total, raw)
        if b in caps:
            amt = rnd(raw_since, sc, mode) if how == "total" else since
            capd.append({"date": iso(b), "amount": format(amt, "f")})
            added += amt
            since = raw_since = ZERO
    if how == "total":
        total = rnd(raw_total, sc, mode)
    return {"interest": fixed(total, sc, mode), "segments": segs, "capitalised": capd}
