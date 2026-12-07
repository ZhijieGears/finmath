package ops

import (
	"context"
	"sort"

	"github.com/ZhijieGears/finmath/gen"
)

func AccrueInterest(_ context.Context, req *gen.AccrualRequest, lim Limits) []gen.AccrualResult {
	out := make([]gen.AccrualResult, len(req.Values))
	for i, v := range req.Values {
		r, f := accrue(v, req, lim)
		if f != nil {
			r = gen.AccrualResult{Problem: f.problem(), Field: f.field()}
		}
		out[i] = r
	}
	return out
}

func dailyBasis(c gen.DayCount, d Day) int64 {
	switch c { //nolint:exhaustive // the other conventions have no per-day basis (per_day_undefined)
	case gen.DayCountAct360:
		return 360
	case gen.DayCountAct365Fixed, gen.DayCountNl365:
		return 365
	case gen.DayCountActActIsda:
		y, _, _ := d.ymd()
		return yearLength(y)
	}
	return 0
}

func accrue(v gen.Accrual, req *gen.AccrualRequest, lim Limits) (gen.AccrualResult, *Fault) {
	sc, mode := req.Rounding.Scale, req.Rounding.Mode
	from, to := DayOf(v.From), DayOf(v.To)
	if to < from {
		return gen.AccrualResult{}, fault(ProblemEndBeforeStart)
	}
	if len(v.Balances)+len(v.Rates)+len(v.Capitalise) > lim.Flows {
		return gen.AccrualResult{}, fault(ProblemOverLimit)
	}
	balances := make([]rateAt, len(v.Balances))
	for i, b := range v.Balances {
		d, p := ParseDec(string(b.Amount))
		if p != "" {
			return gen.AccrualResult{}, &Fault{Problem: p, Field: "balances"}
		}
		balances[i] = rateAt{DayOf(b.From), d}
		if i > 0 && balances[i].from <= balances[i-1].from {
			return gen.AccrualResult{}, &Fault{Problem: ProblemDatesOutOfOrder, Field: "balances"}
		}
	}
	if balances[0].from > from {
		return gen.AccrualResult{}, &Fault{Problem: ProblemRatesStartLate, Field: "balances"}
	}
	rates, f := ratesOf(v.Rates, from)
	if f != nil {
		return gen.AccrualResult{}, f
	}
	byDay := req.Round == gen.AccrualRequestRoundDay
	if byDay && dailyBasis(req.DayCount, from) == 0 {
		return gen.AccrualResult{}, fault(ProblemPerDayUndefined)
	}
	cuts := map[Day]bool{from: true, to: true}
	for _, b := range balances {
		// equivalent mutant: CONDITIONALS_BOUNDARY: from and to are cuts already, so taking them in adds nothing.
		if b.from > from && b.from < to {
			cuts[b.from] = true
		}
	}
	for _, r := range rates {
		// equivalent mutant: CONDITIONALS_BOUNDARY: from and to are cuts already, so taking them in adds nothing.
		if r.from > from && r.from < to {
			cuts[r.from] = true
		}
	}
	capitalise := map[Day]bool{}
	prev := from
	for _, c := range v.Capitalise {
		d := DayOf(c)
		if d <= prev || d > to {
			return gen.AccrualResult{}, &Fault{Problem: ProblemDatesOutOfOrder, Field: "capitalise"}
		}
		capitalise[d], cuts[d], prev = true, true, d
	}
	if req.DayCount == gen.DayCountActActIsda {
		fy, _, _ := from.ymd()
		ty, _, _ := to.ymd()
		for y := fy + 1; y <= ty; y++ {
			cuts[dayOf(y, 1, 1)] = true
		}
	}
	days := make([]Day, 0, len(cuts))
	for d := range cuts {
		days = append(days, d)
	}
	// equivalent mutant: CONDITIONALS_BOUNDARY: the days are map keys, so no two are equal.
	sort.Slice(days, func(a, b int) bool { return days[a] < days[b] })

	res := gen.AccrualResult{Segments: []gen.AccrualResultSegmentsItem{}, Capitalised: []gen.AccrualResultCapitalisedItem{}}
	added, total, sinceCap, rawSinceCap, rawTotal := zero, zero, zero, zero, zero
	for s := 0; s+1 < len(days); s++ {
		a, b := days[s], days[s+1]
		bal := balances[in(balances, a)].rate.Add(added)
		rate := rates[in(rates, a)].rate
		n, fr, p := YearFraction(req.DayCount, a, b, Counting{Frequency: "annual", Maturity: to, HasMaturity: true})
		if p != nil {
			return res, p
		}
		raw := fr.times(work.mul(bal, rate))
		var shown Dec
		if byDay {
			daily := work.quo(work.mul(bal, rate), Int(dailyBasis(req.DayCount, a))).Places(sc, mode)
			raw = daily.mulInt(int64(n))
			shown = raw
		} else {
			shown = raw.Places(sc, mode)
		}
		res.Segments = append(res.Segments, gen.AccrualResultSegmentsItem{
			From: a.Time(), To: b.Time(), Days: n, Balance: bal.Trim(), Rate: rate.Trim(), Interest: shown.String(),
		})
		sinceCap, rawSinceCap = sinceCap.Add(shown), work.add(rawSinceCap, raw)
		total, rawTotal = total.Add(shown), work.add(rawTotal, raw)
		if capitalise[b] {
			amount := sinceCap
			if req.Round == gen.AccrualRequestRoundTotal {
				amount = rawSinceCap.Places(sc, mode)
			}
			res.Capitalised = append(res.Capitalised, gen.AccrualResultCapitalisedItem{Date: b.Time(), Amount: amount.String()})
			added = added.Add(amount)
			sinceCap, rawSinceCap = zero, zero
		}
	}
	if req.Round == gen.AccrualRequestRoundTotal {
		total = rawTotal.Places(sc, mode)
	}
	res.Interest = gen.NewOptString(total.Places(sc, mode).String())
	return res, nil
}
