package main

import "math"

func opYearFraction(params, v obj) obj {
	return run(func() obj {
		var ref *refPeriod
		if has(v, "reference_start") != has(v, "reference_end") {
			if has(v, "reference_start") {
				panic(missing{"reference_end"})
			}
			panic(missing{"reference_start"})
		}
		if has(v, "reference_start") {
			ref = &refPeriod{day(str(v, "reference_start")), day(str(v, "reference_end"))}
		}
		var maturity *date
		if has(v, "maturity") {
			m := day(str(v, "maturity"))
			maturity = &m
		}
		holidays := map[date]bool{}
		for _, h := range list(v, "holidays") {
			holidays[day(asStr(h))] = true
		}
		n, f := yearFraction(str(params, "convention"), day(str(v, "start")), day(str(v, "end")), str(v, "frequency"), maturity, ref, holidays)
		return obj{"days": n, "year_fraction": sig(ratD(f))}
	})
}

type dated struct {
	from date
	x    D
}

func ratesOf(rs []any, first date) []dated {
	var out []dated
	for _, r := range rs {
		m := asObj(r)
		out = append(out, dated{day(str(m, "from")), decOf(m, "rate")})
	}
	for i := 1; i < len(out); i++ {
		if !out[i].from.After(out[i-1].from) {
			panic(problem{"dates_out_of_order", "rates"})
		}
	}
	if out[0].from.After(first) {
		panic(problem{problem: "rates_start_late"})
	}
	return out
}

func rateIndex(rs []dated, d date) int {
	i := 0
	for i+1 < len(rs) && !rs[i+1].from.After(d) {
		i++
	}
	return i
}

const scheduleLimit = 1200

func opSchedule(params, v obj) obj {
	return run(func() obj { return schedule(params, v, scheduleLimit) })
}

func schedule(params, v obj, limit int) obj {
	sc, mode := rounding(params, "rounding", "scale")
	dc := str(params, "day_count")
	P := decOf(v, "principal")
	if P.Sign() <= 0 {
		panic(problem{"nonpositive", "principal"})
	}
	start := day(str(v, "start"))
	for _, k := range []string{"interest", "frequency"} {
		if !has(v, k) {
			panic(missing{k})
		}
	}
	if len(list(v, "rates")) > 1 && !has(v, "rate_change") {
		panic(missing{"rate_change"})
	}
	freq := str(v, "frequency")
	actual := str(v, "interest") == "actual_days"
	split := str(v, "rate_change") == "split_days"
	method := str(v, "method")
	keep := false
	if method == "annuity" && len(list(v, "rates")) > 1 {
		if !has(v, "instalment_on_rate_change") {
			panic(missing{"instalment_on_rate_change"})
		}
		keep = str(v, "instalment_on_rate_change") == "keep"
	}
	var dates []date
	var more func(j int) date
	n := 0
	if has(v, "dates") {
		for _, x := range list(v, "dates") {
			dates = append(dates, day(asStr(x)))
		}
		if len(dates) > limit {
			panic(problem{problem: "over_limit"})
		}
		prev := start
		for _, d := range dates {
			if !d.After(prev) {
				panic(problem{"dates_out_of_order", "dates"})
			}
			prev = d
		}
		lastGiven := dates[len(dates)-1]
		more = func(j int) date { return step(lastGiven, freq, j) }
	} else {
		if !has(v, "periods") {
			panic(missing{"periods"})
		}
		periods := integer(v, "periods")
		if periods > limit {
			panic(problem{problem: "over_limit"})
		}
		if has(v, "first_payment") {
			fp := day(str(v, "first_payment"))
			if !fp.After(start) {
				panic(problem{"dates_out_of_order", "first_payment"})
			}
			for k := range periods {
				dates = append(dates, step(fp, freq, k))
			}
			more = func(j int) date { return step(fp, freq, n-1+j) }
		} else {
			for k := range periods {
				dates = append(dates, step(start, freq, k+1))
			}
			more = func(j int) date { return step(start, freq, n+j) }
		}
	}
	rs := ratesOf(list(v, "rates"), start)
	perYear := num(int64(ppy[freq]))
	n = len(dates)

	interest := func(bal D, k int, a, b date) D {
		i, j := rateIndex(rs, a), rateIndex(rs, addDays(b, -1))
		regular := k > 0 || step(a, freq, 1).Equal(b) || step(b, freq, -1).Equal(a)
		if !actual && regular && (i == j || !split) {
			return div(mul(bal, rs[i].x), perYear)
		}
		if dc == "" {
			panic(missing{"day_count"})
		}
		if !split {
			j = i
		}
		s := zero
		last := dates[len(dates)-1]
		for x := i; x <= j; x++ {
			f0, t0 := a, b
			if x > i {
				f0 = rs[x].from
			}
			if x < j {
				t0 = rs[x+1].from
			}
			_, f := yearFraction(dc, f0, t0, freq, &last, nil, nil)
			s = add(s, fracTimes(f, mul(bal, rs[x].x)))
		}
		return s
	}

	bal := P
	rows := []any{}
	out := obj{}
	totPay, totInt := zero, zero
	var prevRate, inst, fixedP D
	a := start
	bullet := zero
	changed := false
	for k := 0; k < len(dates); k++ {
		b := dates[k]
		ri := rateIndex(rs, a)
		raw := interest(bal, k, a, b)
		last := k == n-1 && (!keep || !changed)
		if method == "bullet" {
			bullet = add(bullet, raw)
			if !last {
				a = b
				continue
			}
		}
		it := rnd(raw, sc, mode)
		var pr D
		switch method {
		case "annuity":
			r := rs[ri].x
			switch {
			case prevRate != nil && cmp(r, prevRate) != 0 && keep:
				changed = true
			case prevRate == nil || cmp(r, prevRate) != 0:
				i := div(r, perYear)
				m := n - k
				if i.IsZero() {
					inst = rnd(div(bal, num(int64(m))), sc, mode)
				} else {
					inst = rnd(div(mul(bal, i), sub(one, power(add(one, i), num(int64(-m))))), sc, mode)
				}
				if k == 0 {
					out["instalment"] = text(inst)
				}
			}
			prevRate = r
			pr = sub(inst, it)
			if keep && changed {
				if pr.Sign() <= 0 {
					panic(problem{problem: "payment_below_interest"})
				}
				last = cmp(pr, bal) >= 0
				if !last && k == len(dates)-1 {
					if len(dates) >= limit {
						panic(problem{problem: "over_limit"})
					}
					dates = append(dates, more(len(dates)-n+1))
				}
			}
			if pr.Sign() < 0 && !last {
				panic(problem{problem: "payment_below_interest"})
			}
		case "equal_principal":
			if k == 0 {
				fixedP = rnd(div(P, num(int64(n))), sc, mode)
			}
			pr = fixedP
			if cmp(bal, pr) < 0 {
				pr = bal
			}
		case "bullet":
			it = rnd(bullet, sc, mode)
			pr = zero
		default:
			pr = zero
		}
		if last {
			pr = bal
		}
		pay := add(pr, it)
		if k == 0 && method == "equal_principal" {
			out["instalment"] = fixed(pay, sc, "half_even")
		}
		bal = sub(bal, pr)
		totPay = add(totPay, pay)
		totInt = add(totInt, it)
		rows = append(rows, obj{
			"period": len(rows) + 1, "date": iso(b), "rate": trim(rs[ri].x), "payment": fixed(pay, sc, mode),
			"principal": fixed(pr, sc, mode), "interest": fixed(it, sc, mode), "balance": fixed(bal, sc, mode),
		})
		if last {
			break
		}
		a = b
	}
	out["rows"] = rows
	out["total_payment"] = fixed(totPay, sc, mode)
	out["total_interest"] = fixed(totInt, sc, mode)
	return out
}

func opTimeValue(params, v obj) obj {
	sc, mode := rounding(params, "rounding", "scale")
	rp, rmode := rounding(params, "rate_rounding", "places")
	solve := str(v, "solve")
	vals := map[string]D{}
	for _, k := range []string{"rate", "periods", "present_value", "payment", "future_value"} {
		switch {
		case has(v, k):
			vals[k] = decOf(v, k)
		case (k == "rate" && solve != "rate") || (k == "periods" && solve != "periods"):
			return obj{"problem": "missing_field", "field": k}
		default:
			vals[k] = zero
		}
	}
	if !has(v, "due") && (has(v, "payment") || solve == "payment") {
		return obj{"problem": "missing_field", "field": "due"}
	}
	due := zero
	if str(v, "due") == "start" {
		due = one
	}
	i, n, pv, pmt, fv := vals["rate"], vals["periods"], vals["present_value"], vals["payment"], vals["future_value"]
	if solve != "rate" && add(one, i).Sign() <= 0 {
		return obj{"problem": "no_solution", "field": "rate"}
	}
	growth := func(i D) (D, D) {
		g := power(add(one, i), n)
		if i.IsZero() {
			return g, n
		}
		return g, mul(add(one, mul(i, due)), div(sub(g, one), i))
	}
	result := func(x D, places int, m string) obj { return obj{"result": fixed(x, places, m)} }
	switch solve {
	case "future_value":
		g, a := growth(i)
		return result(neg(add(mul(pv, g), mul(pmt, a))), sc, mode)
	case "present_value":
		g, a := growth(i)
		return result(neg(div(add(fv, mul(pmt, a)), g)), sc, mode)
	case "payment":
		g, a := growth(i)
		if a.IsZero() {
			return obj{"problem": "no_solution"}
		}
		return result(neg(div(add(fv, mul(pv, g)), a)), sc, mode)
	case "periods":
		if i.IsZero() {
			if pmt.IsZero() {
				return obj{"problem": "no_solution"}
			}
			return result(neg(div(add(pv, fv), pmt)), rp, rmode)
		}
		p := mul(pmt, add(one, mul(i, due)))
		nu, de := sub(p, mul(fv, i)), add(p, mul(pv, i))
		if de.IsZero() || nu.IsZero() || (nu.Sign() > 0) != (de.Sign() > 0) {
			return obj{"problem": "no_solution"}
		}
		return result(div(lnD(div(nu, de)), lnD(add(one, i))), rp, rmode)
	}
	first, lastv := pv, add(fv, pmt)
	if due.Sign() > 0 {
		first, lastv = add(pv, pmt), fv
	}
	if n.Sign() <= 0 || signChanges([]D{first, pmt, lastv}) == 0 {
		return obj{"problem": "no_solution"}
	}
	f := func(r D) D {
		g := add(one, r)
		if g.Sign() <= 0 {
			return zero
		}
		g = power(g, n)
		a := n
		if !r.IsZero() {
			a = mul(add(one, mul(r, due)), div(sub(g, one), r))
		}
		return add(add(mul(pv, g), mul(pmt, a)), fv)
	}
	pvF, _ := pv.Float64()
	pmtF, _ := pmt.Float64()
	fvF, _ := fv.Float64()
	nF, _ := n.Float64()
	dueF, _ := due.Float64()
	est := func(r float64) (float64, float64) {
		if 1+r <= 0 {
			return 0, 1
		}
		g := math.Pow(1+r, nF)
		a := nF
		if r != 0 {
			a = (1 + r*dueF) * (g - 1) / r
		}
		return pvF*g + pmtF*a + fvF, math.Abs(pvF*g) + math.Abs(pmtF*a) + math.Abs(fvF)
	}
	rs := roots(f, est, rp, rmode)
	switch len(rs) {
	case 0:
		return obj{"problem": "no_solution"}
	case 1:
		return obj{"result": text(rs[0])}
	}
	var all []any
	for _, r := range rs {
		all = append(all, text(r))
	}
	return obj{"problem": "several_rates", "rates": all}
}

var daily = map[string]int64{"act_360": 360, "act_365_fixed": 365, "nl_365": 365}

func opAccrue(params, v obj) obj {
	sc, mode := rounding(params, "rounding", "scale")
	dc, how := str(params, "day_count"), str(params, "round")
	a0, b0 := day(str(v, "from")), day(str(v, "to"))
	if b0.Before(a0) {
		return obj{"problem": "end_before_start"}
	}
	var bals []dated
	for _, x := range list(v, "balances") {
		m := asObj(x)
		bals = append(bals, dated{day(str(m, "from")), decOf(m, "amount")})
		if n := len(bals); n > 1 && !bals[n-1].from.After(bals[n-2].from) {
			return obj{"problem": "dates_out_of_order", "field": "balances"}
		}
	}
	if bals[0].from.After(a0) {
		return obj{"problem": "rates_start_late", "field": "balances"}
	}
	var rs []dated
	if p := run(func() obj { rs = ratesOf(list(v, "rates"), a0); return nil }); p != nil {
		delete(p, "field")
		return p
	}
	_, perDay := daily[dc]
	if how == "day" && !perDay && dc != "act_act_isda" {
		return obj{"problem": "per_day_undefined"}
	}
	cuts := []date{a0, b0}
	inside := func(d date) bool { return a0.Before(d) && d.Before(b0) }
	for _, x := range bals {
		if inside(x.from) {
			cuts = append(cuts, x.from)
		}
	}
	for _, x := range rs {
		if inside(x.from) {
			cuts = append(cuts, x.from)
		}
	}
	caps := map[date]bool{}
	prev := a0
	for _, c := range list(v, "capitalise") {
		d := day(asStr(c))
		if !d.After(prev) || d.After(b0) {
			return obj{"problem": "dates_out_of_order", "field": "capitalise"}
		}
		caps[d] = true
		cuts = append(cuts, d)
		prev = d
	}
	if dc == "act_act_isda" {
		for y := a0.Year() + 1; y <= b0.Year(); y++ {
			if d := ymd(y, 1, 1); inside(d) {
				cuts = append(cuts, d)
			}
		}
	}
	days := sortedUnique(cuts)
	segs, capd := []any{}, []any{}
	added, total, since := zero, zero, zero
	rawSince, rawTotal := zero, zero
	for k := 0; k+1 < len(days); k++ {
		a, b := days[k], days[k+1]
		bal := add(bals[rateIndex(bals, a)].x, added)
		rate := rs[rateIndex(rs, a)].x
		n, f := yearFraction(dc, a, b, "annual", &b0, nil, nil)
		raw := fracTimes(f, mul(bal, rate))
		var shown D
		if how == "day" {
			basis, ok := daily[dc]
			if !ok {
				basis = 365
				if leap(a.Year()) {
					basis = 366
				}
			}
			d := rnd(div(mul(bal, rate), num(basis)), sc, mode)
			raw = mul(d, num(int64(n)))
			shown = raw
		} else {
			shown = rnd(raw, sc, mode)
		}
		segs = append(segs, obj{"from": iso(a), "to": iso(b), "days": n, "balance": trim(bal), "rate": trim(rate), "interest": text(shown)})
		since = add(since, shown)
		rawSince = add(rawSince, raw)
		total = add(total, shown)
		rawTotal = add(rawTotal, raw)
		if caps[b] {
			amt := since
			if how == "total" {
				amt = rnd(rawSince, sc, mode)
			}
			capd = append(capd, obj{"date": iso(b), "amount": text(amt)})
			added = add(added, amt)
			since, rawSince = zero, zero
		}
	}
	if how == "total" {
		total = rnd(rawTotal, sc, mode)
	}
	return obj{"interest": fixed(total, sc, mode), "segments": segs, "capitalised": capd}
}
