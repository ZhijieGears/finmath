package main

import (
	"math"
	"math/big"
	"slices"
)

type flow struct {
	date   string
	amount D
}

func flowsOf(v obj) []flow {
	var out []flow
	for _, f := range list(v, "flows") {
		m := asObj(f)
		out = append(out, flow{str(m, "date"), decOf(m, "amount")})
	}
	return out
}

type timeOf func(a, b date) *big.Rat

func flowsDated(fs []flow, t timeOf) ([]D, []*big.Rat, []string) {
	for _, f := range fs {
		if f.date == "" {
			panic(missing{"date"})
		}
	}
	s := slices.Clone(fs)
	slices.SortStableFunc(s, func(a, b flow) int {
		switch {
		case a.date < b.date:
			return -1
		case a.date > b.date:
			return 1
		}
		return 0
	})
	first := day(s[0].date)
	var am []D
	var ts []*big.Rat
	var ds []string
	for _, f := range s {
		am = append(am, f.amount)
		ts = append(ts, t(first, day(f.date)))
		ds = append(ds, f.date)
	}
	return am, ts, ds
}

func times(fs []flow, t timeOf) []any {
	first := day(fs[0].date)
	for _, f := range fs {
		if d := day(f.date); d.Before(first) {
			first = d
		}
	}
	out := []any{}
	for _, f := range fs {
		out = append(out, sig(ratD(t(first, day(f.date)))))
	}
	return out
}

func dcTime(dc string) timeOf {
	return func(a, b date) *big.Rat { _, f := yearFraction(dc, a, b, "annual", nil, nil, nil); return f }
}

func rateResult(rs []D, places int) obj {
	switch len(rs) {
	case 0:
		return obj{"problem": "no_rate"}
	case 1:
		return obj{"rate": fixed(rs[0], places, "half_even")}
	}
	var all []any
	for _, r := range rs {
		all = append(all, fixed(r, places, "half_even"))
	}
	return obj{"problem": "several_rates", "rates": all}
}

func find(amounts []D, ts []*big.Rat, places int, mode string) []D {
	if signChanges(amounts) == 0 {
		return nil
	}
	f, est := npvDated(amounts, ts)
	return roots(f, est, places, mode)
}

func periodicTimes(n int) []*big.Rat {
	out := make([]*big.Rat, n)
	for k := range n {
		out[k] = rat(k, 1)
	}
	return out
}

func amountsOf(fs []flow) []D {
	out := make([]D, len(fs))
	for i, f := range fs {
		out[i] = f.amount
	}
	return out
}

func opInternal(params, v obj) obj {
	rp, mode := rounding(params, "rate_rounding", "places")
	return run(func() obj {
		fs := flowsOf(v)
		if str(params, "kind") == "dated" {
			if !has(params, "day_count") {
				panic(missing{"day_count"})
			}
			t := dcTime(str(params, "day_count"))
			am, ts, _ := flowsDated(fs, t)
			out := rateResult(find(am, ts, rp, mode), rp)
			out["times"] = times(fs, t)
			return out
		}
		return rateResult(find(amountsOf(fs), periodicTimes(len(fs)), rp, mode), rp)
	})
}

// euTime is the time of Directive 2008/48/EC annex I remark (c) and Directive (EU) 2023/2225 annex III remark (c)
// in the request's time_unit: whole months as twelfths and the remaining days ÷ 365, weeks as 1/52, or days.
func euTime(unit string) timeOf {
	return func(a, b date) *big.Rat {
		days := daysBetween(a, b)
		switch unit {
		case "months":
			m := 0
			for !addMonths(a, m+1).After(b) {
				m++
			}
			f := rat(m, 12)
			return f.Add(f, rat(daysBetween(addMonths(a, m), b), 365))
		case "weeks":
			return rat(days, 7*52)
		case "days_365":
			return rat(days, 365)
		}
		_, f := yearFraction("act_act_isda", a, b, "", nil, nil, nil)
		return f
	}
}

func opAPR(params, v obj) obj {
	rp, mode := rounding(params, "rate_rounding", "places")
	method := str(params, "method")
	fs := flowsOf(v)
	if method == "eu_ccd" {
		if !has(params, "applicable_on") {
			return obj{"problem": "missing_field", "field": "applicable_on"}
		}
		var rules string
		if p := run(func() obj { rules = rulesOn("eu_ccd", day(str(params, "applicable_on"))); return nil }); p != nil {
			return p
		}
		unit := "days_leap"
		if has(params, "time_unit") {
			unit = str(params, "time_unit")
		}
		am, ts, _ := flowsDated(fs, euTime(unit))
		out := rateResult(find(am, ts, rp, mode), rp)
		out["rules"] = []any{rules}
		out["times"] = times(fs, euTime(unit))
		return out
	}
	if !has(params, "frequency") {
		return obj{"problem": "missing_field", "field": "frequency"}
	}
	n := num(int64(ppy[str(params, "frequency")]))
	am := amountsOf(fs)
	if signChanges(am) == 0 {
		return obj{"problem": "no_rate"}
	}
	npv, est := npvDated(am, periodicTimes(len(am)))
	nf, _ := n.Float64()
	per := func(r D) D { return sub(power(add(one, r), div(one, n)), one) }
	perF := func(r float64) float64 { return math.Pow(1+r, 1/nf) - 1 }
	if method == "irr_simple" {
		per = func(r D) D { return div(r, n) }
		perF = func(r float64) float64 { return r / nf }
	}
	rs := roots(func(r D) D { return npv(per(r)) }, func(r float64) (float64, float64) { return est(perF(r)) }, rp, mode)
	out := rateResult(rs, rp)
	if len(rs) == 1 {
		if pr := roots(npv, est, rp, mode); len(pr) == 1 {
			out["periodic_rate"] = text(pr[0])
		}
	}
	return out
}

func growth(r D, f obj) D {
	switch k := str(f, "kind"); k {
	case "effective":
		return add(one, r)
	case "continuous":
		return expD(r)
	case "nominal", "periodic":
		if !has(f, "periods") {
			panic(missing{"periods"})
		}
		m := num(int64(integer(f, "periods")))
		per := r
		if k == "nominal" {
			per = div(r, m)
		}
		return power(positiveBase(add(one, per)), m)
	default:
		t := yearsOf(f)
		g := add(one, r)
		if k == "simple" {
			g = add(one, mul(r, t))
		}
		return power(positiveBase(g), div(one, t))
	}
}

func positiveBase(b D) D {
	if b.Sign() <= 0 {
		panic(problem{problem: "no_solution"})
	}
	return b
}

func yearsOf(f obj) D {
	if !has(f, "years") {
		panic(missing{"years"})
	}
	t := decOf(f, "years")
	if t.Sign() <= 0 {
		panic(problem{"nonpositive", "years"})
	}
	return t
}

func rateOf(g D, f obj) D {
	switch k := str(f, "kind"); k {
	case "effective":
		return sub(g, one)
	case "continuous":
		return lnD(g)
	case "nominal", "periodic":
		if !has(f, "periods") {
			panic(missing{"periods"})
		}
		m := num(int64(integer(f, "periods")))
		per := sub(power(g, div(one, m)), one)
		if k == "nominal" {
			return mul(per, m)
		}
		return per
	default:
		t := yearsOf(f)
		over := power(g, t)
		if k == "simple" {
			return div(sub(over, one), t)
		}
		return sub(over, one)
	}
}

func opConvert(params, v obj) obj {
	rp, mode := rounding(params, "rate_rounding", "places")
	return run(func() obj {
		r := rateOf(positiveBase(growth(decOf(v, "rate"), object(v, "from"))), object(v, "to"))
		return obj{"rate": fixed(r, rp, mode)}
	})
}

func opEIR(params, v obj) obj {
	sc, mode := rounding(params, "rounding", "scale")
	rp, rmode := rounding(params, "rate_rounding", "places")
	isDated := str(params, "kind") == "dated"
	if isDated && !has(params, "day_count") {
		return obj{"problem": "missing_field", "field": "day_count"}
	}
	fs := flowsOf(v)
	var am []D
	var ts []*big.Rat
	var dates []string
	if isDated {
		am, ts, dates = flowsDated(fs, dcTime(str(params, "day_count")))
	} else {
		am, ts = amountsOf(fs), periodicTimes(len(fs))
	}
	var rate D
	if has(v, "rate") {
		rate = decOf(v, "rate")
	} else {
		rs := find(am, ts, 30, "half_even")
		switch len(rs) {
		case 0:
			return obj{"problem": "no_rate"}
		case 1:
			rate = rs[0]
		default:
			var all []any
			for _, r := range rs {
				all = append(all, fixed(r, rp, rmode))
			}
			return obj{"problem": "several_rates", "rates": all}
		}
	}
	if add(one, rate).Sign() <= 0 {
		return obj{"problem": "out_of_range", "field": "rate"}
	}
	rows := []any{}
	carry := neg(am[0])
	for k := 1; k < len(am); k++ {
		fl := am[k]
		var it D
		switch {
		case k == len(am)-1:
			it = sub(fl, carry)
		case isDated:
			dt := new(big.Rat).Sub(ts[k], ts[k-1])
			it = rnd(mul(carry, sub(power(add(one, rate), ratD(dt)), one)), sc, mode)
		default:
			it = rnd(mul(carry, rate), sc, mode)
		}
		closing := sub(add(carry, it), fl)
		row := obj{"period": k, "opening": fixed(carry, sc, mode), "interest": fixed(it, sc, mode), "flow": fixed(fl, sc, mode), "closing": fixed(closing, sc, mode)}
		if isDated {
			row["date"] = dates[k]
		}
		rows = append(rows, row)
		carry = closing
	}
	return obj{"rate": fixed(rate, rp, rmode), "rows": rows}
}
