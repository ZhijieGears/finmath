package ops

import (
	"math"
	"math/big"
	"strconv"
	"strings"

	"github.com/ZhijieGears/finmath/gen"
)

// Dec is c × 10^e, exact; c is never changed after it is made.
type Dec struct {
	c *big.Int
	e int
}

const (
	precision   = 34
	maxExponent = 100
)

var (
	zero = Dec{c: new(big.Int)}
	one  = Dec{c: big.NewInt(1)}
)

func Int(i int64) Dec { return Dec{c: big.NewInt(i)} }

func ParseDec(s string) (Dec, gen.ValueProblem) {
	if s == "" {
		return zero, ProblemNotANumber
	}
	neg := false
	switch s[0] {
	case '-':
		neg = true
		s = s[1:]
	case '+':
		s = s[1:]
	}
	mant, exp := s, 0
	if i := strings.IndexAny(s, "eE"); i >= 0 {
		mant = s[:i]
		es := strings.TrimPrefix(strings.TrimPrefix(s[i+1:], "+"), "-")
		if es == "" || len(s[i+1:])-len(es) > 1 || !allDigits(es) {
			return zero, ProblemNotANumber
		}
		e, err := strconv.Atoi(s[i+1:])
		if err != nil {
			return zero, ProblemOutOfRange
		}
		if e > maxExponent || e < -maxExponent {
			return zero, ProblemOutOfRange
		}
		exp = e
	}
	ip, fp, _ := strings.Cut(mant, ".")
	if ip == "" && fp == "" || !allDigits(ip) || !allDigits(fp) {
		return zero, ProblemNotANumber
	}
	c, ok := new(big.Int).SetString(ip+fp, 10)
	if !ok {
		return zero, ProblemNotANumber
	}
	if neg {
		c.Neg(c)
	}
	return Dec{c: c, e: exp - len(fp)}, ""
}

func allDigits(s string) bool {
	for i := 0; i < len(s); i++ {
		if s[i] < '0' || s[i] > '9' {
			return false
		}
	}
	return true
}

func (x Dec) Sign() int       { return x.c.Sign() }
func (x Dec) IsZero() bool    { return x.c.Sign() == 0 }
func (x Dec) Neg() Dec        { return Dec{c: new(big.Int).Neg(x.c), e: x.e} }
func (x Dec) Abs() Dec        { return Dec{c: new(big.Int).Abs(x.c), e: x.e} }
func (x Dec) Cmp(y Dec) int   { return x.Sub(y).Sign() }
func (x Dec) Less(y Dec) bool { return x.Cmp(y) < 0 }

func align(x, y Dec) (*big.Int, *big.Int, int) {
	switch {
	case x.e == y.e:
		return x.c, y.c, x.e
	case x.e > y.e:
		return new(big.Int).Mul(x.c, pow10(x.e-y.e)), y.c, y.e
	default:
		return x.c, new(big.Int).Mul(y.c, pow10(y.e-x.e)), x.e
	}
}

func (x Dec) Add(y Dec) Dec {
	a, b, e := align(x, y)
	return Dec{c: new(big.Int).Add(a, b), e: e}
}

func (x Dec) Sub(y Dec) Dec {
	a, b, e := align(x, y)
	return Dec{c: new(big.Int).Sub(a, b), e: e}
}

type ctx struct{ p int }

var work = ctx{precision}

func (k ctx) add(x, y Dec) Dec { return k.round(x.Add(y)) }
func (k ctx) sub(x, y Dec) Dec { return k.round(x.Sub(y)) }
func (k ctx) mul(x, y Dec) Dec {
	return k.round(Dec{c: new(big.Int).Mul(x.c, y.c), e: x.e + y.e})
}

func (k ctx) quo(x, y Dec) Dec {
	if x.IsZero() {
		return zero
	}
	shift := k.p + 1 + digits(y.c) - digits(x.c)
	if shift < 0 {
		shift = 0
	}
	n := new(big.Int).Mul(x.c, pow10(shift))
	q, r := new(big.Int).QuoRem(n, y.c, new(big.Int))
	return roundSig(q, x.e-y.e-shift, k.p, gen.RoundingModeHalfEven, r.Sign() != 0)
}

func (k ctx) round(x Dec) Dec {
	if digits(x.c) <= k.p {
		return x
	}
	return roundSig(x.c, x.e, k.p, gen.RoundingModeHalfEven, false)
}

func digits(c *big.Int) int {
	if c.Sign() == 0 {
		return 1
	}
	n := int(float64(c.BitLen())*0.30102999566398120) + 1
	a := new(big.Int).Abs(c)
	if a.Cmp(pow10(n-1)) < 0 {
		n--
	}
	if a.Cmp(pow10(n)) >= 0 {
		n++
	}
	return n
}

func pow10(n int) *big.Int {
	return new(big.Int).Exp(big.NewInt(10), big.NewInt(int64(n)), nil)
}

// roundSig rounds c × 10^e to p significant digits. sticky says a non-zero part below c, of c's sign, was cut
// off already (c is the truncation toward zero of the value).
func roundSig(c *big.Int, e, p int, mode gen.RoundingMode, sticky bool) Dec {
	drop := digits(c) - p
	if drop <= 0 {
		if !sticky {
			return Dec{c: c, e: e}
		}
		return roundDrop(new(big.Int).Mul(c, big.NewInt(10)), e-1, 1, mode, true)
	}
	return roundDrop(c, e, drop, mode, sticky)
}

func roundDrop(c *big.Int, e, drop int, mode gen.RoundingMode, sticky bool) Dec {
	neg := c.Sign() < 0
	a := new(big.Int).Abs(c)
	q, r := new(big.Int).QuoRem(a, pow10(drop), new(big.Int))
	half := new(big.Int).Mul(big.NewInt(5), pow10(drop-1))
	cmp := r.Cmp(half)
	if cmp == 0 && sticky {
		cmp = 1
	}
	exact := r.Sign() == 0 && !sticky
	if away(mode, neg, exact, cmp, q.Bit(0) == 1) {
		q.Add(q, big.NewInt(1))
	}
	if neg {
		q.Neg(q)
	}
	return Dec{c: q, e: e + drop}
}

func away(mode gen.RoundingMode, neg, exact bool, cmp int, odd bool) bool {
	if exact {
		return false
	}
	switch mode { //nolint:exhaustive // the half modes only matter at a tie, below
	case gen.RoundingModeUp:
		return true
	case gen.RoundingModeDown:
		return false
	case gen.RoundingModeCeiling:
		return !neg
	case gen.RoundingModeFloor:
		return neg
	}
	if cmp != 0 {
		return cmp > 0
	}
	switch mode { //nolint:exhaustive // the directed modes returned above; half_even is the default
	case gen.RoundingModeHalfUp:
		return true
	case gen.RoundingModeHalfDown:
		return false
	case gen.RoundingModeHalfCeiling:
		return !neg
	case gen.RoundingModeHalfFloor:
		return neg
	default:
		return odd
	}
}

func (x Dec) Places(places int, mode gen.RoundingMode) Dec {
	if -x.e <= places {
		return Dec{c: new(big.Int).Mul(x.c, pow10(places+x.e)), e: -places}
	}
	return roundDrop(x.c, x.e, -x.e-places, mode, false)
}

func (x Dec) Fixed(places int, mode gen.RoundingMode) string {
	return x.Places(places, mode).String()
}

func (x Dec) String() string {
	s := new(big.Int).Abs(x.c).String()
	neg := x.c.Sign() < 0
	switch {
	case x.e >= 0:
		if x.c.Sign() != 0 {
			s += strings.Repeat("0", x.e)
		}
	default:
		f := -x.e
		if len(s) <= f {
			s = strings.Repeat("0", f-len(s)+1) + s
		}
		s = s[:len(s)-f] + "." + s[len(s)-f:]
	}
	if neg {
		return "-" + s
	}
	return s
}

func (x Dec) Trim() string {
	s := x.String()
	if strings.Contains(s, ".") {
		s = strings.TrimRight(strings.TrimRight(s, "0"), ".")
	}
	if s == "-0" {
		return "0"
	}
	return s
}

func (x Dec) Sig() string { return work.round(x).Trim() }

func (k ctx) powInt(x Dec, n int) Dec {
	g := ctx{k.p + 6}
	if n < 0 {
		return k.quo(one, g.powInt(x, -n))
	}
	r := one
	b := x
	for n > 0 {
		if n&1 == 1 {
			r = g.mul(r, b)
		}
		n >>= 1
		if n > 0 {
			b = g.mul(b, b)
		}
	}
	return k.round(r)
}

func (x Dec) float() float64 {
	f, _ := strconv.ParseFloat(x.c.String()+"e"+strconv.Itoa(x.e), 64)
	return f
}

func fromFloat(f float64) Dec {
	d, _ := ParseDec(strconv.FormatFloat(f, 'e', 16, 64))
	return d
}

func (k ctx) exp(x Dec) Dec {
	if x.IsZero() {
		return one
	}
	m := 0
	if a := math.Abs(x.float()); a > 1e-3 {
		m = int(math.Ceil(math.Log2(a/1e-3))) + 1
	}
	g := ctx{k.p + 8 + m/3}
	r := g.quo(x, g.powInt(Int(2), m))
	sum, term := one, one
	for i := int64(1); ; i++ {
		term = g.quo(g.mul(term, r), Int(i))
		if term.IsZero() || digits(term.c)+term.e < digits(sum.c)+sum.e-g.p-2 {
			break
		}
		sum = g.add(sum, term)
	}
	for range m {
		sum = g.mul(sum, sum)
	}
	return k.round(sum)
}

func (k ctx) ln(x Dec) Dec {
	if x.Cmp(one) == 0 {
		return zero
	}
	g := ctx{k.p + 8}
	// x = m × 10^n with m near 1 keeps the iteration's exp small.
	n := digits(x.c) + x.e - 1
	m := Dec{c: x.c, e: x.e - n}
	y := fromFloat(math.Log(m.float()))
	for range 4 {
		ey := g.exp(y)
		y = g.add(y, g.quo(g.mul(Int(2), g.sub(m, ey)), g.add(m, ey)))
	}
	if n != 0 {
		ln10, _ := ParseDec(ln10Digits)
		y = g.add(y, g.mul(Int(int64(n)), ln10))
	}
	return k.round(y)
}

const ln10Digits = "2.302585092994045684017960468071497013218"

func (k ctx) pow(x, y Dec) Dec {
	if n, ok := y.int(); ok && n > -1e6 && n < 1e6 {
		return k.powInt(x, int(n))
	}
	if x.IsZero() {
		return zero
	}
	g := ctx{k.p + 6}
	return k.round(g.exp(g.mul(y, g.ln(x))))
}

func (x Dec) int() (int64, bool) {
	if x.e >= 0 {
		v := new(big.Int).Mul(x.c, pow10(x.e))
		return v.Int64(), v.IsInt64()
	}
	q, r := new(big.Int).QuoRem(x.c, pow10(-x.e), new(big.Int))
	return q.Int64(), r.Sign() == 0 && q.IsInt64()
}

func (x Dec) mulInt(n int64) Dec { return Dec{c: new(big.Int).Mul(x.c, big.NewInt(n)), e: x.e} }
