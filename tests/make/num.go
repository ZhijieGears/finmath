package main

import (
	"math/big"
	"strings"

	"github.com/cockroachdb/apd/v3"
)

// The contract's arithmetic (contract/openapi.yaml, info.description): 34 significant digits, rounding half to
// even, the decimal128 context of IEEE 754-2008 and of Python's decimal module (Context(prec=34)).
var c34 = apd.Context{Precision: 34, Rounding: apd.RoundHalfEven, MaxExponent: 1_000_000, MinExponent: -1_000_000, Traps: apd.InvalidOperation | apd.DivisionByZero}

// exp, ln and powers are computed with 10 guard digits and then rounded to 34, so that they are the correctly
// rounded results except within 10^-10 units of the last place of a halfway point.
var wide = func() apd.Context { c := c34; c.Precision = 44; return c }()

type D = *apd.Decimal

func check(_ apd.Condition, err error) {
	if err != nil {
		panic(err)
	}
}

func dec(s string) D {
	d, _, err := apd.NewFromString(s)
	if err != nil {
		panic(err)
	}
	return d
}

func num(i int64) D { return apd.New(i, 0) }

func apdN(coeff int64, exp int32) D { return apd.New(coeff, exp) }

var (
	zero = num(0)
	one  = num(1)
)

func add(a, b D) D { d := new(apd.Decimal); check(c34.Add(d, a, b)); return d }
func sub(a, b D) D { d := new(apd.Decimal); check(c34.Sub(d, a, b)); return d }
func mul(a, b D) D { d := new(apd.Decimal); check(c34.Mul(d, a, b)); return d }
func div(a, b D) D { d := new(apd.Decimal); check(c34.Quo(d, a, b)); return d }
func neg(a D) D    { d := new(apd.Decimal); d.Neg(a); return d }

func round34(d D) D { out := new(apd.Decimal); check(c34.Round(out, d)); return out }

// power is x^y: integral exponents by apd's repeated multiplication, others as e^(y ln x), both on 44 digits.
func power(x, y D) D { d := new(apd.Decimal); check(wide.Pow(d, x, y)); return round34(d) }
func expD(x D) D     { d := new(apd.Decimal); check(wide.Exp(d, x)); return round34(d) }
func lnD(x D) D      { d := new(apd.Decimal); check(wide.Ln(d, x)); return round34(d) }

func wideAdd(a, b D) D { d := new(apd.Decimal); check(wide.Add(d, a, b)); return d }
func wideMul(a, b D) D { d := new(apd.Decimal); check(wide.Mul(d, a, b)); return d }
func wideDiv(a, b D) D { d := new(apd.Decimal); check(wide.Quo(d, a, b)); return d }
func widePow(x, y D) D { d := new(apd.Decimal); check(wide.Pow(d, x, y)); return d }

// wideIntPow is x^n for n ≥ 0 by squaring, on the wide context.
func wideIntPow(x D, n *big.Int) D {
	r, p := one, x
	for i := range n.BitLen() {
		if n.Bit(i) == 1 {
			r = wideMul(r, p)
		}
		if i+1 < n.BitLen() {
			p = wideMul(p, p)
		}
	}
	return r
}

func cmp(a, b D) int  { return a.Cmp(b) }
func isZero(a D) bool { return a.IsZero() }

func ratD(r *big.Rat) D { return div(dec(r.Num().String()), dec(r.Denom().String())) }

// rnd rounds x to places decimal places by the contract's RoundingMode; half_ceiling and half_floor are half_up and
// half_down on the side of zero they round towards.
func rnd(x D, places int, mode string) D {
	m := apd.Rounder(mode)
	switch mode {
	case "half_ceiling":
		m = apd.RoundHalfDown
		if x.Sign() >= 0 {
			m = apd.RoundHalfUp
		}
	case "half_floor":
		m = apd.RoundHalfUp
		if x.Sign() >= 0 {
			m = apd.RoundHalfDown
		}
	}
	c := apd.Context{Precision: 400, Rounding: m, MaxExponent: 1_000_000, MinExponent: -1_000_000}
	d := new(apd.Decimal)
	check(c.Quantize(d, x, int32(-places)))
	if d.IsZero() {
		d.Negative = false
	}
	return d
}

func text(x D) string {
	if x.IsZero() {
		y := *x
		y.Negative = false
		return y.Text('f')
	}
	return x.Text('f')
}

func fixed(x D, places int, mode string) string { return text(rnd(x, places, mode)) }

func trim(x D) string {
	s := text(x)
	if strings.Contains(s, ".") {
		s = strings.TrimRight(strings.TrimRight(s, "0"), ".")
	}
	if s == "-0" || s == "" {
		return "0"
	}
	return s
}

func sig(x D) string { return trim(round34(x)) }

var exact = apd.Context{Precision: 400, Rounding: apd.RoundHalfEven, MaxExponent: 1_000_000, MinExponent: -1_000_000, Traps: apd.Inexact}

// fracTimes is x × f with one rounding, as x × numerator (exact) ÷ denominator.
func fracTimes(f *big.Rat, x D) D {
	p := new(apd.Decimal)
	check(exact.Mul(p, x, dec(f.Num().String())))
	return div(p, dec(f.Denom().String()))
}
