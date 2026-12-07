package ops

import (
	"context"

	"github.com/ZhijieGears/finmath/gen"
)

func MeasureLeases(_ context.Context, req *gen.LeaseRequest, lim Limits) []gen.LeaseResult {
	out := make([]gen.LeaseResult, len(req.Values))
	for i, v := range req.Values {
		r, f := measure(req, v, lim)
		if f != nil {
			r = gen.LeaseResult{Problem: f.problem(), Field: f.field()}
		}
		out[i] = r
	}
	return out
}

func optAmount(o gen.OptDecimal, field string) (Dec, *Fault) {
	if !o.Set {
		return zero, nil
	}
	d, p := ParseDec(string(o.Value))
	if p != "" {
		return zero, &Fault{Problem: p, Field: field}
	}
	return d, nil
}

func measure(req *gen.LeaseRequest, v gen.Lease, lim Limits) (gen.LeaseResult, *Fault) {
	var res gen.LeaseResult
	sc, mode := req.Rounding.Scale, req.Rounding.Mode
	switch {
	case !v.Frequency.Set:
		return res, missing("frequency")
	case !v.Timing.Set:
		return res, missing("timing")
	case !v.RateBasis.Set:
		return res, missing("rate_basis")
	case req.Standard != gen.LeaseRequestStandardAsc842Operating && !v.RouPeriods.Set:
		return res, missing("rou_periods")
	}
	n := len(v.Payments)
	if n == 1 {
		n = v.Periods.Or(1)
	}
	if n > lim.Periods {
		return res, fault(ProblemOverLimit)
	}
	pays := make([]Dec, n)
	for k := range n {
		s := v.Payments[min(k, len(v.Payments)-1)]
		d, p := ParseDec(string(s))
		if p != "" {
			return res, &Fault{Problem: p, Field: "payments"}
		}
		pays[k] = d
	}
	freq := string(v.Frequency.Value)
	m := Int(int64(periodsPerYear(freq)))
	annual, p := ParseDec(string(v.Rate))
	if p != "" {
		return res, &Fault{Problem: p, Field: "rate"}
	}
	var i Dec
	if v.RateBasis.Value == gen.LeaseRateBasisEffective {
		i = work.sub(work.pow(one.Add(annual), work.quo(one, m)), one)
	} else {
		i = work.quo(annual, m)
	}
	if one.Add(i).Sign() <= 0 {
		return res, &Fault{Problem: ProblemOutOfRange, Field: "rate"}
	}
	advance := v.Timing.Value == gen.LeaseTimingAdvance
	extras := map[string]Dec{}
	for _, e := range []struct {
		name string
		o    gen.OptDecimal
	}{{"prepaid", v.Prepaid}, {"initial_direct_costs", v.InitialDirectCosts}, {"restoration_costs", v.RestorationCosts}, {"incentives", v.Incentives}} {
		d, f := optAmount(e.o, e.name)
		if f != nil {
			return res, f
		}
		extras[e.name] = d
	}
	v1 := work.quo(one, one.Add(i))
	pv, factor := zero, one
	if !advance {
		factor = v1
	}
	for _, pay := range pays {
		pv = work.add(pv, work.mul(pay, factor))
		factor = work.mul(factor, v1)
	}
	liability := pv.Places(sc, mode)
	rou := liability.Add(extras["prepaid"]).Add(extras["initial_direct_costs"]).Add(extras["restoration_costs"]).Sub(extras["incentives"])
	res.Liability, res.RightOfUse = gen.NewOptString(liability.String()), gen.NewOptString(rou.String())
	rouPeriods := v.RouPeriods.Value
	operating := req.Standard == gen.LeaseRequestStandardAsc842Operating
	rows := max(n, rouPeriods)
	if operating {
		rows = n
	}
	total := zero
	for _, pay := range pays {
		total = total.Add(pay)
	}
	total = total.Add(extras["initial_direct_costs"]).Add(extras["prepaid"]).Sub(extras["incentives"])
	cost := work.quo(total, Int(int64(n))).Places(sc, mode)
	dep := zero
	if !operating {
		dep = work.quo(rou, Int(int64(rouPeriods))).Places(sc, mode)
	}
	start := DayOf(v.Commencement)
	costSoFar, depSoFar := zero, zero
	res.Rows = make([]gen.LeaseResultRowsItem, 0, rows)
	for k := 0; k < rows; k++ {
		pay := zero
		if k < n {
			pay = pays[k]
		}
		var interest Dec
		base := liability
		if advance {
			base = base.Sub(pay)
		}
		switch {
		// equivalent mutant: CONDITIONALS_BOUNDARY: after the last payment the liability is 0, so its interest is 0.
		case k >= n:
			interest = zero
		case k == n-1:
			interest = pay.Sub(liability)
			if advance {
				interest = zero.Sub(base)
			}
		default:
			interest = work.mul(base, i).Places(sc, mode)
		}
		liability = liability.Add(interest).Sub(pay)
		row := gen.LeaseResultRowsItem{Period: k + 1, Date: step(start, freq, k).Time(), Payment: pay.Places(sc, mode).String(), Interest: interest.Places(sc, mode).String()}
		var d Dec
		if operating {
			c := cost
			if k == n-1 {
				c = total.Sub(costSoFar)
			}
			costSoFar = costSoFar.Add(c)
			d = c.Sub(interest)
			row.LeaseCost = gen.NewOptString(c.Places(sc, mode).String())
		} else if k < rouPeriods {
			d = dep
			if k == rouPeriods-1 {
				d = rou.Sub(depSoFar)
			}
		} else {
			d = zero
		}
		depSoFar = depSoFar.Add(d)
		row.Liability = liability.Places(sc, mode).String()
		row.Depreciation = d.Places(sc, mode).String()
		row.RightOfUse = rou.Sub(depSoFar).Places(sc, mode).String()
		res.Rows = append(res.Rows, row)
	}
	return res, nil
}
