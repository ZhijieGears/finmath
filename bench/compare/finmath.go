package compare

import (
	"encoding/json"
	"math/big"

	"github.com/ZhijieGears/finmath/bench/adapt/alpeb"
	"github.com/ZhijieGears/finmath/bench/adapt/apd"
	"github.com/ZhijieGears/finmath/bench/adapt/gofinancial"
	"github.com/ZhijieGears/finmath/bench/adapt/goinvest"
	"github.com/ZhijieGears/finmath/bench/adapt/goxirr"
	"github.com/ZhijieGears/finmath/bench/adapt/own"
	"github.com/ZhijieGears/finmath/bench/adapt/shopspring"
	"github.com/ZhijieGears/finmath/internal/casejson"
)

var input = []string{"value"}

var Parts = []Part{
	{Name: "等额本息", Input: input, Candidates: []Candidate{
		{Name: Own, Prepare: own.PrepareSchedules, Run: own.Schedules},
		{Name: "razorpay/go-financial", Run: gofinancial.Schedule},
	}},
	{Name: "等额本金、先息后本与到期一次还本", Input: input, Candidates: []Candidate{{Name: Own, Prepare: own.PrepareSchedules, Run: own.Schedules}}},
	{Name: "浮动利率", Input: input, Candidates: []Candidate{{Name: Own, Prepare: own.PrepareSchedules, Run: own.Schedules}}},
	{Name: "复利与货币时间价值", Input: input, Candidates: []Candidate{
		{Name: Own, Prepare: own.PrepareTimeValues, Run: own.TimeValues},
		{Name: "razorpay/go-financial", Run: gofinancial.TimeValue},
		{Name: "alpeb/go-finance", Run: alpeb.TimeValue},
	}},
	{Name: "罚息与计息", Input: input, Candidates: []Candidate{{Name: Own, Prepare: own.PrepareAccruals, Run: own.Accruals}}},
	{Name: "计息天数", Input: input, Check: yearFractionCheck, Candidates: []Candidate{
		{Name: Own, Prepare: own.PrepareYearFractions, Run: own.YearFractions},
		{Name: "alpeb/go-finance", Run: alpeb.YearFraction},
	}},
	{Name: "IRR 与 XIRR", Input: input, Candidates: []Candidate{
		{Name: Own, Prepare: own.PrepareInternalRates, Run: own.InternalRates},
		{Name: "alpeb/go-finance", Run: alpeb.InternalRate},
		{Name: "goinvest/fin", Run: goinvest.InternalRate},
		{Name: "cskr/go-xirr", Run: goxirr.InternalRate},
	}},
	{Name: "APR 与年化利率", Input: input, Candidates: []Candidate{{Name: Own, Prepare: own.PrepareAPR, Run: own.APR}}},
	{Name: "利率换算", Input: input, Candidates: []Candidate{
		{Name: Own, Footprint: "own-convert", Prepare: own.PrepareConvert, Run: own.Convert},
		{Name: "cockroachdb/apd", Footprint: "apd-convert", Prepare: apd.Prepare, Run: apd.Run},
		{Name: "shopspring/decimal", Footprint: "shopspring-convert", Prepare: shopspring.Prepare, Run: shopspring.Run},
	}},
	{Name: "直线法与工作量法", Input: input, Candidates: []Candidate{
		{Name: Own, Prepare: own.PrepareDepreciate, Run: own.Depreciate},
		{Name: "alpeb/go-finance", Run: alpeb.StraightLine},
	}},
	{Name: "加速折旧", Input: input, Candidates: []Candidate{
		{Name: Own, Prepare: own.PrepareDepreciate, Run: own.Depreciate},
		{Name: "alpeb/go-finance", Run: alpeb.Accelerated},
	}},
	{Name: "税会差异", Input: input, Candidates: []Candidate{{Name: Own, Prepare: own.PrepareCompareDepreciation, Run: own.CompareDepreciation}}},
	{Name: "先进先出", Input: input, Candidates: []Candidate{{Name: Own, Prepare: own.PrepareInventory, Run: own.Inventory}}},
	{Name: "加权平均", Input: input, Candidates: []Candidate{{Name: Own, Prepare: own.PrepareInventory, Run: own.Inventory}}},
	{Name: "实际利率法摊余成本", Input: input, Candidates: []Candidate{{Name: Own, Prepare: own.PrepareEffectiveInterest, Run: own.EffectiveInterest}}},
	{Name: "租赁计量", Input: input, Candidates: []Candidate{{Name: Own, Prepare: own.PrepareLeases, Run: own.Leases}}},
}

// QuantLib 1.44 and go-finance give binary floating-point year fractions: days and problems are compared exactly,
// the fraction to 1e-15 relative.
func yearFractionCheck(got any, k map[string]any) bool {
	b, err := json.Marshal(got)
	if err != nil {
		return false
	}
	var g map[string]any
	if casejson.Decode(b, &g) != nil {
		return false
	}
	for _, f := range []string{"problem", "field", "days"} {
		if !casejson.Same(g[f], k[f]) {
			return false
		}
	}
	if k["problem"] != nil {
		return true
	}
	x, okX := g["year_fraction"].(string)
	y, okY := k["year_fraction"].(string)
	a, okA := new(big.Rat).SetString(x)
	w, okW := new(big.Rat).SetString(y)
	if !okX || !okY || !okA || !okW {
		return false
	}
	if w.Sign() == 0 {
		return a.Sign() == 0
	}
	d := new(big.Rat).Quo(new(big.Rat).Sub(a, w), w)
	return new(big.Rat).Abs(d).Cmp(big.NewRat(1, 1_000_000_000_000_000)) <= 0
}
