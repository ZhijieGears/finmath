package kit

import (
	"encoding/json"
	"fmt"
	"math/big"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"

	"github.com/ZhijieGears/devkit/go/bench"
	"github.com/shopspring/decimal"
)

const Unsupported = "unsupported"

func Obj(v any) map[string]any {
	m, _ := v.(map[string]any)
	return m
}

func List(v any) []any {
	l, _ := v.([]any)
	return l
}

func Str(v any) string {
	s, _ := v.(string)
	return s
}

func Value(c map[string]any) map[string]any { return Obj(c["value"]) }

func Params(c map[string]any) map[string]any { return Obj(c["params"]) }

func Num(v any) int {
	f, _ := v.(float64)
	return int(f)
}

func Dec(v any) decimal.Decimal {
	d, err := decimal.NewFromString(Str(v))
	if err != nil {
		panic(err)
	}
	return d
}

func OptDec(m map[string]any, k string) decimal.Decimal {
	if _, ok := m[k]; !ok {
		return decimal.Zero
	}
	return Dec(m[k])
}

func Date(v any) time.Time {
	t, err := time.Parse(time.DateOnly, Str(v))
	if err != nil {
		panic(err)
	}
	return t
}

type Rounding struct {
	places int
	mode   string
}

func ScaleOf(c map[string]any) Rounding {
	r := Obj(Params(c)["rounding"])
	return Rounding{Num(r["scale"]), Str(r["mode"])}
}

func PlacesOf(c map[string]any) Rounding {
	r := Obj(Params(c)["rate_rounding"])
	return Rounding{Num(r["places"]), Str(r["mode"])}
}

func (r Rounding) Fixed(d decimal.Decimal) string {
	p := int32(r.places)
	var out decimal.Decimal
	switch r.mode {
	case "half_up":
		out = d.Round(p)
	case "half_even":
		out = d.RoundBank(p)
	case "up":
		out = d.RoundUp(p)
	case "down":
		out = d.RoundDown(p)
	case "ceiling":
		out = d.RoundCeil(p)
	case "floor":
		out = d.RoundFloor(p)
	default:
		return Unsupported
	}
	s := out.StringFixed(p)
	if strings.HasPrefix(s, "-") && strings.Trim(s, "-0.") == "" {
		return s[1:]
	}
	return s
}

func (r Rounding) Float(f float64) string {
	return r.Fixed(decimal.NewFromFloat(f))
}

func Ratio(n, d int64) string {
	if n == 0 {
		return "0"
	}
	q := new(big.Rat).SetFrac64(n, d)
	f := new(big.Float).SetPrec(256).SetRat(q)
	s := f.Text('e', 33)
	m, e, _ := strings.Cut(s, "e")
	exp, _ := strconv.Atoi(e)
	digits := strings.Replace(m, ".", "", 1)
	if exp >= 0 {
		return strings.TrimRight(strings.TrimRight(digits[:exp+1]+"."+digits[exp+1:], "0"), ".")
	}
	return strings.TrimRight("0."+strings.Repeat("0", -exp-1)+digits, "0")
}

func Problem(p string) map[string]any { return map[string]any{"problem": p} }

func AsJSON(v any) map[string]any {
	b, err := json.Marshal(v)
	if err != nil {
		return nil
	}
	var m map[string]any
	if json.Unmarshal(b, &m) != nil {
		return nil
	}
	return m
}

func Cases(root, file string) ([]map[string]any, error) {
	b, err := os.ReadFile(filepath.Join(root, "tests", "cases", file))
	if err != nil {
		return nil, err
	}
	var f struct {
		Cases []map[string]any `json:"cases"`
	}
	if err := json.Unmarshal(b, &f); err != nil {
		return nil, fmt.Errorf("%s: %w", file, err)
	}
	return f.Cases, nil
}

func Footprint(runs map[string]func(map[string]any) any) {
	type job struct {
		run func(map[string]any) any
		c   map[string]any
	}
	bench.Footprint(func() []job {
		var all []job
		for f, run := range runs {
			cs, err := Cases("..", f)
			if err != nil {
				panic(err)
			}
			for _, c := range cs {
				all = append(all, job{run, c})
			}
		}
		return all
	}, func(j job) { j.run(j.c) })
}
