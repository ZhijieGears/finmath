"""Reference: depreciate, compareDepreciation, costInventory, measureLeases (contract/openapi.yaml)."""
from reference import *  # noqa: F403


def year_amounts(cost, salvage, m):
    if m["life_months"] % 12:
        raise Problem("not_whole_years")
    n = m["life_months"] // 12
    base = cost - salvage
    kind = m["kind"]
    if kind == "sum_of_years_digits":
        s = D(n * (n + 1) // 2)
        if "ascending" not in m:
            raise Missing("ascending")
        return [div(mul(base, D(y if m["ascending"] else n - y + 1)), s) for y in range(1, n + 1)]
    out, book = [], cost
    if kind == "double_declining_cn":
        if n == 1:
            return [base]
        rate = div(D(2), D(n))
        for y in range(1, n - 1):
            d = mul(book, rate)
            out.append(d)
            book -= d
        half = div(book - salvage, D(2))
        return out + [half, book - salvage - half]
    if kind == "declining_balance_es":
        coef = D("1.5") if n < 5 else D(2) if n < 8 else D("2.5")
        rate = max(div(coef, D(n)), D("0.11"))
    else:
        if "factor" not in m:
            raise Missing("factor")
        if "switch_to_straight_line" not in m:
            raise Missing("switch_to_straight_line")
        rate = div(D(m["factor"]), D(n))
    switched = False
    for y in range(1, n + 1):
        left = book - salvage
        if y == n:
            d = left
        else:
            d = mul(book, rate)
            if m.get("switch_to_straight_line"):
                sl = div(left, D(n - y + 1))
                if switched or d < sl:
                    d, switched = sl, True
            d = min(d, left)
        out.append(d)
        book -= d
    return out


def months(cost, start, m, sc, mode):
    """[(year, month, amount)] per the contract's depreciate."""
    if "salvage" not in m:
        raise Missing("salvage")
    salvage = D(m["salvage"])
    if cost <= 0:
        raise Problem("nonpositive", "cost")
    if salvage < 0 or salvage > cost:
        raise Problem("nonpositive", "salvage")
    y, mo, d = start.year, start.month, start.day
    if "start_rule" not in m:
        raise Missing("start_rule")
    rule = m["start_rule"]
    f = Fraction(1)
    if rule == "next_month":
        mo += 1
        if mo > 12:
            y, mo = y + 1, 1
    elif rule == "day_pro_rata":
        md = mdays(y, mo)
        f = Fraction(md - d + 1, md)
    base = cost - salvage
    life = m["life_months"]
    plug = True
    if m["kind"] == "units_of_production":
        if "total_units" not in m:
            raise Missing("total_units")
        total = D(m["total_units"])
        if total <= 0:
            raise Problem("nonpositive", "total_units")
        if not m.get("units"):
            raise Missing("units")
        units = [D(u) for u in m["units"]]
        if any(u < 0 for u in units):
            raise Problem("nonpositive", "units")
        if sum(units) > total:
            raise Problem("out_of_range", "units")
        amounts = [div(mul(base, u), total) for u in units]
        plug = sum(units) == total
    else:
        if m["kind"] == "straight_line":
            def amount(u0, u1):
                w = u1 - u0
                return div(mul(base, D(w.numerator)), D(w.denominator * life))
        else:
            years = year_amounts(cost, salvage, m)

            def amount(u0, u1):
                s = ZERO
                for yi, a in enumerate(years):
                    lo, hi = max(u0, Fraction(12 * yi)), min(u1, Fraction(12 * yi + 12))
                    if lo < hi:
                        w = hi - lo
                        s = add(s, div(mul(a, D(w.numerator)), D(w.denominator * 12)))
                return s
        amounts, u0, j = [], Fraction(0), 0
        while True:
            u1 = min(f + j, Fraction(life))
            amounts.append(amount(u0, u1))
            if u1 == life:
                break
            u0, j = u1, j + 1
    out, acc, exact = [], ZERO, ZERO
    for i, a in enumerate(amounts):
        exact = add(exact, a)
        r = rnd(exact, sc, mode) - acc
        if plug and i == len(amounts) - 1:
            r = base - acc
        acc += r
        out.append((y, mo, r))
        mo += 1
        if mo > 12:
            y, mo = y + 1, 1
    return out


# Directive 2008/48/EC article 27 (as corrected), Directive (EU) 2023/2225 articles 47–48, 企业会计准则第4号 (2006),
# Ley 27/2014 disposición final duodécima: each version from the day it applies.
RULES = {
    "eu_ccd": [(dt.date(2010, 6, 11), "Directive 2008/48/EC annex I"),
               (dt.date(2026, 11, 20), "Directive (EU) 2023/2225 annex III")],
    "double_declining_cn": [(dt.date(2007, 1, 1), "企业会计准则第4号—固定资产（2006）应用指南")],
    "declining_balance_es": [(dt.date(2015, 1, 1), "Ley 27/2014 artículo 12.1.b")],
}


def rules_on(kind, d):
    names = [n for f, n in RULES.get(kind, []) if f <= d]
    if kind in RULES and not names:
        raise Problem("no_rules")
    return names[-1] if names else None


def grouped(ms, by_year, end):
    out = []
    for y, m, a in ms:
        label = f"{y}-{m:02d}" if not by_year else str(y + 1 if m > end else y)
        if out and out[-1][0] == label:
            out[-1][1] += a
        else:
            out.append([label, a])
    return out


def op_depreciate(params, v):
    sc, mode = params["rounding"]["scale"], params["rounding"]["mode"]
    cost = D(v["cost"])
    try:
        ms = months(cost, day(v["start"]), v["method"], sc, mode)
        rules = rules_on(v["method"]["kind"], day(v["start"]))
    except Missing as m:
        return {"problem": "missing_field", "field": m.field}
    except Problem as p:
        return {"problem": p.problem, **({"field": p.field} if p.field else {})}
    by_year = params.get("group") == "year"
    if by_year and "fiscal_year_end_month" not in params:
        return {"problem": "missing_field", "field": "fiscal_year_end_month"}
    rows, acc = [], ZERO
    for label, a in grouped(ms, by_year, params.get("fiscal_year_end_month")):
        acc += a
        rows.append({"period": label, "depreciation": fixed(a, sc, mode), "accumulated": fixed(acc, sc, mode),
                     "book_value": fixed(cost - acc, sc, mode)})
    out = {"rows": rows, "total": fixed(acc, sc, mode)}
    if rules:
        out["rules"] = [rules]
    return out


def op_compare(params, v):
    sc, mode = params["rounding"]["scale"], params["rounding"]["mode"]
    if "fiscal_year_end_month" not in params:
        return {"problem": "missing_field", "field": "fiscal_year_end_month"}
    end = params["fiscal_year_end_month"]
    cost = D(v["cost"])
    years, rules = [], []
    for which in ("book", "tax"):
        try:
            years.append(dict((l, a) for l, a in grouped(months(cost, day(v["start"]), v[which], sc, mode), True, end)))
            r = rules_on(v[which]["kind"], day(v["start"]))
            if r and r not in rules:
                rules.append(r)
        except Missing as m:
            return {"problem": "missing_field", "field": which + "." + m.field}
        except Problem as p:
            return {"problem": p.problem, **({"field": which + "." + p.field} if p.field else {})}
    rows, temp = [], ZERO
    for label in sorted(set(years[0]) | set(years[1])):
        b, t = years[0].get(label, ZERO), years[1].get(label, ZERO)
        temp += t - b
        row = {"period": label, "book": fixed(b, sc, mode), "tax": fixed(t, sc, mode), "difference": fixed(t - b, sc, mode),
               "temporary_difference": fixed(temp, sc, mode)}
        if "tax_rate" in v:
            row["deferred_tax"] = fixed(mul(temp, D(v["tax_rate"])), sc, mode)
        rows.append(row)
    return {"rows": rows, **({"rules": rules} if rules else {})}


def op_inventory(params, v):
    sc, mode = params["rounding"]["scale"], params["rounding"]["mode"]
    method = params["method"]
    ucr = params.get("unit_cost_rounding")

    def unit_cost(c, q):
        u = div(c, q)
        return rnd(u, ucr["scale"], ucr["mode"]) if ucr else u

    oq = D(v.get("opening", {}).get("quantity", "0"))
    oc = D(v.get("opening", {}).get("cost", "0"))
    if any(m["kind"] == "receipt" and "cost" not in m for m in v["movements"]):
        return {"problem": "missing_field", "field": "cost"}
    mv = [(m["kind"] == "issue", D(m["quantity"]), D(m.get("cost", "0"))) for m in v["movements"]]
    layers = [[oq, oc]] if oq > 0 or oc != 0 else []
    unit = None
    if method == "periodic_average":
        q = oq + sum(x[1] for x in mv if not x[0])
        c = oc + sum(x[2] for x in mv if not x[0])
        if q > 0:
            unit = unit_cost(c, q)
    bq, bc = oq, oc
    rows = []
    iq = ic = ZERO
    for i, (issue, q, c) in enumerate(mv):
        if not issue:
            bq, bc = bq + q, bc + c
            layers.append([q, c])
            if method == "moving_average":
                unit = unit_cost(bc, bq)
            rows.append({"quantity": trim(q), "cost": format(c, "f"), "balance_quantity": trim(bq), "balance_cost": fixed(bc, sc, mode)})
            continue
        if bq < q:
            return {"problem": "insufficient_quantity", "movement": i}
        if method == "fifo":
            cost, left = ZERO, q
            while left > 0 and layers:
                lq, lc = layers[0]
                if left >= lq:
                    cost += lc
                    left -= lq
                    layers.pop(0)
                    continue
                part = rnd(mul(left, unit_cost(lc, lq)), sc, mode)
                cost += part
                layers[0] = [lq - left, lc - part]
                left = ZERO
        else:
            if unit is None and bq > 0:
                unit = unit_cost(bc, bq)
            cost = rnd(mul(q, unit), sc, mode)
            if method == "moving_average" and q == bq:
                cost = bc
        bq, bc = bq - q, bc - cost
        iq, ic = iq + q, ic + cost
        rows.append({"quantity": trim(q), "cost": fixed(cost, sc, mode), "balance_quantity": trim(bq), "balance_cost": fixed(bc, sc, mode)})
    if method == "periodic_average" and bq == 0 and bc != 0:
        for i in range(len(mv) - 1, -1, -1):
            if mv[i][0]:
                rows[i]["cost"] = fixed(D(rows[i]["cost"]) + bc, sc, mode)
                rows[i]["balance_cost"] = fixed(ZERO, sc, mode)
                ic += bc
                bc = ZERO
                break
    out = {"movements": rows}
    if unit is not None:
        out["unit_cost"] = trim(unit)
    out.update({"issued_quantity": trim(iq), "issued_cost": fixed(ic, sc, mode), "closing_quantity": trim(bq),
                "closing_cost": fixed(bc, sc, mode)})
    return out


def op_lease(params, v):
    sc, mode = params["rounding"]["scale"], params["rounding"]["mode"]
    for k in ("frequency", "timing", "rate_basis"):
        if k not in v:
            return {"problem": "missing_field", "field": k}
    if params["standard"] != "asc842_operating" and "rou_periods" not in v:
        return {"problem": "missing_field", "field": "rou_periods"}
    pays = [D(p) for p in v["payments"]]
    n = len(pays) if len(pays) > 1 else v.get("periods", 1)
    if len(pays) == 1:
        pays = pays * n
    freq = v["frequency"]
    m = D(PPY[freq])
    annual = D(v["rate"])
    i = sub(power(add(ONE, annual), div(ONE, m)), ONE) if v["rate_basis"] == "effective" else div(annual, m)
    adv = v["timing"] == "advance"
    ex = {k: D(v.get(k, "0")) for k in ("prepaid", "initial_direct_costs", "restoration_costs", "incentives")}
    v1 = div(ONE, add(ONE, i))
    pv, factor = ZERO, ONE if adv else v1
    for p in pays:
        pv = add(pv, mul(p, factor))
        factor = mul(factor, v1)
    liab = rnd(pv, sc, mode)
    rou = liab + ex["prepaid"] + ex["initial_direct_costs"] + ex["restoration_costs"] - ex["incentives"]
    out = {"liability": format(liab, "f"), "right_of_use": format(rou, "f"), "rows": []}
    rp = None if params["standard"] == "asc842_operating" else v["rou_periods"]
    op = params["standard"] == "asc842_operating"
    rows = n if op else max(n, rp)
    total = sum(pays) + ex["initial_direct_costs"] + ex["prepaid"] - ex["incentives"]
    cost = rnd(div(total, D(n)), sc, mode)
    dep = ZERO if rp is None else rnd(div(rou, D(rp)), sc, mode)
    cost_so_far = dep_so_far = ZERO
    start = day(v["commencement"])
    for k in range(rows):
        p = pays[k] if k < n else ZERO
        base = liab - p if adv else liab
        if k >= n:
            it = ZERO
        elif k == n - 1:
            it = -base if adv else p - liab
        else:
            it = rnd(mul(base, i), sc, mode)
        liab = liab + it - p
        row = {"period": k + 1, "date": iso(step(start, freq, k)), "payment": fixed(p, sc, mode), "interest": fixed(it, sc, mode)}
        if op:
            c = total - cost_so_far if k == n - 1 else cost
            cost_so_far += c
            d = c - it
        elif k < rp:
            d = rou - dep_so_far if k == rp - 1 else dep
        else:
            d = ZERO
        dep_so_far += d
        row.update({"liability": fixed(liab, sc, mode), "depreciation": fixed(d, sc, mode),
                    "right_of_use": fixed(rou - dep_so_far, sc, mode)})
        if op:
            row["lease_cost"] = fixed(c, sc, mode)
        out["rows"].append(row)
    return out
