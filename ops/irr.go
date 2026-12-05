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
	if base.Sign() <= 0 {
		return zero
	}
	var w Dec
	if cf.den == 1 {
		w = k.quo(one, base)
	} else {
		g := ctx{k.p + 4}
		w = g.exp(g.quo(g.ln(base), Int(-cf.den)))
	}
	sum, factor, at := zero, one, int64(0)
	for i, a := range cf.amounts {
		if d := cf.num[i] - at; d > 0 {
			factor = k.mul(factor, k.powInt(w, int(d)))
			at = cf.num[i]
		}
		sum = k.add(sum, k.mul(a, factor))
	}
	return sum
}

func (cf cashFlows) rates(places int, mode gen.RoundingMode) []Dec {
	n := signChanges(cf.amounts)
	if n == 0 {
		return nil
	}
	return Roots(cf.npv, n == 1, places, mode)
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
	if g < 0 {
		g = -g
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
		if req.Kind == gen.InternalRateRequestKindDated {
			cf, p = datedFlows(v.Flows, lim, dayCountTime(dc))
		} else {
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
