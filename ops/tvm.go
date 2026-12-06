package ops

import (
	"context"

	"github.com/ZhijieGears/finmath/gen"
)

type tvm struct {
	rate, periods, pv, pmt, fv Dec
	due                        Dec
}

func (t tvm) growth(k ctx, i Dec) (Dec, Dec) {
	g := k.pow(one.Add(i), t.periods)
	if i.IsZero() {
		return g, t.periods
	}
	return g, k.mul(one.Add(k.mul(i, t.due)), k.quo(g.Sub(one), i))
}

func (t tvm) balance(k ctx, i Dec) Dec {
	if one.Add(i).Sign() <= 0 {
		return zero
	}
	g, a := t.growth(k, i)
	return k.add(k.add(k.mul(t.pv, g), k.mul(t.pmt, a)), t.fv)
}

func SolveTimeValues(_ context.Context, req *gen.TimeValueRequest) []gen.TimeValueResult {
	out := make([]gen.TimeValueResult, len(req.Values))
	sc, mode := req.Rounding.Scale, req.Rounding.Mode
	rp, rmode := req.RateRounding.Places, req.RateRounding.Mode
	for i, v := range req.Values {
		t, p := tvmOf(v)
		if p != nil {
			out[i] = gen.TimeValueResult{Problem: p.problem(), Field: p.field()}
			continue
		}
		res, f := t.solve(v.Solve, sc, mode, rp, rmode)
		if f != nil {
			out[i] = gen.TimeValueResult{Problem: f.problem(), Field: f.field(), Rates: res}
			continue
		}
		out[i] = gen.TimeValueResult{Result: gen.NewOptString(res[0])}
	}
	return out
}

func tvmOf(v gen.TimeValue) (tvm, *Fault) {
	t := tvm{rate: zero, periods: zero, pv: zero, pmt: zero, fv: zero, due: zero}
	fields := []struct {
		name string
		opt  gen.OptDecimal
		to   *Dec
		need bool
	}{
		{"rate", v.Rate, &t.rate, v.Solve != gen.TimeValueSolveRate},
		{"periods", v.Periods, &t.periods, v.Solve != gen.TimeValueSolvePeriods},
		{"present_value", v.PresentValue, &t.pv, false},
		{"payment", v.Payment, &t.pmt, false},
		{"future_value", v.FutureValue, &t.fv, false},
	}
	for _, f := range fields {
		if !f.opt.Set {
			if f.need {
				return t, missing(f.name)
			}
			continue
		}
		d, p := ParseDec(string(f.opt.Value))
		if p != "" {
			return t, &Fault{Problem: p, Field: f.name}
		}
		*f.to = d
	}
	if !v.Due.Set && (v.Payment.Set || v.Solve == gen.TimeValueSolvePayment) {
		return t, missing("due")
	}
	if v.Due.Value == gen.TimeValueDueStart {
		t.due = one
	}
	if one.Add(t.rate).Sign() <= 0 && v.Solve != gen.TimeValueSolveRate {
		return t, &Fault{Problem: ProblemNoSolution, Field: "rate"}
	}
	return t, nil
}

func (t tvm) solve(what gen.TimeValueSolve, sc int, mode gen.RoundingMode, rp int, rmode gen.RoundingMode) ([]string, *Fault) {
	k := work
	switch what { //nolint:exhaustive // rate is solved after the switch
	case gen.TimeValueSolveFutureValue:
		g, a := t.growth(k, t.rate)
		return []string{k.add(k.mul(t.pv, g), k.mul(t.pmt, a)).Neg().Fixed(sc, mode)}, nil
	case gen.TimeValueSolvePresentValue:
		g, a := t.growth(k, t.rate)
		return []string{k.quo(k.add(t.fv, k.mul(t.pmt, a)), g).Neg().Fixed(sc, mode)}, nil
	case gen.TimeValueSolvePayment:
		g, a := t.growth(k, t.rate)
		if a.IsZero() {
			return nil, fault(ProblemNoSolution)
		}
		return []string{k.quo(k.add(t.fv, k.mul(t.pv, g)), a).Neg().Fixed(sc, mode)}, nil
	case gen.TimeValueSolvePeriods:
		return t.solvePeriods(rp, rmode)
	}
	return t.solveRate(rp, rmode)
}

func (t tvm) solvePeriods(rp int, rmode gen.RoundingMode) ([]string, *Fault) {
	k := work
	if t.rate.IsZero() {
		if t.pmt.IsZero() {
			return nil, fault(ProblemNoSolution)
		}
		return []string{k.quo(t.pv.Add(t.fv), t.pmt).Neg().Fixed(rp, rmode)}, nil
	}
	p := k.mul(t.pmt, one.Add(k.mul(t.rate, t.due)))
	num, den := k.sub(p, k.mul(t.fv, t.rate)), k.add(p, k.mul(t.pv, t.rate))
	if den.IsZero() || num.IsZero() || num.Sign() != den.Sign() {
		return nil, fault(ProblemNoSolution)
	}
	return []string{k.quo(k.ln(k.quo(num, den)), k.ln(one.Add(t.rate))).Fixed(rp, rmode)}, nil
}

func (t tvm) solveRate(rp int, rmode gen.RoundingMode) ([]string, *Fault) {
	first := t.pv
	if t.due.Sign() > 0 {
		first = first.Add(t.pmt)
	}
	last := t.fv
	if t.due.IsZero() {
		last = last.Add(t.pmt)
	}
	n := signChanges([]Dec{first, t.pmt, last})
	if t.periods.Sign() <= 0 || n == 0 {
		return nil, fault(ProblemNoSolution)
	}
	roots := Roots(t.balance, n == 1, rp, rmode)
	switch len(roots) {
	case 0:
		return nil, fault(ProblemNoSolution)
	case 1:
		return []string{roots[0].String()}, nil
	}
	rs := make([]string, len(roots))
	for i, r := range roots {
		rs[i] = r.String()
	}
	return rs, fault(ProblemSeveralRates)
}
