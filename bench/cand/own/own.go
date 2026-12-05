package own

import (
	"context"
	"encoding/json"
	"reflect"
	"sync"

	"github.com/ZhijieGears/finmath/ops"
)

var limits = ops.DefaultLimits()

func request[Q any](c map[string]any) *Q {
	key := reflect.ValueOf(c).UnsafePointer()
	if !Cache {
		return decode[Q](c)
	}
	if q, ok := decoded.Load(key); ok {
		return q.(*Q) //nolint:forcetypeassert // stored under this case by this function only
	}
	q := decode[Q](c)
	decoded.Store(key, q)
	return q
}

var Cache = true

func decode[Q any](c map[string]any) *Q {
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

var decoded sync.Map

func own[Q, R any](run func(context.Context, *Q, ops.Limits) []R) func(map[string]any) any {
	return func(c map[string]any) any {
		r := run(context.Background(), request[Q](c), limits)[0]
		return &r
	}
}

func unlimited[Q, R any](run func(context.Context, *Q) []R) func(context.Context, *Q, ops.Limits) []R {
	return func(ctx context.Context, q *Q, _ ops.Limits) []R { return run(ctx, q) }
}

var (
	Schedules           = own(ops.BuildSchedules)
	TimeValues          = own(unlimited(ops.SolveTimeValues))
	Accruals            = own(ops.AccrueInterest)
	YearFractions       = own(unlimited(ops.YearFractions))
	InternalRates       = own(ops.InternalRates)
	APR                 = own(ops.AnnualPercentageRates)
	Convert             = own(unlimited(ops.ConvertRates))
	Depreciate          = own(ops.Depreciate)
	CompareDepreciation = own(ops.CompareDepreciation)
	Inventory           = own(ops.CostInventory)
	EffectiveInterest   = own(ops.AmortiseEffectiveInterest)
	Leases              = own(ops.MeasureLeases)
)
