// Command vectors writes tests/sources/go-finance-depreciate.json: what alpeb/go-finance, the reference of the parts
// 直线法与工作量法 and 加速折旧, gives for the cases of tests/cases/depreciate.json that have a result (not a
// problem) and that it can compute (launchpad docs/platform/gears.md section 2.4); the root package's
// TestReferencesAgree compares them with the cases. Run it from bench/.
package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"

	"github.com/ZhijieGears/finmath/bench/compare"
	"github.com/ZhijieGears/finmath/bench/kit"
)

const (
	file      = "go-finance-depreciate.json"
	candidate = "alpeb/go-finance"
	reference = "alpeb/go-finance v0.0.0-20261001223842-f58acb7292b7"
)

var parts = []string{"直线法与工作量法", "加速折旧"}

type vector struct {
	Note   any `json:"note"`
	Output any `json:"output"`
}

type vectors struct {
	Reference string   `json:"reference"`
	Cases     string   `json:"cases"`
	Vectors   []vector `json:"vectors"`
}

func main() {
	b, err := Make("..")
	if err == nil {
		err = os.WriteFile(filepath.Join("..", "tests", "sources", file), b, 0o644)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

// Make runs the candidate on the parts' cases of the repository at root and returns the vector file.
func Make(root string) ([]byte, error) {
	ps, err := compare.Find(parts)
	if err != nil {
		return nil, err
	}
	out := vectors{Reference: reference, Cases: "depreciate.json", Vectors: []vector{}}
	for _, p := range ps {
		cs, err := p.Cases(root)
		if err != nil {
			return nil, err
		}
		i := slices.IndexFunc(p.Candidates, func(c compare.Candidate) bool { return c.Name == candidate })
		if i < 0 {
			return nil, fmt.Errorf("no candidate %s in %s", candidate, p.Name)
		}
		c := p.Candidates[i]
		for _, k := range cs {
			if k["problem"] != nil {
				continue
			}
			got, err := json.Marshal(c.Run(c.Input(k)))
			if err != nil {
				return nil, err
			}
			if strings.Contains(string(got), `"`+kit.Unsupported+`"`) {
				continue
			}
			out.Vectors = append(out.Vectors, vector{Note: k["note"], Output: json.RawMessage(got)})
		}
	}
	var b bytes.Buffer
	e := json.NewEncoder(&b)
	e.SetEscapeHTML(false)
	e.SetIndent("", " ")
	if err := e.Encode(out); err != nil {
		return nil, err
	}
	return b.Bytes(), nil
}
