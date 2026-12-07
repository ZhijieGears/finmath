package ops

import (
	"context"
	"sort"

	"github.com/ZhijieGears/finmath/gen"
)

type cashFlows struct {
	amounts []Dec
	num     []int64
	den     int64
	days    []Day
	times   []string
}

func periodicFlows(fs []gen.Flow, lim Limits) (cashFlows, *Fault) {
	if len(fs) > lim.Flows {
		return cashFlows{}, fault(ProblemOverLimit)
	}
	cf := cashFlows{amounts: make([]Dec, len(fs)), num: make([]int64, len(fs)), den: 1}
	for i, f := range fs {
		a, p := ParseDec(string(f.Amount))
		if p != "" {
			return cf, fault(p)
		}
		cf.amounts[i], cf.num[i] = a, int64(i)
	}
	return cf, nil
}

type timeOf func(first, d Day) (Fraction, *Fault)

func datedFlows(fs []gen.Flow, lim Limits, t timeOf) (cashFlows, *Fault) {
	if len(fs) > lim.Flows {
		return cashFlows{}, fault(ProblemOverLimit)
	}
	idx := make([]int, len(fs))
	for i, f := range fs {
		if !f.Date.Set {
			return cashFlows{}, missing("date")
		}
		idx[i] = i
	}
	sort.SliceStable(idx, func(a, b int) bool { return fs[idx[a]].Date.Value.Before(fs[idx[b]].Date.Value) })
	cf := cashFlows{
		amounts: make([]Dec, len(fs)), num: make([]int64, len(fs)), days: make([]Day, len(fs)), den: 1,
		times: make([]string, len(fs)),
	}
	first := DayOf(fs[idx[0]].Date.Value)
	fr := make([]Fraction, len(fs))
	for j, i := range idx {
		a, p := ParseDec(string(fs[i].Amount))
		if p != "" {
			return cf, fault(p)
		}
		cf.amounts[j] = a
		cf.days[j] = DayOf(fs[i].Date.Value)
		f, e := t(first, cf.days[j])
		if e != nil {
			return cf, e
		}
		fr[j] = f
		cf.times[i] = f.Dec().Sig()
		cf.den = lcm(cf.den, f.den)
	}
	for j, f := range fr {
		cf.num[j] = f.num * (cf.den / f.den)
	}
	return cf, nil
}

func gcd(a, b int64) int64 {
	for b != 0 {
		a, b = b, a%b
	}
	return a
}

func lcm(a, b int64) int64 { return a / gcd(a, b) * b }

func (cf cashFlows) npv(k ctx, r Dec) Dec {
	base := one.Add(r)
	var w Dec
	if cf.den == 1 {
		w = k.quo(one, base)
	} else {
		// equivalent mutant: ARITHMETIC_BASE: the four guard digits only move npv's last digits; the root search
		// reads npv's sign and stops 10^-30 from the root (refine), far above them.
		g := ctx{k.p + 4}
		w = g.exp(g.quo(g.ln(base), Int(-cf.den)))
	}
	var gaps gapPowers
	sum := zero
	for i := len(cf.amounts) - 1; i >= 0; i-- {
		if i < len(cf.amounts)-1 {
			sum = k.mul(sum, gaps.of(k, w, cf.num[i+1]-cf.num[i]))
		}
		sum = k.add(sum, cf.amounts[i])
	}
	return sum
}

type gapPowers struct {
	d [8]int64
	p [8]Dec
	n int
}

func (g *gapPowers) of(k ctx, w Dec, d int64) Dec {
	if d == 0 {
		return one
	}
	for i := range g.n {
		if g.d[i] == d {
			return g.p[i]
		}
	}
	p := k.powInt(w, int(d))
	// equivalent mutant: CONDITIONALS_NEGATION: the powers are a cache; one not kept is computed again alike.
	if g.n < len(g.d) {
		g.d[g.n], g.p[g.n] = d, p
		g.n++
	}
	return p
}

func (cf cashFlows) rates(places int, mode gen.RoundingMode) []Dec {
	return rootsOf(cf.npv, cf.amounts, places, mode)
}

func dayCountTime(c gen.DayCount) timeOf {
	return func(first, d Day) (Fraction, *Fault) {
		_, f, p := YearFraction(c, first, d, Counting{Frequency: "annual"})
		if p != nil {
			return f, p
		}
		return reduce(f), nil
	}
}

func reduce(f Fraction) Fraction {
	g := gcd(f.num, f.den)
	if g == 0 {
		return Fraction{0, 1}
	}
	return Fraction{f.num / g, f.den / g}
}

func InternalRates(_ context.Context, req *gen.InternalRateRequest, lim Limits) []gen.RateResult {
	out := make([]gen.RateResult, len(req.Values))
	dc := gen.DayCountAct365Fixed
	if req.DayCount.Set {
		dc = gen.DayCount(req.DayCount.Value)
	}
	for i, v := range req.Values {
		var cf cashFlows
		var p *Fault
		switch {
		case req.Kind == gen.InternalRateRequestKindDated && !req.DayCount.Set:
			p = missing("day_count")
		case req.Kind == gen.InternalRateRequestKindDated:
			cf, p = datedFlows(v.Flows, lim, dayCountTime(dc))
		default:
			cf, p = periodicFlows(v.Flows, lim)
		}
		if p != nil {
			out[i] = gen.RateResult{Problem: p.problem(), Field: p.field()}
			continue
		}
		out[i] = rateResult(cf.rates(req.RateRounding.Places, req.RateRounding.Mode), req.RateRounding.Places)
		out[i].Times = cf.times
	}
	return out
}
