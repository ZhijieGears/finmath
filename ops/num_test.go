package ops

import (
	"encoding/json"
	"math/big"
	"os"
	"strings"
	"testing"

	"github.com/ZhijieGears/finmath/gen"
)

func TestParseDec(t *testing.T) {
	for _, k := range []struct {
		in, want string
		problem  gen.ValueProblem
	}{
		{"1.50", "1.50", ""},
		{".5", "0.5", ""},
		{"5.", "5", ""},
		{"-2.5e3", "-2500", ""},
		{"1e100", "1" + strings.Repeat("0", 100), ""},
		{"1e-100", "0." + strings.Repeat("0", 99) + "1", ""},
		{"1e101", "", ProblemOutOfRange},
		{"1e-101", "", ProblemOutOfRange},
		{"1e", "", ProblemNotANumber},
		{"1e+-5", "", ProblemNotANumber},
		{"1e5x", "", ProblemNotANumber},
		{".", "", ProblemNotANumber},
		{"1.x", "", ProblemNotANumber},
		{"x.1", "", ProblemNotANumber},
		{"1:", "", ProblemNotANumber},
		{"/1", "", ProblemNotANumber},
		{".-5", "", ProblemNotANumber},
		{"", "", ProblemNotANumber},
	} {
		d, p := ParseDec(k.in)
		if p != k.problem || p == "" && d.String() != k.want {
			t.Errorf("ParseDec(%q) = %s, %q; want %s, %q", k.in, d, p, k.want, k.problem)
		}
	}
}

func TestDigits(t *testing.T) {
	for n := 1; n <= 120; n++ {
		p := new(big.Int).Exp(big.NewInt(10), big.NewInt(int64(n)), nil)
		below := new(big.Int).Sub(p, big.NewInt(1))
		for _, c := range []*big.Int{p, below, new(big.Int).Neg(p)} {
			if got, want := digits(c), len(new(big.Int).Abs(c).String()); got != want {
				t.Errorf("digits(%s) = %d, want %d", c, got, want)
			}
		}
	}
	if digits(new(big.Int)) != 1 {
		t.Error("digits(0) is not 1")
	}
}

func TestPow10(t *testing.T) {
	for _, n := range []int{0, 1, 127, 128, 200} {
		if got, want := pow10(n).String(), "1"+strings.Repeat("0", n); got != want {
			t.Errorf("pow10(%d) = %s", n, got)
		}
	}
}

func TestPlacesRoundsHalfToEven(t *testing.T) {
	for _, k := range []struct{ in, want string }{
		{"0.125", "0.12"}, {"0.135", "0.14"}, {"-0.125", "-0.12"}, {"-0.135", "-0.14"}, {"0.1251", "0.13"},
	} {
		d, _ := ParseDec(k.in)
		if got := d.Places(2, gen.RoundingModeHalfEven).String(); got != k.want {
			t.Errorf("%s to 2 places half_even = %s, want %s", k.in, got, k.want)
		}
	}
}

func TestString(t *testing.T) {
	for _, k := range []struct {
		d    Dec
		want string
	}{
		{Dec{c: big.NewInt(5), e: 2}, "500"},
		{Dec{c: new(big.Int), e: 3}, "0"},
		{Dec{c: big.NewInt(-5), e: -3}, "-0.005"},
	} {
		if got := k.d.String(); got != k.want {
			t.Errorf("String of %s × 10^%d = %s, want %s", k.d.c, k.d.e, got, k.want)
		}
	}
}

func TestExpOfATinyNumber(t *testing.T) {
	if got := work.exp(Dec{c: big.NewInt(3), e: -60}); got.Cmp(one) != 0 {
		t.Errorf("e^(3 × 10^-60) to 34 digits = %s, want 1", got)
	}
}

func TestExpLnAndPowAgreeWithPythonDecimal(t *testing.T) {
	b, err := os.ReadFile("../tests/sources/python-decimal/exp-ln-pow.json")
	if err != nil {
		t.Fatal(err)
	}
	var v struct {
		Reference string
		Exp       []struct{ X, Exp string }
		Ln        []struct{ X, Ln string }
		Pow       []struct{ X, Y, Pow string }
	}
	if err := json.Unmarshal(b, &v); err != nil || v.Reference == "" || len(v.Exp) == 0 || len(v.Ln) == 0 || len(v.Pow) == 0 {
		t.Fatalf("%v", err)
	}
	parse := func(s string) Dec {
		d, p := ParseDec(s)
		if p != "" {
			t.Fatalf("%s: %s", s, p)
		}
		return d
	}
	for _, e := range v.Exp {
		if got := work.exp(parse(e.X)); got.Cmp(parse(e.Exp)) != 0 {
			t.Errorf("e^%s = %s, %s gives %s", e.X, got, v.Reference, e.Exp)
		}
	}
	for _, e := range v.Ln {
		if got := work.ln(parse(e.X)); got.Cmp(parse(e.Ln)) != 0 {
			t.Errorf("ln %s = %s, %s gives %s", e.X, got, v.Reference, e.Ln)
		}
	}
	for _, e := range v.Pow {
		if got := work.pow(parse(e.X), parse(e.Y)); got.Cmp(parse(e.Pow)) != 0 {
			t.Errorf("%s^%s = %s, %s gives %s", e.X, e.Y, got, v.Reference, e.Pow)
		}
	}
}
