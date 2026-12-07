package ops

import (
	"context"

	"github.com/ZhijieGears/finmath/gen"
)

// euTime is the time of Directive 2008/48/EC annex I remark (c) in the unit asked for (contract
// annualPercentageRates).
func euTime(unit gen.AprRequestTimeUnit) timeOf {
	return func(first, d Day) (Fraction, *Fault) {
		days := int64(d - first)
		switch unit { //nolint:exhaustive // days_leap is the fall-through after the switch
		case gen.AprRequestTimeUnitMonths:
			m := 0
			for first.addMonths(m+1) <= d {
				m++
			}
			return reduce(Fraction{365*int64(m) + 12*int64(d-first.addMonths(m)), 4380}), nil
		case gen.AprRequestTimeUnitWeeks:
			return reduce(Fraction{days, 364}), nil
		case gen.AprRequestTimeUnitDays365:
			return reduce(Fraction{days, 365}), nil
		}
		return reduce(actActISDA(first, d)), nil
	}
}

func AnnualPercentageRates(_ context.Context, req *gen.AprRequest, lim Limits) []gen.RateResult {
	out := make([]gen.RateResult, len(req.Values))
	places, mode := req.RateRounding.Places, req.RateRounding.Mode
	for i, v := range req.Values {
		var cf cashFlows
		var f *Fault
		var rules string
		switch {
		case req.Method == gen.AprRequestMethodEuCcd && !req.ApplicableOn.Set:
			f = missing("applicable_on")
		case req.Method == gen.AprRequestMethodEuCcd:
			if rules, f = rulesOn("eu_ccd", DayOf(req.ApplicableOn.Value)); f == nil {
				cf, f = datedFlows(v.Flows, lim, euTime(req.TimeUnit.Or(gen.AprRequestTimeUnitDaysLeap)))
			}
		case !req.Frequency.Set:
			f = missing("frequency")
		default:
			cf, f = periodicFlows(v.Flows, lim)
		}
		if f != nil {
			out[i] = gen.RateResult{Problem: f.problem(), Field: f.field()}
			continue
		}
		if req.Method == gen.AprRequestMethodEuCcd {
			out[i] = rateResult(cf.rates(places, mode), places)
			out[i].Rules = gen.Rules{rules}
			out[i].Times = cf.times
			continue
		}
		n := Int(int64(periodsPerYear(string(req.Frequency.Value))))
		periodic := func(k ctx, annual Dec) Dec {
			if req.Method == gen.AprRequestMethodIrrSimple {
				return k.quo(annual, n)
			}
			return k.sub(k.pow(one.Add(annual), k.quo(one, n)), one)
		}
		roots := rootsOf(func(k ctx, annual Dec) Dec { return cf.npv(k, periodic(k, annual)) }, cf.amounts, places, mode)
		r := rateResult(roots, places)
		if len(roots) == 1 {
			if pr := cf.rates(places, mode); len(pr) == 1 {
				r.PeriodicRate = gen.NewOptString(pr[0].String())
			}
		}
		out[i] = r
	}
	return out
}
