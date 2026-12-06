package main

import (
	"encoding/json"
	"strconv"
)

type obj = map[string]any

func has(m obj, k string) bool { _, ok := m[k]; return ok }

func str(m obj, k string) string { s, _ := m[k].(string); return s }

func object(m obj, k string) obj { o, _ := m[k].(obj); return o }

func list(m obj, k string) []any { l, _ := m[k].([]any); return l }

func integer(m obj, k string) int {
	n, ok := m[k].(json.Number)
	if !ok {
		panic("not a number: " + k)
	}
	i, err := strconv.Atoi(string(n))
	if err != nil {
		panic(err)
	}
	return i
}

func decOf(m obj, k string) D { return dec(str(m, k)) }

func optDec(m obj, k, def string) D {
	if has(m, k) {
		return decOf(m, k)
	}
	return dec(def)
}

// rounding is the request's Rounding (scale, mode) or RateRounding (places, mode).
func rounding(p obj, k, places string) (int, string) {
	r := object(p, k)
	return integer(r, places), str(r, "mode")
}

// run calls a reference function, turning the problems it stops with into the contract's result.
func run(f func() obj) (out obj) {
	defer func() {
		switch e := recover().(type) {
		case nil:
		case missing:
			out = obj{"problem": "missing_field", "field": e.field}
		case problem:
			out = obj{"problem": e.problem}
			if e.field != "" {
				out["field"] = e.field
			}
		default:
			panic(e)
		}
	}()
	return f()
}
