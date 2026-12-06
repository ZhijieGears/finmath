package kit

import (
	"math"
	"time"

	"github.com/shopspring/decimal"
)

type TimeValue struct {
	Solve                string
	Rate, N, PV, PMT, FV decimal.Decimal
	Due                  bool
	Money, Places        Rounding
}

func TimeValueOf(c map[string]any) TimeValue {
	v := Value(c)
	return TimeValue{
		Solve: Str(v["solve"]), Rate: OptDec(v, "rate"), N: OptDec(v, "periods"), PV: OptDec(v, "present_value"),
		PMT: OptDec(v, "payment"), FV: OptDec(v, "future_value"), Due: Str(v["due"]) == "start",
		Money: ScaleOf(c), Places: PlacesOf(c),
	}
}

func Result(s string) map[string]any { return map[string]any{"result": s} }

func Flows(c map[string]any) ([]float64, []time.Time, bool) {
	var amounts []float64
	var dates []time.Time
	dated := Str(Params(c)["kind"]) == "dated"
	for _, f := range List(Value(c)["flows"]) {
		m := Obj(f)
		amounts = append(amounts, Dec(m["amount"]).InexactFloat64())
		if dated {
			if m["date"] == nil {
				return nil, nil, false
			}
			dates = append(dates, Date(m["date"]))
		}
	}
	return amounts, dates, true
}

func RateOut(c map[string]any, r float64, err error) any {
	out := map[string]any{}
	if err != nil || math.IsNaN(r) || math.IsInf(r, 0) {
		out["problem"] = "no_rate"
	} else {
		out["rate"] = PlacesOf(c).Float(r)
	}
	if Str(Params(c)["kind"]) == "dated" {
		var first time.Time
		ds := []time.Time{}
		for _, f := range List(Value(c)["flows"]) {
			d := Date(Obj(f)["date"])
			if len(ds) == 0 || d.Before(first) {
				first = d
			}
			ds = append(ds, d)
		}
		times := make([]any, len(ds))
		for i, d := range ds {
			times[i] = Ratio(int64(d.Sub(first).Hours()/24), 365)
		}
		out["times"] = times
	}
	return out
}

func Act365(c map[string]any) bool {
	return Str(Params(c)["day_count"]) == "act_365_fixed"
}

func AddMonths(t time.Time, m int) time.Time {
	y, mo, d := t.Date()
	first := time.Date(y, mo+time.Month(m), 1, 0, 0, 0, 0, time.UTC)
	last := first.AddDate(0, 1, -1).Day()
	return time.Date(first.Year(), first.Month(), min(d, last), 0, 0, 0, 0, time.UTC)
}

func YearlyRows(c map[string]any, amount func(y, life int, cost, salvage float64) (float64, error)) any {
	p, v := Params(c), Value(c)
	m := Obj(v["method"])
	start := Date(v["start"])
	life := Num(m["life_months"])
	if Str(p["group"]) != "year" || Num(p["fiscal_year_end_month"]) != 12 || start.Month() != time.December ||
		Str(m["start_rule"]) != "next_month" || m["salvage"] == nil || life%12 != 0 {
		return Unsupported
	}
	r := ScaleOf(c)
	cost, salvage := Dec(v["cost"]), OptDec(m, "salvage")
	raw, shown := decimal.Zero, decimal.Zero
	rows := make([]any, 0, life/12)
	for y := 1; y <= life/12; y++ {
		a, err := amount(y, life/12, cost.InexactFloat64(), salvage.InexactFloat64())
		if err != nil {
			return Problem("out_of_range")
		}
		raw = raw.Add(decimal.NewFromFloat(a))
		acc, err := decimal.NewFromString(r.Fixed(raw))
		if err != nil {
			return Unsupported
		}
		rows = append(rows, map[string]any{
			"period": time.Date(start.Year()+y, 1, 1, 0, 0, 0, 0, time.UTC).Format("2006"), "depreciation": r.Fixed(acc.Sub(shown)),
			"accumulated": r.Fixed(acc), "book_value": r.Fixed(cost.Sub(acc)),
		})
		shown = acc
	}
	return map[string]any{"rows": rows, "total": r.Fixed(shown)}
}
