package cases

import (
	"fmt"
	"os"
	"path/filepath"

	"github.com/ZhijieGears/finmath/internal/casejson"
)

type Source struct {
	File     string
	Select   func(c map[string]any) bool
	Generate func() []map[string]any
}

func value(c map[string]any) map[string]any { m, _ := c["value"].(map[string]any); return m }

func rateCount(c map[string]any) int { r, _ := value(c)["rates"].([]any); return len(r) }

func method(c map[string]any) string { s, _ := value(c)["method"].(string); return s }

func depreciation(c map[string]any) string {
	m, _ := value(c)["method"].(map[string]any)
	s, _ := m["kind"].(string)
	return s
}

func inventory(c map[string]any) string {
	p, _ := c["params"].(map[string]any)
	s, _ := p["method"].(string)
	return s
}

func straight(c map[string]any) bool {
	k := depreciation(c)
	return k == "straight_line" || k == "units_of_production"
}

var Sources = map[string]Source{
	"等额本息": {File: "build-schedules.json", Select: func(c map[string]any) bool { return method(c) == "annuity" && rateCount(c) == 1 }},
	"等额本金、先息后本与到期一次还本": {File: "build-schedules.json", Select: func(c map[string]any) bool { return method(c) != "annuity" && rateCount(c) == 1 }},
	"浮动利率":       {File: "build-schedules.json", Select: func(c map[string]any) bool { return rateCount(c) > 1 }},
	"复利与货币时间价值":  {File: "solve-time-values.json"},
	"罚息与计息":      {File: "accrue-interest.json"},
	"计息天数":       {File: "year-fractions.json"},
	"IRR 与 XIRR": {File: "internal-rates.json"},
	"APR 与年化利率":  {File: "annual-percentage-rates.json"},
	"利率换算":       {File: "convert-rates.json"},
	"直线法与工作量法":   {File: "depreciate.json", Select: straight},
	"加速折旧":       {File: "depreciate.json", Select: func(c map[string]any) bool { return !straight(c) }},
	"税会差异":       {File: "compare-depreciation.json"},
	"先进先出":       {File: "cost-inventory.json", Select: func(c map[string]any) bool { return inventory(c) == "fifo" }},
	"加权平均":       {File: "cost-inventory.json", Select: func(c map[string]any) bool { return inventory(c) != "fifo" }},
	"实际利率法摊余成本":  {File: "amortise-effective-interest.json"},
	"租赁计量":       {File: "measure-leases.json"},
}

func Of(part string) (Source, error) {
	s, ok := Sources[part]
	if !ok {
		return Source{}, fmt.Errorf("no case source for part %q in bench/cases", part)
	}
	return s, nil
}

// Read gives the part's cases and the case file's echo fields, which are not compared.
func (s Source) Read(part, root string) ([]map[string]any, []string, error) {
	var out []map[string]any
	var echo []string
	if s.File != "" {
		b, err := os.ReadFile(filepath.Join(root, "tests", "cases", s.File))
		if err != nil {
			return nil, nil, err
		}
		var f struct {
			Echo  []string         `json:"echo"`
			Cases []map[string]any `json:"cases"`
		}
		if err := casejson.Decode(b, &f); err != nil {
			return nil, nil, fmt.Errorf("%s: %w", s.File, err)
		}
		echo = f.Echo
		for _, c := range f.Cases {
			if s.Select == nil || s.Select(c) {
				out = append(out, c)
			}
		}
	}
	if s.Generate != nil {
		out = append(out, s.Generate()...)
	}
	if len(out) == 0 {
		return nil, nil, fmt.Errorf("%s: no cases selected from the file %q and none generated", part, s.File)
	}
	return out, echo, nil
}
