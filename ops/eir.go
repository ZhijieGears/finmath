package ops

import (
	"context"

	"github.com/ZhijieGears/finmath/gen"
)

func AmortiseEffectiveInterest(_ context.Context, req *gen.EffectiveInterestRequest, lim Limits) []gen.EffectiveInterestResult {
	out := make([]gen.EffectiveInterestResult, len(req.Values))
	dc := gen.DayCountAct365Fixed
	if req.DayCount.Set {
		dc = gen.DayCount(req.DayCount.Value)
	}
	for i, v := range req.Values {
		r, f := amortise(req, v, dc, lim)
		if f != nil {
			r.Problem, r.Field = f.problem(), f.field()
		}
		out[i] = r
	}
	return out
}

func amortise(req *gen.EffectiveInterestRequest, v gen.EffectiveInterestRequestValuesItem, dc gen.DayCount, lim Limits) (gen.EffectiveInterestResult, *Fault) {
	var res gen.EffectiveInterestResult
	sc, mode := req.Rounding.Scale, req.Rounding.Mode
	dated := req.Kind == gen.EffectiveInterestRequestKindDated
	var cf cashFlows
	var f *Fault
	switch {
	case dated && !req.DayCount.Set:
		return res, missing("day_count")
	case dated:
		cf, f = datedFlows(v.Flows, lim, dayCountTime(dc))
	default:
		cf, f = periodicFlows(v.Flows, lim)
	}
	if f != nil {
		return res, f
	}
	var rate Dec
	if v.Rate.Set {
		var p gen.ValueProblem
		if rate, p = ParseDec(string(v.Rate.Value)); p != "" {
			return res, &Fault{Problem: p, Field: "rate"}
		}
	} else {
		// equivalent mutant: INVERT_NEGATIVES, ARITHMETIC_BASE: a rate to 38 places instead of 30 moves each row's interest by under 10^-24 of the carrying amount, below any rounding scale
		roots := cf.rates(precision-4, gen.RoundingModeHalfEven)
		switch len(roots) {
		case 0:
			return res, fault(ProblemNoRate)
		case 1:
			rate = roots[0]
		default:
			for _, r := range roots {
				res.Rates = append(res.Rates, r.Fixed(req.RateRounding.Places, req.RateRounding.Mode))
			}
			return res, fault(ProblemSeveralRates)
		}
	}
	if one.Add(rate).Sign() <= 0 {
		return res, &Fault{Problem: ProblemOutOfRange, Field: "rate"}
	}
	res.Rate = gen.NewOptString(rate.Fixed(req.RateRounding.Places, req.RateRounding.Mode))
	carrying := cf.amounts[0].Neg()
	// equivalent mutant: INVERT_NEGATIVES, ARITHMETIC_BASE: only the capacity changes.
	res.Rows = make([]gen.EffectiveInterestResultRowsItem, 0, len(cf.amounts)-1)
	for k := 1; k < len(cf.amounts); k++ {
		flow := cf.amounts[k]
		var interest Dec
		switch {
		case k == len(cf.amounts)-1:
			interest = flow.Sub(carrying)
		case dated:
			dt := work.quo(Int(cf.num[k]-cf.num[k-1]), Int(cf.den))
			interest = work.mul(carrying, work.sub(work.pow(one.Add(rate), dt), one)).Places(sc, mode)
		default:
			interest = work.mul(carrying, rate).Places(sc, mode)
		}
		closing := carrying.Add(interest).Sub(flow)
		row := gen.EffectiveInterestResultRowsItem{
			Period: k, Opening: carrying.Places(sc, mode).String(), Interest: interest.Places(sc, mode).String(),
			Flow: flow.Places(sc, mode).String(), Closing: closing.Places(sc, mode).String(),
		}
		if dated {
			row.Date = gen.NewOptDate(cf.days[k].Time())
		}
		res.Rows = append(res.Rows, row)
		carrying = closing
	}
	return res, nil
}
