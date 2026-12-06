// Package own runs the Gear's own operations (ops) on the cases for devkit v0.13.0's gearbench: Prepare decodes a case into the operation's
// request outside the timing, Run computes it.
package own

import (
	"context"
	"encoding/json"

	"github.com/ZhijieGears/finmath/ops"
)

var limits = ops.DefaultLimits()

func decode[Q any](c map[string]any) any {
	body := map[string]any{"values": []any{c["value"]}}
	if p, ok := c["params"].(map[string]any); ok {
		for k, v := range p {
			body[k] = v
		}
	}
	b, err := json.Marshal(body)
	if err != nil {
		panic(err)
	}
	q := new(Q)
	if err := json.Unmarshal(b, q); err != nil {
		panic(err)
	}
	return q
}

func op[Q, R any](run func(context.Context, *Q, ops.Limits) []R) (func(map[string]any) any, func(any) any) {
	return decode[Q], func(in any) any {
		q, _ := in.(*Q)
		r := run(context.Background(), q, limits)[0]
		return &r
	}
}

func unlimited[Q, R any](run func(context.Context, *Q) []R) func(context.Context, *Q, ops.Limits) []R {
	return func(ctx context.Context, q *Q, _ ops.Limits) []R { return run(ctx, q) }
}

var (
	PrepareSchedules, Schedules                     = op(ops.BuildSchedules)
	PrepareTimeValues, TimeValues                   = op(unlimited(ops.SolveTimeValues))
	PrepareAccruals, Accruals                       = op(ops.AccrueInterest)
	PrepareYearFractions, YearFractions             = op(unlimited(ops.YearFractions))
	PrepareInternalRates, InternalRates             = op(ops.InternalRates)
	PrepareAPR, APR                                 = op(ops.AnnualPercentageRates)
	PrepareConvert, Convert                         = op(unlimited(ops.ConvertRates))
	PrepareDepreciate, Depreciate                   = op(ops.Depreciate)
	PrepareCompareDepreciation, CompareDepreciation = op(ops.CompareDepreciation)
	PrepareInventory, Inventory                     = op(ops.CostInventory)
	PrepareEffectiveInterest, EffectiveInterest     = op(ops.AmortiseEffectiveInterest)
	PrepareLeases, Leases                           = op(ops.MeasureLeases)
)
