package ops

import (
	"context"

	"github.com/ZhijieGears/finmath/gen"
)

type layer struct{ qty, cost Dec }

type movement struct {
	issue     bool
	qty, cost Dec
}

func CostInventory(_ context.Context, req *gen.InventoryRequest, lim Limits) []gen.InventoryResult {
	out := make([]gen.InventoryResult, len(req.Values))
	for i, v := range req.Values {
		r, f := costItem(req, v, lim)
		if f != nil {
			r = gen.InventoryResult{Problem: f.problem(), Field: f.field()}
			if f.Problem == ProblemInsufficientQuantity {
				r.Movement = gen.NewOptInt(f.index)
			}
		}
		out[i] = r
	}
	return out
}

func readMovements(v gen.InventoryRequestValuesItem, lim Limits) (layer, []movement, *Fault) {
	open := layer{zero, zero}
	if v.Opening.Set {
		var p gen.ValueProblem
		if open.qty, p = ParseDec(string(v.Opening.Value.Quantity)); p != "" {
			return open, nil, &Fault{Problem: p, Field: "opening.quantity"}
		}
		if open.cost, p = ParseDec(string(v.Opening.Value.Cost)); p != "" {
			return open, nil, &Fault{Problem: p, Field: "opening.cost"}
		}
		if open.qty.Sign() < 0 {
			return open, nil, &Fault{Problem: ProblemNonpositive, Field: "opening.quantity"}
		}
	}
	if len(v.Movements) > lim.Movements {
		return open, nil, fault(ProblemOverLimit)
	}
	ms := make([]movement, len(v.Movements))
	for i, m := range v.Movements {
		q, p := ParseDec(string(m.Quantity))
		if p != "" {
			return open, nil, &Fault{Problem: p, Field: "quantity"}
		}
		if q.Sign() <= 0 {
			return open, nil, &Fault{Problem: ProblemNonpositive, Field: "quantity"}
		}
		ms[i] = movement{issue: m.Kind == gen.InventoryRequestValuesItemMovementsItemKindIssue, qty: q, cost: zero}
		if !ms[i].issue {
			if !m.Cost.Set {
				return open, nil, missing("cost")
			}
			if ms[i].cost, p = ParseDec(string(m.Cost.Value)); p != "" {
				return open, nil, &Fault{Problem: p, Field: "cost"}
			}
		}
	}
	return open, ms, nil
}

func costItem(req *gen.InventoryRequest, v gen.InventoryRequestValuesItem, lim Limits) (gen.InventoryResult, *Fault) {
	sc, mode := req.Rounding.Scale, req.Rounding.Mode
	open, ms, f := readMovements(v, lim)
	if f != nil {
		return gen.InventoryResult{}, f
	}
	unitCost := func(cost, qty Dec) Dec {
		u := work.quo(cost, qty)
		if req.UnitCostRounding.Set {
			u = u.Places(req.UnitCostRounding.Value.Scale, req.UnitCostRounding.Value.Mode)
		}
		return u
	}
	res := gen.InventoryResult{Movements: make([]gen.InventoryResultMovementsItem, len(ms))}
	issuedQ, issuedC := zero, zero
	var unit Dec
	hasUnit := false
	var layers []layer
	if open.qty.Sign() > 0 || !open.cost.IsZero() {
		layers = append(layers, open)
	}
	if req.Method == gen.InventoryRequestMethodPeriodicAverage {
		q, c := open.qty, open.cost
		for _, m := range ms {
			if !m.issue {
				q, c = q.Add(m.qty), c.Add(m.cost)
			}
		}
		if q.Sign() > 0 {
			unit, hasUnit = unitCost(c, q), true
		}
	}
	balQ, balC := open.qty, open.cost
	for i, m := range ms {
		if !m.issue {
			balQ, balC = balQ.Add(m.qty), balC.Add(m.cost)
			layers = append(layers, layer{m.qty, m.cost})
			if req.Method == gen.InventoryRequestMethodMovingAverage {
				unit, hasUnit = unitCost(balC, balQ), true
			}
			res.Movements[i] = gen.InventoryResultMovementsItem{Quantity: m.qty.Trim(), Cost: m.cost.String(), BalanceQuantity: balQ.Trim(), BalanceCost: balC.Places(sc, mode).String()}
			continue
		}
		if balQ.Less(m.qty) {
			return res, &Fault{Problem: ProblemInsufficientQuantity, index: i}
		}
		var cost Dec
		switch req.Method { //nolint:exhaustive // both average methods share the fall-through
		case gen.InventoryRequestMethodFifo:
			cost, layers = takeFIFO(layers, m.qty, unitCost, sc, mode)
		default:
			if !hasUnit && balQ.Sign() > 0 {
				unit, hasUnit = unitCost(balC, balQ), true
			}
			cost = work.mul(m.qty, unit).Places(sc, mode)
			if m.qty.Cmp(balQ) == 0 && req.Method == gen.InventoryRequestMethodMovingAverage {
				cost = balC
			}
		}
		balQ, balC = balQ.Sub(m.qty), balC.Sub(cost)
		issuedQ, issuedC = issuedQ.Add(m.qty), issuedC.Add(cost)
		res.Movements[i] = gen.InventoryResultMovementsItem{Quantity: m.qty.Trim(), Cost: cost.Places(sc, mode).String(), BalanceQuantity: balQ.Trim(), BalanceCost: balC.Places(sc, mode).String()}
	}
	if req.Method == gen.InventoryRequestMethodPeriodicAverage && balQ.IsZero() && !balC.IsZero() {
		for i := len(ms) - 1; i >= 0; i-- {
			if ms[i].issue {
				c, _ := ParseDec(res.Movements[i].Cost)
				c = c.Add(balC)
				issuedC = issuedC.Add(balC)
				res.Movements[i].Cost = c.Places(sc, mode).String()
				res.Movements[i].BalanceCost = zero.Places(sc, mode).String()
				balC = zero
				break
			}
		}
	}
	if hasUnit {
		res.UnitCost = gen.NewOptString(unit.Trim())
	}
	res.IssuedQuantity = gen.NewOptString(issuedQ.Trim())
	res.IssuedCost = gen.NewOptString(issuedC.Places(sc, mode).String())
	res.ClosingQuantity = gen.NewOptString(balQ.Trim())
	res.ClosingCost = gen.NewOptString(balC.Places(sc, mode).String())
	return res, nil
}

func takeFIFO(layers []layer, qty Dec, unitCost func(cost, qty Dec) Dec, sc int, mode gen.RoundingMode) (Dec, []layer) {
	cost := zero
	for qty.Sign() > 0 && len(layers) > 0 {
		l := layers[0]
		if !qty.Less(l.qty) {
			cost, qty = cost.Add(l.cost), qty.Sub(l.qty)
			layers = layers[1:]
			continue
		}
		part := work.mul(qty, unitCost(l.cost, l.qty)).Places(sc, mode)
		cost = cost.Add(part)
		layers[0] = layer{l.qty.Sub(qty), l.cost.Sub(part)}
		qty = zero
	}
	return cost, layers
}
