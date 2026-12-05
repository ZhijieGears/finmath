package compare

import (
	"math/big"

	"github.com/ZhijieGears/finmath/bench/cand/alpeb"
	"github.com/ZhijieGears/finmath/bench/cand/gofinancial"
	"github.com/ZhijieGears/finmath/bench/cand/goinvest"
	"github.com/ZhijieGears/finmath/bench/cand/goxirr"
	"github.com/ZhijieGears/finmath/bench/cand/own"
	"github.com/ZhijieGears/finmath/bench/kit"
)

var input = []string{"value"}

func scheduleOf(c map[string]any) (string, int) {
	v := kit.Value(c)
	return kit.Str(v["method"]), len(kit.List(v["rates"]))
}

func methodKind(c map[string]any) string { return kit.Str(kit.Obj(kit.Value(c)["method"])["kind"]) }

var Parts = []Part{
	{
		Name: "等额本息", File: "build-schedules.json", Input: input,
		Select:     func(c map[string]any) bool { m, n := scheduleOf(c); return m == "annuity" && n == 1 },
		Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.Schedules}, {Name: "razorpay/go-financial", Footprint: "go-financial", Run: gofinancial.Schedule, Same: true}},
	},
	{
		Name: "等额本金、先息后本与到期一次还本", File: "build-schedules.json", Input: input,
		Select:     func(c map[string]any) bool { m, n := scheduleOf(c); return m != "annuity" && n == 1 },
		Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.Schedules}},
	},
	{
		Name: "浮动利率", File: "build-schedules.json", Input: input,
		Select:     func(c map[string]any) bool { _, n := scheduleOf(c); return n > 1 },
		Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.Schedules}},
	},
	{
		Name: "复利与货币时间价值", File: "solve-time-values.json", Input: input,
		Candidates: []Candidate{
			{Name: Own, Footprint: "own", Run: own.TimeValues},
			{Name: "razorpay/go-financial", Footprint: "go-financial", Run: gofinancial.TimeValue, Same: true},
			{Name: "alpeb/go-finance", Footprint: "go-finance", Run: alpeb.TimeValue, Same: true},
		},
	},
	{Name: "罚息与计息", File: "accrue-interest.json", Input: input, Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.Accruals}}},
	{
		Name: "计息天数", File: "year-fractions.json", Input: input, Check: yearFractionCheck,
		Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.YearFractions}, {Name: "alpeb/go-finance", Footprint: "go-finance", Run: alpeb.YearFraction, Same: true}},
	},
	{
		Name: "IRR 与 XIRR", File: "internal-rates.json", Input: input,
		Candidates: []Candidate{
			{Name: Own, Footprint: "own", Run: own.InternalRates},
			{Name: "alpeb/go-finance", Footprint: "go-finance", Run: alpeb.InternalRate, Same: true},
			{Name: "goinvest/fin", Footprint: "goinvest-fin", Run: goinvest.InternalRate, Same: true},
			{Name: "cskr/go-xirr", Footprint: "go-xirr", Run: goxirr.InternalRate, Same: true},
		},
	},
	{Name: "APR 与年化利率", File: "annual-percentage-rates.json", Input: input, Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.APR}}},
	{
		Name: "利率换算", File: "convert-rates.json", Input: input,
		Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.Convert}, {Name: "alpeb/go-finance", Footprint: "go-finance", Run: alpeb.Convert, Same: true}},
	},
	{
		Name: "直线法与工作量法", File: "depreciate.json", Input: input,
		Select: func(c map[string]any) bool {
			k := methodKind(c)
			return k == "straight_line" || k == "units_of_production"
		},
		Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.Depreciate}, {Name: "alpeb/go-finance", Footprint: "go-finance", Run: alpeb.StraightLine, Same: true}},
	},
	{
		Name: "加速折旧", File: "depreciate.json", Input: input,
		Select: func(c map[string]any) bool {
			k := methodKind(c)
			return k != "straight_line" && k != "units_of_production"
		},
		Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.Depreciate}, {Name: "alpeb/go-finance", Footprint: "go-finance", Run: alpeb.Accelerated, Same: true}},
	},
	{Name: "税会差异", File: "compare-depreciation.json", Input: input, Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.CompareDepreciation}}},
	{
		Name: "先进先出", File: "cost-inventory.json", Input: input,
		Select:     func(c map[string]any) bool { return kit.Str(kit.Params(c)["method"]) == "fifo" },
		Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.Inventory}},
	},
	{
		Name: "加权平均", File: "cost-inventory.json", Input: input,
		Select:     func(c map[string]any) bool { return kit.Str(kit.Params(c)["method"]) != "fifo" },
		Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.Inventory}},
	},
	{Name: "实际利率法摊余成本", File: "amortise-effective-interest.json", Input: input, Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.EffectiveInterest}}},
	{Name: "租赁计量", File: "measure-leases.json", Input: input, Candidates: []Candidate{{Name: Own, Footprint: "own", Run: own.Leases}}},
}

// QuantLib 1.44 and go-finance give binary floating-point year fractions: days and problems are compared exactly,
// the fraction to 1e-15 relative.
func yearFractionCheck(got any, k map[string]any) bool {
	g := kit.AsJSON(got)
	if g == nil {
		return false
	}
	for _, f := range []string{"problem", "field", "days"} {
		if g[f] != k[f] {
			return false
		}
	}
	if k["problem"] != nil {
		return true
	}
	a, okA := new(big.Rat).SetString(kit.Str(g["year_fraction"]))
	b, okB := new(big.Rat).SetString(kit.Str(k["year_fraction"]))
	if !okA || !okB {
		return false
	}
	if b.Sign() == 0 {
		return a.Sign() == 0
	}
	d := new(big.Rat).Quo(new(big.Rat).Sub(a, b), b)
	return new(big.Rat).Abs(d).Cmp(big.NewRat(1, 1_000_000_000_000_000)) <= 0
}
