package ops

import (
	"context"

	"github.com/ZhijieGears/finmath/gen"
)

func growthOf(k ctx, r Dec, f gen.RateForm) (Dec, *Fault) {
	switch f.Kind { //nolint:exhaustive // simple and term are the fall-through after the switch
	case gen.RateFormKindEffective:
		return one.Add(r), nil
	case gen.RateFormKindContinuous:
		return k.exp(r), nil
	case gen.RateFormKindNominal, gen.RateFormKindPeriodic:
		if !f.Periods.Set {
			return zero, missing("periods")
		}
		m := Int(int64(f.Periods.Value))
		per := r
		if f.Kind == gen.RateFormKindNominal {
			per = k.quo(r, m)
		}
		// equivalent mutant: CONDITIONALS_BOUNDARY: a base of 0 grows to 0, which ConvertRates rejects the same way.
		if one.Add(per).Sign() <= 0 {
			return zero, fault(ProblemNoSolution)
		}
		return k.powInt(one.Add(per), f.Periods.Value), nil
	}
	t, p := yearsOf(f)
	if p != nil {
		return zero, p
	}
	g := one.Add(r)
	if f.Kind == gen.RateFormKindSimple {
		g = one.Add(k.mul(r, t))
	}
	// equivalent mutant: CONDITIONALS_BOUNDARY: a base of 0 grows to 0, which ConvertRates rejects the same way.
	if g.Sign() <= 0 {
		return zero, fault(ProblemNoSolution)
	}
	return k.pow(g, k.quo(one, t)), nil
}

func yearsOf(f gen.RateForm) (Dec, *Fault) {
	if !f.Years.Set {
		return zero, missing("years")
	}
	t, p := ParseDec(string(f.Years.Value))
	if p != "" {
		return zero, &Fault{Problem: p, Field: "years"}
	}
	if t.Sign() <= 0 {
		return zero, &Fault{Problem: ProblemNonpositive, Field: "years"}
	}
	return t, nil
}

func rateOf(k ctx, g Dec, f gen.RateForm) (Dec, *Fault) {
	switch f.Kind { //nolint:exhaustive // simple and term are the fall-through after the switch
	case gen.RateFormKindEffective:
		return g.Sub(one), nil
	case gen.RateFormKindContinuous:
		return k.ln(g), nil
	case gen.RateFormKindNominal, gen.RateFormKindPeriodic:
		if !f.Periods.Set {
			return zero, missing("periods")
		}
		m := Int(int64(f.Periods.Value))
		per := k.sub(k.pow(g, k.quo(one, m)), one)
		if f.Kind == gen.RateFormKindNominal {
			return k.mul(per, m), nil
		}
		return per, nil
	}
	t, p := yearsOf(f)
	if p != nil {
		return zero, p
	}
	over := k.pow(g, t)
	if f.Kind == gen.RateFormKindSimple {
		return k.quo(over.Sub(one), t), nil
	}
	return over.Sub(one), nil
}

func ConvertRates(_ context.Context, req *gen.ConvertRateRequest) []gen.RateResult {
	out := make([]gen.RateResult, len(req.Values))
	g := ctx{precision + 6}
	for i, v := range req.Values {
		r, p := ParseDec(string(v.Rate))
		var f *Fault
		if p != "" {
			f = &Fault{Problem: p, Field: "rate"}
		}
		var gr, res Dec
		if f == nil {
			gr, f = growthOf(g, r, v.From)
		}
		if f == nil && gr.Sign() <= 0 {
			f = fault(ProblemNoSolution)
		}
		if f == nil {
			res, f = rateOf(g, gr, v.To)
		}
		if f != nil {
			out[i] = gen.RateResult{Problem: f.problem(), Field: f.field()}
			continue
		}
		out[i] = gen.RateResult{Rate: gen.NewOptString(work.round(res).Fixed(req.RateRounding.Places, req.RateRounding.Mode))}
	}
	return out
}
