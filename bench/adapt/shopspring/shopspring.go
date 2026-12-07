// Package shopspring converts rates (convertRates) with shopspring/decimal v1.6.0: its Exp, Ln and fractional powers
// take a number of decimal places rather than significant digits, so every step keeps 40 places, more than the
// contract's 34 significant digits for rates below 1. Prepare reads the case outside the timing, Run converts.
package shopspring

import (
	"fmt"

	"github.com/shopspring/decimal"

	"github.com/ZhijieGears/finmath/bench/kit"
)

const places = 40

var one = decimal.NewFromInt(1)

type form struct {
	kind    string
	periods decimal.Decimal
	years   decimal.Decimal
}

type request struct {
	rate     decimal.Decimal
	from, to form
	places   int32
	mode     string
	missing  string
}

func dec(v any) decimal.Decimal {
	return decimal.RequireFromString(fmt.Sprint(v))
}

func formOf(v any, missing *string) form {
	m := kit.Obj(v)
	f := form{kind: kit.Str(m["kind"])}
	switch f.kind {
	case "effective", "continuous":
	case "nominal", "periodic":
		if m["periods"] == nil {
			*missing = "periods"
			return f
		}
		f.periods = dec(m["periods"])
	default:
		if m["years"] == nil {
			*missing = "years"
			return f
		}
		f.years = dec(m["years"])
	}
	return f
}

func fault(r decimal.Decimal, from, to form) map[string]any {
	for _, f := range []form{from, to} {
		if (f.kind == "simple" || f.kind == "term") && f.years.Sign() <= 0 {
			return map[string]any{"problem": "nonpositive", "field": "years"}
		}
	}
	b := r
	switch from.kind {
	case "continuous":
		return nil
	case "nominal":
		b = r.DivRound(from.periods, places)
	case "simple":
		b = r.Mul(from.years)
	}
	if one.Add(b).Sign() <= 0 {
		return map[string]any{"problem": "no_solution"}
	}
	return nil
}

func Prepare(c map[string]any) any {
	v, r := kit.Value(c), kit.Obj(kit.Obj(c["params"])["rate_rounding"])
	q := &request{rate: dec(v["rate"]), mode: kit.Str(r["mode"]), places: int32(dec(r["places"]).IntPart())}
	q.from = formOf(v["from"], &q.missing)
	if q.missing == "" {
		q.to = formOf(v["to"], &q.missing)
	}
	return q
}

func must(d decimal.Decimal, err error) decimal.Decimal {
	if err != nil {
		panic(err)
	}
	return d
}

func pow(x, y decimal.Decimal) decimal.Decimal { return must(x.PowWithPrecision(y, places)) }

func growth(r decimal.Decimal, f form) decimal.Decimal {
	switch f.kind {
	case "effective":
		return one.Add(r)
	case "continuous":
		return must(r.ExpTaylor(places))
	case "nominal":
		return pow(one.Add(r.DivRound(f.periods, places)), f.periods)
	case "periodic":
		return pow(one.Add(r), f.periods)
	case "simple":
		return pow(one.Add(r.Mul(f.years)), one.DivRound(f.years, places))
	default:
		return pow(one.Add(r), one.DivRound(f.years, places))
	}
}

func rateOf(g decimal.Decimal, f form) decimal.Decimal {
	switch f.kind {
	case "effective":
		return g.Sub(one)
	case "continuous":
		return must(g.Ln(places))
	case "nominal":
		return pow(g, one.DivRound(f.periods, places)).Sub(one).Mul(f.periods)
	case "periodic":
		return pow(g, one.DivRound(f.periods, places)).Sub(one)
	case "simple":
		return pow(g, f.years).Sub(one).DivRound(f.years, places)
	default:
		return pow(g, f.years).Sub(one)
	}
}

// Run converts a prepared request into the contract's result; shopspring/decimal v1.6.0 has no rounding half down,
// half towards the ceiling or half towards the floor.
func Run(in any) any {
	q, _ := in.(*request)
	if q.missing != "" {
		return map[string]any{"problem": "missing_field", "field": q.missing}
	}
	if p := fault(q.rate, q.from, q.to); p != nil {
		return p
	}
	r := rateOf(growth(q.rate, q.from), q.to)
	var out decimal.Decimal
	switch q.mode {
	case "half_up":
		out = r.Round(q.places)
	case "half_even":
		out = r.RoundBank(q.places)
	case "up":
		out = r.RoundUp(q.places)
	case "down":
		out = r.RoundDown(q.places)
	case "ceiling":
		out = r.RoundCeil(q.places)
	case "floor":
		out = r.RoundFloor(q.places)
	default:
		return kit.Unsupported
	}
	return map[string]any{"rate": out.StringFixed(q.places)}
}
