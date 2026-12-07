// Package apd converts rates (convertRates) with cockroachdb/apd v3.2.3's decimal arithmetic at the contract's 34
// significant digits, rounding half to even: apd's Exp, Ln and Pow take the place of the Gear's own math/big code.
// Prepare reads the case outside the timing, Run converts.
package apd

import (
	"fmt"

	"github.com/cockroachdb/apd/v3"

	"github.com/ZhijieGears/finmath/bench/kit"
)

var ctx = apd.Context{Precision: 34, Rounding: apd.RoundHalfEven, MaxExponent: apd.MaxExponent, MinExponent: apd.MinExponent, Traps: apd.DefaultTraps}

var one = apd.New(1, 0)

type form struct {
	kind    string
	periods *apd.Decimal
	years   *apd.Decimal
}

type request struct {
	rate     *apd.Decimal
	from, to form
	places   int32
	mode     string
	missing  string
}

func decimal(v any) *apd.Decimal {
	d, _, err := apd.NewFromString(fmt.Sprint(v))
	if err != nil {
		panic(err)
	}
	return d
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
		f.periods = decimal(m["periods"])
	default:
		if m["years"] == nil {
			*missing = "years"
			return f
		}
		f.years = decimal(m["years"])
	}
	return f
}

func fault(r *apd.Decimal, from, to form) map[string]any {
	for _, f := range []form{from, to} {
		if f.years != nil && f.years.Sign() <= 0 {
			return map[string]any{"problem": "nonpositive", "field": "years"}
		}
	}
	b := new(apd.Decimal)
	switch from.kind {
	case "continuous":
		return nil
	case "nominal":
		check(ctx.Quo(b, r, from.periods))
	case "simple":
		check(ctx.Mul(b, r, from.years))
	default:
		b.Set(r)
	}
	if check(ctx.Add(b, one, b)); b.Sign() <= 0 {
		return map[string]any{"problem": "no_solution"}
	}
	return nil
}

func Prepare(c map[string]any) any {
	v, r := kit.Value(c), kit.Obj(kit.Obj(c["params"])["rate_rounding"])
	q := &request{rate: decimal(v["rate"]), mode: kit.Str(r["mode"])}
	places, err := decimal(r["places"]).Int64()
	if err != nil {
		panic(err)
	}
	q.places = int32(places)
	q.from = formOf(v["from"], &q.missing)
	if q.missing == "" {
		q.to = formOf(v["to"], &q.missing)
	}
	return q
}

// rounder is apd v3.2.3's rounding of x for a contract mode: the names are apd's, except half_ceiling and half_floor,
// which round half away from zero on one side of zero and towards it on the other.
func rounder(mode string, x *apd.Decimal) apd.Rounder {
	switch {
	case mode == "half_ceiling" && x.Negative, mode == "half_floor" && !x.Negative:
		return apd.RoundHalfDown
	case mode == "half_ceiling", mode == "half_floor":
		return apd.RoundHalfUp
	}
	return apd.Rounder(mode)
}

func check(_ apd.Condition, err error) {
	if err != nil {
		panic(err)
	}
}

func growth(r *apd.Decimal, f form) *apd.Decimal {
	g := new(apd.Decimal)
	switch f.kind {
	case "effective":
		check(ctx.Add(g, one, r))
	case "continuous":
		check(ctx.Exp(g, r))
	case "nominal", "periodic":
		per := r
		if f.kind == "nominal" {
			per = new(apd.Decimal)
			check(ctx.Quo(per, r, f.periods))
		}
		check(ctx.Add(g, one, per))
		check(ctx.Pow(g, g, f.periods))
	default:
		if f.kind == "simple" {
			check(ctx.Mul(g, r, f.years))
			check(ctx.Add(g, one, g))
		} else {
			check(ctx.Add(g, one, r))
		}
		inv := new(apd.Decimal)
		check(ctx.Quo(inv, one, f.years))
		check(ctx.Pow(g, g, inv))
	}
	return g
}

func rateOf(g *apd.Decimal, f form) *apd.Decimal {
	r := new(apd.Decimal)
	switch f.kind {
	case "effective":
		check(ctx.Sub(r, g, one))
	case "continuous":
		check(ctx.Ln(r, g))
	case "nominal", "periodic":
		inv := new(apd.Decimal)
		check(ctx.Quo(inv, one, f.periods))
		check(ctx.Pow(r, g, inv))
		check(ctx.Sub(r, r, one))
		if f.kind == "nominal" {
			check(ctx.Mul(r, r, f.periods))
		}
	default:
		check(ctx.Pow(r, g, f.years))
		check(ctx.Sub(r, r, one))
		if f.kind == "simple" {
			check(ctx.Quo(r, r, f.years))
		}
	}
	return r
}

func Run(in any) any {
	q, _ := in.(*request)
	if q.missing != "" {
		return map[string]any{"problem": "missing_field", "field": q.missing}
	}
	if p := fault(q.rate, q.from, q.to); p != nil {
		return p
	}
	r := rateOf(growth(q.rate, q.from), q.to)
	c := ctx
	c.Precision = 400
	c.Rounding = rounder(q.mode, r)
	out := new(apd.Decimal)
	check(c.Quantize(out, r, -q.places))
	if out.IsZero() {
		out.Negative = false
	}
	return map[string]any{"rate": out.Text('f')}
}
