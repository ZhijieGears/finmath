package main

import (
	"fmt"
	"math/big"
	"slices"
	"strconv"
)

func yearAmounts(cost, salvage D, m obj) []D {
	life := integer(m, "life_months")
	if life%12 != 0 {
		panic(problem{problem: "not_whole_years"})
	}
	n := life / 12
	base := sub(cost, salvage)
	kind := str(m, "kind")
	var out []D
	if kind == "sum_of_years_digits" {
		s := num(int64(n * (n + 1) / 2))
		if !has(m, "ascending") {
			panic(missing{"ascending"})
		}
		asc, _ := m["ascending"].(bool)
		for y := 1; y <= n; y++ {
			w := n - y + 1
			if asc {
				w = y
			}
			out = append(out, div(mul(base, num(int64(w))), s))
		}
		return out
	}
	book := cost
	if kind == "double_declining_cn" {
		if n == 1 {
			return []D{base}
		}
		rate := div(num(2), num(int64(n)))
		for y := 1; y < n-1; y++ {
			d := mul(book, rate)
			out = append(out, d)
			book = sub(book, d)
		}
		half := div(sub(book, salvage), num(2))
		return append(out, half, sub(sub(book, salvage), half))
	}
	var rate D
	if kind == "declining_balance_es" {
		coef := dec("2.5")
		switch {
		case n < 5:
			coef = dec("1.5")
		case n < 8:
			coef = num(2)
		}
		rate = div(coef, num(int64(n)))
		if floor := dec("0.11"); cmp(rate, floor) < 0 {
			rate = floor
		}
	} else {
		if !has(m, "factor") {
			panic(missing{"factor"})
		}
		if !has(m, "switch_to_straight_line") {
			panic(missing{"switch_to_straight_line"})
		}
		f := decOf(m, "factor")
		if f.Sign() <= 0 {
			panic(problem{"nonpositive", "factor"})
		}
		rate = div(f, num(int64(n)))
	}
	switchSL, _ := m["switch_to_straight_line"].(bool)
	switched := false
	for y := 1; y <= n; y++ {
		left := sub(book, salvage)
		var d D
		if y == n {
			d = left
		} else {
			d = mul(book, rate)
			if switchSL {
				sl := div(left, num(int64(n-y+1)))
				if switched || cmp(d, sl) < 0 {
					d, switched = sl, true
				}
			}
			if cmp(left, d) < 0 {
				d = left
			}
		}
		out = append(out, d)
		book = sub(book, d)
	}
	return out
}

type monthAmount struct {
	year, month int
	amount      D
}

func months(cost D, start date, m obj, sc int, mode string) []monthAmount {
	if !has(m, "salvage") {
		panic(missing{"salvage"})
	}
	salvage := decOf(m, "salvage")
	if cost.Sign() <= 0 {
		panic(problem{"nonpositive", "cost"})
	}
	if salvage.Sign() < 0 || cmp(salvage, cost) > 0 {
		panic(problem{"nonpositive", "salvage"})
	}
	y, mo, d := start.Year(), int(start.Month()), start.Day()
	if !has(m, "start_rule") {
		panic(missing{"start_rule"})
	}
	f := rat(1, 1)
	switch str(m, "start_rule") {
	case "next_month":
		mo++
		if mo > 12 {
			y, mo = y+1, 1
		}
	case "day_pro_rata":
		md := mdays(y, mo)
		f = rat(md-d+1, md)
	}
	base := sub(cost, salvage)
	life := integer(m, "life_months")
	plug := true
	var amounts []D
	if str(m, "kind") == "units_of_production" {
		if !has(m, "total_units") {
			panic(missing{"total_units"})
		}
		total := decOf(m, "total_units")
		if total.Sign() <= 0 {
			panic(problem{"nonpositive", "total_units"})
		}
		if len(list(m, "units")) == 0 {
			panic(missing{"units"})
		}
		sum := zero
		var units []D
		for _, u := range list(m, "units") {
			x := dec(asStr(u))
			if x.Sign() < 0 {
				panic(problem{"nonpositive", "units"})
			}
			units = append(units, x)
			sum = add(sum, x)
		}
		if cmp(sum, total) > 0 {
			panic(problem{"out_of_range", "units"})
		}
		for _, u := range units {
			amounts = append(amounts, div(mul(base, u), total))
		}
		plug = cmp(sum, total) == 0
	} else {
		var amount func(u0, u1 *big.Rat) D
		if str(m, "kind") == "straight_line" {
			amount = func(u0, u1 *big.Rat) D {
				w := new(big.Rat).Sub(u1, u0)
				den := new(big.Int).Mul(w.Denom(), big.NewInt(int64(life)))
				return div(mul(base, dec(w.Num().String())), dec(den.String()))
			}
		} else {
			years := yearAmounts(cost, salvage, m)
			amount = func(u0, u1 *big.Rat) D {
				s := zero
				for yi, a := range years {
					lo, hi := maxRat(u0, rat(12*yi, 1)), minRat(u1, rat(12*yi+12, 1))
					if lo.Cmp(hi) < 0 {
						w := new(big.Rat).Sub(hi, lo)
						den := new(big.Int).Mul(w.Denom(), big.NewInt(12))
						s = add(s, div(mul(a, dec(w.Num().String())), dec(den.String())))
					}
				}
				return s
			}
		}
		u0 := rat(0, 1)
		lifeR := rat(life, 1)
		for j := 0; ; j++ {
			u1 := minRat(new(big.Rat).Add(f, rat(j, 1)), lifeR)
			amounts = append(amounts, amount(u0, u1))
			if u1.Cmp(lifeR) == 0 {
				break
			}
			u0 = u1
		}
	}
	var out []monthAmount
	acc, exact := zero, zero
	for i, a := range amounts {
		exact = add(exact, a)
		r := sub(rnd(exact, sc, mode), acc)
		if plug && i == len(amounts)-1 {
			r = sub(base, acc)
		}
		acc = add(acc, r)
		out = append(out, monthAmount{y, mo, r})
		mo++
		if mo > 12 {
			y, mo = y+1, 1
		}
	}
	return out
}

func minRat(a, b *big.Rat) *big.Rat {
	if a.Cmp(b) <= 0 {
		return a
	}
	return b
}

func maxRat(a, b *big.Rat) *big.Rat {
	if a.Cmp(b) >= 0 {
		return a
	}
	return b
}

type ruleVersion struct {
	from date
	name string
}

// Directive 2008/48/EC article 27 (as corrected), Directive (EU) 2023/2225 articles 47–48, 企业会计准则第4号 (2006),
// Ley 27/2014 disposición final duodécima: each version from the day it applies.
var rules = map[string][]ruleVersion{
	"eu_ccd":               {{ymd(2010, 6, 11), "Directive 2008/48/EC annex I"}, {ymd(2026, 11, 20), "Directive (EU) 2023/2225 annex III"}},
	"double_declining_cn":  {{ymd(2007, 1, 1), "企业会计准则第4号—固定资产（2006）应用指南"}},
	"declining_balance_es": {{ymd(2015, 1, 1), "Ley 27/2014 artículo 12.1.b"}},
}

func rulesOn(kind string, d date) string {
	vs, ok := rules[kind]
	if !ok {
		return ""
	}
	name := ""
	for _, v := range vs {
		if !v.from.After(d) {
			name = v.name
		}
	}
	if name == "" {
		panic(problem{problem: "no_rules"})
	}
	return name
}

type labelled struct {
	label  string
	amount D
}

func grouped(ms []monthAmount, byYear bool, end int) []labelled {
	var out []labelled
	for _, m := range ms {
		label := fmt.Sprintf("%d-%02d", m.year, m.month)
		if byYear {
			y := m.year
			if m.month > end {
				y++
			}
			label = strconv.Itoa(y)
		}
		if len(out) > 0 && out[len(out)-1].label == label {
			out[len(out)-1].amount = add(out[len(out)-1].amount, m.amount)
		} else {
			out = append(out, labelled{label, m.amount})
		}
	}
	return out
}

func opDepreciate(params, v obj) obj {
	sc, mode := rounding(params, "rounding", "scale")
	cost := decOf(v, "cost")
	m := object(v, "method")
	var ms []monthAmount
	var rule string
	if p := run(func() obj {
		ms = months(cost, day(str(v, "start")), m, sc, mode)
		rule = rulesOn(str(m, "kind"), day(str(v, "start")))
		return nil
	}); p != nil {
		return p
	}
	byYear := str(params, "group") == "year"
	if byYear && !has(params, "fiscal_year_end_month") {
		return obj{"problem": "missing_field", "field": "fiscal_year_end_month"}
	}
	end := 0
	if byYear {
		end = integer(params, "fiscal_year_end_month")
	}
	rows := []any{}
	acc := zero
	for _, g := range grouped(ms, byYear, end) {
		acc = add(acc, g.amount)
		rows = append(rows, obj{
			"period": g.label, "depreciation": fixed(g.amount, sc, mode), "accumulated": fixed(acc, sc, mode),
			"book_value": fixed(sub(cost, acc), sc, mode),
		})
	}
	out := obj{"rows": rows, "total": fixed(acc, sc, mode)}
	if rule != "" {
		out["rules"] = []any{rule}
	}
	return out
}

func opCompare(params, v obj) obj {
	sc, mode := rounding(params, "rounding", "scale")
	if !has(params, "fiscal_year_end_month") {
		return obj{"problem": "missing_field", "field": "fiscal_year_end_month"}
	}
	end := integer(params, "fiscal_year_end_month")
	cost := decOf(v, "cost")
	var years []map[string]D
	ruleNames := []any{}
	for _, which := range []string{"book", "tax"} {
		m := object(v, which)
		if p := run(func() obj {
			y := map[string]D{}
			for _, g := range grouped(months(cost, day(str(v, "start")), m, sc, mode), true, end) {
				y[g.label] = g.amount
			}
			years = append(years, y)
			if r := rulesOn(str(m, "kind"), day(str(v, "start"))); r != "" && !slices.Contains(ruleNames, any(r)) {
				ruleNames = append(ruleNames, r)
			}
			return nil
		}); p != nil {
			if f, ok := p["field"].(string); ok {
				p["field"] = which + "." + f
			}
			return p
		}
	}
	var labels []string
	for _, y := range years {
		for l := range y {
			if !slices.Contains(labels, l) {
				labels = append(labels, l)
			}
		}
	}
	slices.Sort(labels)
	rows := []any{}
	temp := zero
	for _, l := range labels {
		b, t := years[0][l], years[1][l]
		if b == nil {
			b = zero
		}
		if t == nil {
			t = zero
		}
		temp = add(temp, sub(t, b))
		row := obj{
			"period": l, "book": fixed(b, sc, mode), "tax": fixed(t, sc, mode), "difference": fixed(sub(t, b), sc, mode),
			"temporary_difference": fixed(temp, sc, mode),
		}
		if has(v, "tax_rate") {
			row["deferred_tax"] = fixed(mul(temp, decOf(v, "tax_rate")), sc, mode)
		}
		rows = append(rows, row)
	}
	out := obj{"rows": rows}
	if len(ruleNames) > 0 {
		out["rules"] = ruleNames
	}
	return out
}

type movement struct {
	issue          bool
	quantity, cost D
}

type layer struct{ quantity, cost D }

func opInventory(params, v obj) obj {
	sc, mode := rounding(params, "rounding", "scale")
	method := str(params, "method")
	ucr := object(params, "unit_cost_rounding")
	unitCost := func(c, q D) D {
		u := div(c, q)
		if ucr != nil {
			s, m := integer(ucr, "scale"), str(ucr, "mode")
			return rnd(u, s, m)
		}
		return u
	}
	opening := object(v, "opening")
	oq, oc := optDec(opening, "quantity", "0"), optDec(opening, "cost", "0")
	if oq.Sign() < 0 {
		return obj{"problem": "nonpositive", "field": "opening.quantity"}
	}
	for _, x := range list(v, "movements") {
		if decOf(asObj(x), "quantity").Sign() <= 0 {
			return obj{"problem": "nonpositive", "field": "quantity"}
		}
	}
	var mv []movement
	for _, x := range list(v, "movements") {
		m := asObj(x)
		if str(m, "kind") == "receipt" && !has(m, "cost") {
			return obj{"problem": "missing_field", "field": "cost"}
		}
	}
	for _, x := range list(v, "movements") {
		m := asObj(x)
		mv = append(mv, movement{str(m, "kind") == "issue", decOf(m, "quantity"), optDec(m, "cost", "0")})
	}
	var layers []layer
	if oq.Sign() > 0 || !oc.IsZero() {
		layers = append(layers, layer{oq, oc})
	}
	var unit D
	if method == "periodic_average" {
		q, c := oq, oc
		for _, x := range mv {
			if !x.issue {
				q, c = add(q, x.quantity), add(c, x.cost)
			}
		}
		if q.Sign() > 0 {
			unit = unitCost(c, q)
		}
	}
	bq, bc := oq, oc
	var rows []obj
	iq, ic := zero, zero
	for i, x := range mv {
		q, c := x.quantity, x.cost
		if !x.issue {
			bq, bc = add(bq, q), add(bc, c)
			layers = append(layers, layer{q, c})
			if method == "moving_average" {
				unit = unitCost(bc, bq)
			}
			rows = append(rows, obj{"quantity": trim(q), "cost": text(c), "balance_quantity": trim(bq), "balance_cost": fixed(bc, sc, mode)})
			continue
		}
		if cmp(bq, q) < 0 {
			return obj{"problem": "insufficient_quantity", "movement": i}
		}
		var cost D
		if method == "fifo" {
			cost = zero
			left := q
			for left.Sign() > 0 && len(layers) > 0 {
				l := layers[0]
				if cmp(left, l.quantity) >= 0 {
					cost = add(cost, l.cost)
					left = sub(left, l.quantity)
					layers = layers[1:]
					continue
				}
				part := rnd(mul(left, unitCost(l.cost, l.quantity)), sc, mode)
				cost = add(cost, part)
				layers[0] = layer{sub(l.quantity, left), sub(l.cost, part)}
				left = zero
			}
		} else {
			if unit == nil && bq.Sign() > 0 {
				unit = unitCost(bc, bq)
			}
			cost = rnd(mul(q, unit), sc, mode)
			if method == "moving_average" && cmp(q, bq) == 0 {
				cost = bc
			}
		}
		bq, bc = sub(bq, q), sub(bc, cost)
		iq, ic = add(iq, q), add(ic, cost)
		rows = append(rows, obj{"quantity": trim(q), "cost": fixed(cost, sc, mode), "balance_quantity": trim(bq), "balance_cost": fixed(bc, sc, mode)})
	}
	if method == "periodic_average" && bq.IsZero() && !bc.IsZero() {
		for i := len(mv) - 1; i >= 0; i-- {
			if mv[i].issue {
				rows[i]["cost"] = fixed(add(dec(asStr(rows[i]["cost"])), bc), sc, mode)
				rows[i]["balance_cost"] = fixed(zero, sc, mode)
				ic = add(ic, bc)
				bc = zero
				break
			}
		}
	}
	all := []any{}
	for _, r := range rows {
		all = append(all, r)
	}
	out := obj{
		"movements": all, "issued_quantity": trim(iq), "issued_cost": fixed(ic, sc, mode), "closing_quantity": trim(bq),
		"closing_cost": fixed(bc, sc, mode),
	}
	if unit != nil {
		out["unit_cost"] = trim(unit)
	}
	return out
}

func opLease(params, v obj) obj {
	sc, mode := rounding(params, "rounding", "scale")
	for _, k := range []string{"frequency", "timing", "rate_basis"} {
		if !has(v, k) {
			return obj{"problem": "missing_field", "field": k}
		}
	}
	standard := str(params, "standard")
	op := standard == "asc842_operating"
	if !op && !has(v, "rou_periods") {
		return obj{"problem": "missing_field", "field": "rou_periods"}
	}
	var pays []D
	for _, p := range list(v, "payments") {
		pays = append(pays, dec(asStr(p)))
	}
	n := len(pays)
	if n == 1 {
		n = 1
		if has(v, "periods") {
			n = integer(v, "periods")
		}
		pays = slices.Repeat(pays, n)
	}
	freq := str(v, "frequency")
	m := num(int64(ppy[freq]))
	annual := decOf(v, "rate")
	i := div(annual, m)
	if str(v, "rate_basis") == "effective" {
		i = sub(power(add(one, annual), div(one, m)), one)
	}
	if add(one, i).Sign() <= 0 {
		return obj{"problem": "out_of_range", "field": "rate"}
	}
	adv := str(v, "timing") == "advance"
	ex := map[string]D{}
	for _, k := range []string{"prepaid", "initial_direct_costs", "restoration_costs", "incentives"} {
		ex[k] = optDec(v, k, "0")
	}
	v1 := div(one, add(one, i))
	pv, factor := zero, v1
	if adv {
		factor = one
	}
	for _, p := range pays {
		pv = add(pv, mul(p, factor))
		factor = mul(factor, v1)
	}
	liab := rnd(pv, sc, mode)
	rou := sub(add(add(add(liab, ex["prepaid"]), ex["initial_direct_costs"]), ex["restoration_costs"]), ex["incentives"])
	out := obj{"liability": text(liab), "right_of_use": text(rou)}
	rp := 0
	rowsN := n
	if !op {
		rp = integer(v, "rou_periods")
		rowsN = max(n, rp)
	}
	total := zero
	for _, p := range pays {
		total = add(total, p)
	}
	total = sub(add(add(total, ex["initial_direct_costs"]), ex["prepaid"]), ex["incentives"])
	cost := rnd(div(total, num(int64(n))), sc, mode)
	dep := zero
	if !op {
		dep = rnd(div(rou, num(int64(rp))), sc, mode)
	}
	costSoFar, depSoFar := zero, zero
	start := day(str(v, "commencement"))
	rows := []any{}
	for k := range rowsN {
		p := zero
		if k < n {
			p = pays[k]
		}
		base := liab
		if adv {
			base = sub(liab, p)
		}
		var it D
		switch {
		case k >= n:
			it = zero
		case k == n-1:
			it = sub(p, liab)
			if adv {
				it = neg(base)
			}
		default:
			it = rnd(mul(base, i), sc, mode)
		}
		liab = sub(add(liab, it), p)
		row := obj{"period": k + 1, "date": iso(step(start, freq, k)), "payment": fixed(p, sc, mode), "interest": fixed(it, sc, mode)}
		var c, d D
		switch {
		case op:
			c = cost
			if k == n-1 {
				c = sub(total, costSoFar)
			}
			costSoFar = add(costSoFar, c)
			d = sub(c, it)
		case k < rp:
			d = dep
			if k == rp-1 {
				d = sub(rou, depSoFar)
			}
		default:
			d = zero
		}
		depSoFar = add(depSoFar, d)
		row["liability"] = fixed(liab, sc, mode)
		row["depreciation"] = fixed(d, sc, mode)
		row["right_of_use"] = fixed(sub(rou, depSoFar), sc, mode)
		if op {
			row["lease_cost"] = fixed(c, sc, mode)
		}
		rows = append(rows, row)
	}
	out["rows"] = rows
	return out
}
