// Package alpeb runs github.com/alpeb/go-finance/fin v0.0.0-20261001223842-f58acb7292b7 (float64) on the cases.
package alpeb

import (
	"math"

	"github.com/alpeb/go-finance/fin"
	"github.com/shopspring/decimal"

	"github.com/ZhijieGears/finmath/bench/kit"
)

func TimeValue(in any) any {
	c := kit.Case(in)
	t := kit.TimeValueOf(c)
	when := fin.PayEnd
	if t.Due {
		when = fin.PayBegin
	}
	if !t.N.IsInteger() {
		return kit.Unsupported
	}
	f := func(d decimal.Decimal) float64 { return d.InexactFloat64() }
	n := int(t.N.IntPart())
	var out float64
	var err error
	money := true
	switch t.Solve {
	case "future_value":
		out, err = fin.FutureValue(f(t.Rate), n, f(t.PMT), f(t.PV), when)
	case "present_value":
		out, err = fin.PresentValue(f(t.Rate), n, f(t.PMT), f(t.FV), when)
	case "payment":
		out, err = fin.Payment(f(t.Rate), n, f(t.PV), f(t.FV), when)
	case "periods":
		out, err = fin.Periods(f(t.Rate), f(t.PMT), f(t.PV), f(t.FV), when)
		money = false
	default:
		out, err = fin.Rate(n, f(t.PMT), f(t.PV), f(t.FV), when, 0.1)
		money = false
	}
	if err != nil || math.IsNaN(out) || math.IsInf(out, 0) {
		return kit.Problem("no_solution")
	}
	if money {
		return kit.Result(t.Money.Float(out))
	}
	return kit.Result(t.Places.Float(out))
}

func InternalRate(in any) any {
	c := kit.Case(in)
	amounts, dates, ok := kit.Flows(c)
	if !ok || dates != nil && !kit.Act365(c) {
		return kit.Unsupported
	}
	if dates == nil {
		r, err := fin.InternalRateOfReturn(amounts, 0.1)
		return kit.RateOut(c, r, err)
	}
	r, err := fin.ScheduledInternalRateOfReturn(amounts, dates, 0.1)
	return kit.RateOut(c, r, err)
}

func Convert(in any) any {
	c := kit.Case(in)
	v := kit.Value(c)
	from, to := kit.Obj(v["from"]), kit.Obj(v["to"])
	r := kit.Dec(v["rate"]).InexactFloat64()
	var out float64
	var err error
	switch {
	case kit.Str(from["kind"]) == "nominal" && kit.Str(to["kind"]) == "effective":
		out, err = fin.EffectiveRate(r, kit.Num(from["periods"]))
	case kit.Str(from["kind"]) == "effective" && kit.Str(to["kind"]) == "nominal":
		out, err = fin.NominalRate(r, kit.Num(to["periods"]))
	default:
		return kit.Unsupported
	}
	if err != nil {
		return kit.Problem("no_solution")
	}
	return map[string]any{"rate": kit.PlacesOf(c).Float(out)}
}

// The bases of go-finance v0.0.0-20261001223842-f58acb7292b7 DaysDifference and DaysPerYear: 0 US 30/360, 2
// actual/360, 3 actual/365, 4 European 30/360; basis 1 is the spreadsheet actual/actual, none of the contract's.
var bases = map[string]int{"30_360_us": 0, "act_360": 2, "act_365_fixed": 3, "30e_360": 4}

func YearFraction(in any) any {
	c := kit.Case(in)
	basis, ok := bases[kit.Str(kit.Params(c)["convention"])]
	if !ok {
		return kit.Unsupported
	}
	v := kit.Value(c)
	a, b := kit.Date(v["start"]), kit.Date(v["end"])
	if b.Before(a) {
		return kit.Problem("end_before_start")
	}
	days := fin.DaysDifference(a.Unix(), b.Unix(), basis)
	return map[string]any{"days": float64(days), "year_fraction": kit.Ratio(int64(days), int64(fin.DaysPerYear(a.Year(), basis)))}
}

func StraightLine(in any) any {
	c := kit.Case(in)
	if kit.Str(kit.Obj(kit.Value(c)["method"])["kind"]) != "straight_line" {
		return kit.Unsupported
	}
	return kit.YearlyRows(c, func(_, life int, cost, salvage float64) (float64, error) {
		return fin.DepreciationStraightLine(cost, salvage, life)
	})
}

// go-finance v0.0.0-20261001223842-f58acb7292b7 has descending sum-of-the-years'-digits; its
// DepreciationFixedDeclining is the spreadsheet DB with a rate rounded to three places, none of the contract's methods.
func Accelerated(in any) any {
	c := kit.Case(in)
	m := kit.Obj(kit.Value(c)["method"])
	if kit.Str(m["kind"]) != "sum_of_years_digits" || m["ascending"] != false {
		return kit.Unsupported
	}
	return kit.YearlyRows(c, func(y, life int, cost, salvage float64) (float64, error) {
		return fin.DepreciationSYD(cost, salvage, life, y), nil
	})
}
