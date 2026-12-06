// Command make writes tests/cases/*.json into the directory it is given (go run ./tests/make tests): each case's
// expected result comes from this reference implementation of contract/openapi.yaml, written from the contract's
// words in cockroachdb/apd v3.2.3 decimals and never calling the Gear's code (launchpad docs/platform/gears.md
// section 2.4); a case that reproduces a published example asserts the published figures under check, so the
// reference itself is checked against them.
package main

import (
	"bytes"
	"embed"
	"encoding/json"
	"fmt"
	"os"
	"path"
	"strconv"
	"strings"

	"github.com/ZhijieGears/finmath/internal/casejson"
)

//go:embed inputs/*.json
var inputs embed.FS

var ops = map[string]func(params, value obj) obj{
	"yearFractions":             opYearFraction,
	"buildSchedules":            opSchedule,
	"solveTimeValues":           opTimeValue,
	"accrueInterest":            opAccrue,
	"internalRates":             opInternal,
	"annualPercentageRates":     opAPR,
	"convertRates":              opConvert,
	"amortiseEffectiveInterest": opEIR,
	"depreciate":                opDepreciate,
	"compareDepreciation":       opCompare,
	"costInventory":             opInventory,
	"measureLeases":             opLease,
}

type input struct {
	Operation string `json:"operation"`
	Note      string `json:"note"`
	Cases     []struct {
		Note   string         `json:"note"`
		Source string         `json:"source"`
		Params obj            `json:"params"`
		Value  obj            `json:"value"`
		Check  map[string]any `json:"check"`
	} `json:"cases"`
}

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: go run ./tests/make <directory>")
		os.Exit(2)
	}
	if err := write(os.Args[1]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func write(dir string) (err error) {
	files, err := inputs.ReadDir("inputs")
	if err != nil {
		return err
	}
	root, err := os.OpenRoot(dir)
	if err != nil {
		return err
	}
	defer func() {
		if e := root.Close(); err == nil {
			err = e
		}
	}()
	if err := root.MkdirAll("cases", 0o750); err != nil {
		return err
	}
	for _, f := range files {
		b, err := inputs.ReadFile("inputs/" + f.Name())
		if err != nil {
			return err
		}
		var in input
		if err := casejson.Decode(b, &in); err != nil {
			return fmt.Errorf("%s: %w", f.Name(), err)
		}
		op, ok := ops[in.Operation]
		if !ok {
			return fmt.Errorf("%s: no reference for %s", f.Name(), in.Operation)
		}
		var cases []any
		for _, c := range in.Cases {
			res := op(c.Params, c.Value)
			if err := checkPublished(res, c.Check); err != nil {
				return fmt.Errorf("%s %s: %w", in.Operation, c.Note, err)
			}
			if c.Source != "reference" && !strings.HasPrefix(c.Source, "https://") {
				return fmt.Errorf("%s %s: source %q is neither reference nor an https URL", in.Operation, c.Note, c.Source)
			}
			out := obj{"params": c.Params, "value": c.Value, "source": c.Source}
			for k, v := range res {
				out[k] = v
			}
			if c.Note != "" {
				out["note"] = c.Note
			}
			cases = append(cases, out)
		}
		var buf bytes.Buffer
		enc := json.NewEncoder(&buf)
		enc.SetEscapeHTML(false)
		enc.SetIndent("", " ")
		if err := enc.Encode(obj{"operation": in.Operation, "note": in.Note, "cases": cases}); err != nil {
			return err
		}
		if err := root.WriteFile(path.Join("cases", f.Name()), buf.Bytes(), 0o600); err != nil {
			return err
		}
	}
	return nil
}

// checkPublished compares the figures a published example gives (launchpad docs/platform/gears.md section 2.4; path
// → value, the path through objects and list indexes separated by dots) with the reference's result.
func checkPublished(res obj, published map[string]any) error {
	for path, want := range published {
		var got any = res
		for _, k := range strings.Split(path, ".") {
			switch x := got.(type) {
			case obj:
				got = x[k]
			case []any:
				i, err := strconv.Atoi(k)
				if err != nil || i >= len(x) {
					return fmt.Errorf("%s: no element %s", path, k)
				}
				got = x[i]
			default:
				return fmt.Errorf("%s: nothing at %s", path, k)
			}
		}
		if !casejson.Matches(obj{"figure": got}, obj{"figure": want}, nil, nil) {
			return fmt.Errorf("%s = %v, the published figure is %v", path, got, want)
		}
	}
	return nil
}
