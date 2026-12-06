package finmath

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"io/fs"
	"log/slog"
	"maps"
	"math"
	"math/big"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"sync"
	"testing"

	gearkit "github.com/ZhijieGears/gearkit/go"
	"github.com/ZhijieGears/gearkit/go/datapack"
	"go.yaml.in/yaml/v4"

	"github.com/ZhijieGears/finmath/internal/casejson"
)

func dataDir(t *testing.T) string {
	t.Helper()
	dir := t.TempDir()
	if err := datapack.Install(dir, Manifest); err != nil {
		t.Fatal(err)
	}
	return dir
}

func serverWith(t *testing.T, dir string, c gearkit.Config) *httptest.Server {
	t.Helper()
	h, err := Open(dir, c)
	if err != nil {
		t.Fatal(err)
	}
	s := httptest.NewServer(gearkit.Mux(gearkit.Gear{Name: "finmath", Version: "test", Manifest: Manifest, Handler: h},
		false, slog.New(slog.NewJSONHandler(io.Discard, nil))))
	t.Cleanup(s.Close)
	return s
}

func paths(t *testing.T) map[string]string {
	t.Helper()
	b, err := os.ReadFile(filepath.Join("contract", "openapi.yaml"))
	if err != nil {
		t.Fatal(err)
	}
	out := map[string]string{}
	path := ""
	for _, line := range strings.Split(string(b), "\n") {
		if strings.HasPrefix(line, "  /") && strings.HasSuffix(line, ":") {
			path = strings.TrimSuffix(strings.TrimSpace(line), ":")
		} else if id, ok := strings.CutPrefix(strings.TrimSpace(line), "operationId: "); ok {
			out[id] = path
		}
	}
	return out
}

var batch = map[string]struct {
	field string
	item  []string
}{
	"yearFractions":             {"values", []string{"value"}},
	"buildSchedules":            {"values", []string{"value"}},
	"solveTimeValues":           {"values", []string{"value"}},
	"accrueInterest":            {"values", []string{"value"}},
	"internalRates":             {"values", []string{"value"}},
	"annualPercentageRates":     {"values", []string{"value"}},
	"convertRates":              {"values", []string{"value"}},
	"depreciate":                {"values", []string{"value"}},
	"compareDepreciation":       {"values", []string{"value"}},
	"costInventory":             {"values", []string{"value"}},
	"amortiseEffectiveInterest": {"values", []string{"value"}},
	"measureLeases":             {"values", []string{"value"}},
}

func item(c map[string]any, keys []string) any {
	if len(keys) == 1 && !strings.Contains(keys[0], ":") {
		return c[keys[0]]
	}
	m := map[string]any{}
	for _, k := range keys {
		from, to, ok := strings.Cut(k, ":")
		if !ok {
			to = from
		}
		m[to] = c[from]
	}
	return m
}

func TestItemTakesTheBatchFields(t *testing.T) {
	c := map[string]any{"a": 1.0, "a_text": "x", "b": true, "params": map[string]any{}}
	for _, k := range []struct {
		keys []string
		want any
	}{
		{[]string{"a"}, 1.0},
		{[]string{"a_text:a"}, map[string]any{"a": "x"}},
		{[]string{"a_text:a", "b"}, map[string]any{"a": "x", "b": true}},
	} {
		if got := item(c, k.keys); !reflect.DeepEqual(got, k.want) {
			t.Errorf("item(%v) = %v, want %v", k.keys, got, k.want)
		}
	}
}

func TestCaseFilesKeepNumberText(t *testing.T) {
	path := filepath.Join(t.TempDir(), "op.json")
	if err := os.WriteFile(path, []byte(`{"operation": "op", "cases": [{"a": 1.10, "b": "1.10"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	f := readCases(t, path)
	if want := []map[string]any{{"a": json.Number("1.10"), "b": "1.10"}}; f.Operation != "op" || !reflect.DeepEqual(f.Cases, want) {
		t.Errorf("got %#v", f)
	}
}

var notCompared = []string{"request", "params", "note", "source"}

func results(c map[string]any, keys, echo []string) map[string]any {
	r := map[string]any{}
	for k, v := range c {
		if !slices.Contains(notCompared, k) && !slices.Contains(echo, k) && !slices.ContainsFunc(keys, func(key string) bool { return strings.Split(key, ":")[0] == k }) {
			r[k] = v
		}
	}
	return r
}

func withoutEcho(got map[string]any, echo []string) map[string]any {
	r := maps.Clone(got)
	for _, k := range echo {
		delete(r, k)
	}
	return r
}

type caseFile struct {
	Operation string           `json:"operation"`
	Echo      []string         `json:"echo"`
	Cases     []map[string]any `json:"cases"`
}

func readCases(t *testing.T, path string) caseFile {
	t.Helper()
	raw, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var f caseFile
	if err := casejson.Decode(raw, &f); err != nil {
		t.Fatalf("%s: %v", path, err)
	}
	return f
}

func post(url string, body any) (int, string, []byte, error) {
	b, _ := json.Marshal(body)
	resp, err := http.Post(url, "application/json", bytes.NewReader(b))
	if err != nil {
		return 0, "", nil, err
	}
	defer func() { _ = resp.Body.Close() }()
	out, err := io.ReadAll(resp.Body)
	return resp.StatusCode, resp.Header.Get("Content-Type"), out, err
}

func TestManifestListsEveryOperation(t *testing.T) {
	if !strings.Contains(string(Manifest), "name: finmath\n") {
		t.Fatalf("manifest: %s", Manifest)
	}
	for op := range paths(t) {
		if !strings.Contains(string(Manifest), "  "+op+":") {
			t.Errorf("gear.yaml does not list %s", op)
		}
	}
}

func TestServes(t *testing.T) {
	dir := dataDir(t)
	if len(paths(t)) == 0 {
		if _, err := Open(dir, gearkit.Config{}); err == nil {
			t.Fatal("the Gear starts without any operation in its contract")
		}
		return
	}
	s := serverWith(t, dir, gearkit.Config{})
	resp, err := http.Get(s.URL + "/manifest")
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = resp.Body.Close() }()
	if b, _ := io.ReadAll(resp.Body); !bytes.Equal(b, Manifest) {
		t.Errorf("manifest: %s", b)
	}
	code, _, body, err := post(s.URL+"/nope", map[string]any{})
	if err != nil || code != http.StatusNotFound || !strings.Contains(string(body), gearkit.CodeNotFound) {
		t.Errorf("unknown path: %d %s %v", code, body, err)
	}
}

func caseFiles(t *testing.T) (map[string]string, []string) {
	t.Helper()
	paths := paths(t)
	files, _ := filepath.Glob(filepath.Join("tests", "cases", "*.json"))
	if len(files) != len(paths) {
		t.Fatalf("%d case files for %d operations", len(files), len(paths))
	}
	return paths, files
}

// Every case runs with every unit loaded at start-up, the default (launchpad docs/platform/performance.md section 2).
func TestCasesOverHTTP(t *testing.T) {
	paths, files := caseFiles(t)
	if len(files) == 0 {
		return
	}
	s := serverWith(t, dataDir(t), gearkit.Config{})
	for _, path := range files {
		for _, p := range caseProblems(s, paths, readCases(t, path), limits(t, paths)) {
			t.Error(p)
		}
	}
}

// unitCase names, for every load unit New registers, one case that uses it: the file in tests/cases and the case's
// note (launchpad docs/platform/performance.md section 2: one case per unit).
var unitCase = map[string]struct{ file, note string }{}

// In the lazy mode each unit loads on its first use, and several requests using it first at once are safe
// (launchpad docs/platform/performance.md section 2); gearcheck -race runs this under the race detector in CI.
func TestLazyUnitsLoadOnFirstUse(t *testing.T) {
	paths, _ := caseFiles(t)
	dir := dataDir(t)
	lazy := gearkit.LoadModes()["lazy"]
	_, units, err := New(dir, lazy)
	if len(paths) == 0 {
		return
	}
	if err != nil {
		t.Fatal(err)
	}
	for _, u := range units.Names() {
		if _, ok := unitCase[u]; !ok {
			t.Errorf("load unit %s has no case in unitCase", u)
		}
	}
	for u, c := range unitCase {
		if !slices.Contains(units.Names(), u) {
			t.Errorf("unitCase names %s, which is not a load unit", u)
			continue
		}
		f := readCases(t, filepath.Join("tests", "cases", c.file))
		f.Cases = slices.DeleteFunc(f.Cases, func(k map[string]any) bool { return k["note"] != c.note })
		if len(f.Cases) == 0 {
			t.Errorf("unit %s: no case noted %q in %s", u, c.note, c.file)
			continue
		}
		lim := limits(t, paths)
		t.Run(u, func(t *testing.T) {
			for _, p := range caseProblems(serverWith(t, dir, lazy), paths, f, lim) {
				t.Error(p)
			}
			s := serverWith(t, dir, lazy)
			var wg sync.WaitGroup
			problems := make([][]string, 8)
			for i := range problems {
				wg.Go(func() { problems[i] = caseProblems(s, paths, f, lim) })
			}
			wg.Wait()
			for _, p := range slices.Concat(problems...) {
				t.Error("concurrent first use: " + p)
			}
		})
	}
}

func limits(t *testing.T, paths map[string]string) map[string]int {
	t.Helper()
	out := map[string]int{}
	for op, path := range paths {
		if in := batch[op]; in.field != "" {
			out[op] = maxItems(t, path, in.field)
		}
	}
	return out
}

func caseProblems(s *httptest.Server, paths map[string]string, f caseFile, limits map[string]int) []string {
	in, ok := batch[f.Operation]
	if !ok {
		return []string{fmt.Sprintf("no batch field for %s", f.Operation)}
	}
	if in.field == "" {
		var out []string
		for _, c := range f.Cases {
			code, _, body, err := post(s.URL+paths[f.Operation], c["request"])
			var got map[string]any
			if err != nil || code != http.StatusOK || casejson.Decode(body, &got) != nil {
				out = append(out, fmt.Sprintf("%s: status %d %s %v", f.Operation, code, body, err))
				continue
			}
			if want := results(c, nil, f.Echo); !casejson.Same(withoutEcho(got, f.Echo), want) {
				out = append(out, fmt.Sprintf("%s %v:\n got  %v\n want %v", f.Operation, c["note"], got, want))
			}
		}
		return out
	}
	batches := map[string][]map[string]any{}
	var order []string
	for _, c := range f.Cases {
		key, _ := json.Marshal(c["params"])
		if _, ok := batches[string(key)]; !ok {
			order = append(order, string(key))
		}
		batches[string(key)] = append(batches[string(key)], c)
	}
	var out []string
	for _, key := range order {
		for cases := range slices.Chunk(batches[key], limits[f.Operation]) {
			out = append(out, batchProblems(s, paths[f.Operation], f, key, in.field, in.item, cases)...)
		}
	}
	return out
}

func batchProblems(s *httptest.Server, path string, f caseFile, key, field string, keys []string, cases []map[string]any) []string {
	req := map[string]any{}
	if p, ok := cases[0]["params"].(map[string]any); ok {
		maps.Copy(req, p)
	}
	items := []any{}
	for _, c := range cases {
		items = append(items, item(c, keys))
	}
	req[field] = items
	code, _, body, err := post(s.URL+path, req)
	if err != nil || code != http.StatusOK {
		return []string{fmt.Sprintf("%s: status %d %s %v", f.Operation, code, body, err)}
	}
	var got struct{ Results []map[string]any }
	if err := casejson.Decode(body, &got); err != nil {
		return []string{fmt.Sprintf("%s: %v", f.Operation, err)}
	}
	if len(got.Results) != len(cases) {
		return []string{fmt.Sprintf("%s %s: %d results for %d cases", f.Operation, key, len(got.Results), len(cases))}
	}
	var out []string
	for i, c := range cases {
		if want := results(c, keys, f.Echo); !casejson.Same(withoutEcho(got.Results[i], f.Echo), want) {
			out = append(out, fmt.Sprintf("%s %v %v %v:\n got  %v\n want %v", f.Operation, c["note"], item(c, keys), c["params"], got.Results[i], want))
		}
	}
	return out
}

// Each case says where its expected values come from (launchpad docs/platform/gears.md section 2.4): source is an
// https URL of the outside source, or reference when the reference implementation in tests/make or the vectors
// in tests/sources gave them. Fields the implementation echoes are listed in the file's echo and not compared.
func TestCaseSources(t *testing.T) {
	_, files := caseFiles(t)
	_, errMake := os.Stat(filepath.Join("tests", "make"))
	_, errSources := os.Stat(filepath.Join("tests", "sources"))
	for _, path := range files {
		f := readCases(t, path)
		for i, c := range f.Cases {
			switch src, _ := c["source"].(string); {
			case strings.HasPrefix(src, "https://"):
			case src == "reference" && (errMake == nil || errSources == nil):
			case src == "reference":
				t.Errorf("%s case %d (%v): source reference, but there is no tests/make or tests/sources", path, i, c["note"])
			default:
				t.Errorf("%s case %d (%v): source %q is neither an https URL nor reference", path, i, c["note"], c["source"])
			}
		}
	}
}

// A generator in tests/make writes the case files it makes into the directory it is given, under the names they
// have in tests/; they must equal the committed ones. It never calls the implementation under test (launchpad
// docs/platform/gears.md section 2.4), which would write the implementation's output back as expected values.
func TestGeneratedCasesAreCurrent(t *testing.T) {
	if _, err := os.Stat(filepath.Join("tests", "make")); os.IsNotExist(err) {
		return
	}
	deps, err := exec.Command("go", "list", "-deps", "-test=false", "./tests/make").Output()
	if err != nil {
		t.Fatalf("go list ./tests/make: %v", err)
	}
	const module = "github.com/ZhijieGears/finmath"
	for _, d := range strings.Fields(string(deps)) {
		if d == module || (strings.HasPrefix(d, module+"/") && !strings.HasPrefix(d, module+"/tests/make") && d != module+"/internal/casejson") {
			t.Errorf("tests/make imports %s: generators do not call the implementation under test", d)
		}
	}
	out := t.TempDir()
	if b, err := exec.Command("go", "run", "./tests/make", out).CombinedOutput(); err != nil {
		t.Fatalf("go run ./tests/make: %v\n%s", err, b)
	}
	made := 0
	err = filepath.WalkDir(out, func(path string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		rel, _ := filepath.Rel(out, path)
		made++
		want, err := os.ReadFile(filepath.Join("tests", rel))
		got, _ := os.ReadFile(path)
		if err != nil || !bytes.Equal(got, want) {
			t.Errorf("tests/%s differs from what tests/make writes (%v): run go run ./tests/make tests and commit", rel, err)
		}
		return nil
	})
	if err != nil || made == 0 {
		t.Errorf("tests/make wrote no files: %v", err)
	}
}

func maxItems(t *testing.T, path, field string) int {
	t.Helper()
	b, err := os.ReadFile(filepath.Join("contract", "openapi.yaml"))
	if err != nil {
		t.Fatal(err)
	}
	var doc map[string]any
	if err := yaml.Unmarshal(b, &doc); err != nil {
		t.Fatal(err)
	}
	at := func(v any, keys ...string) any {
		for _, k := range keys {
			m, _ := v.(map[string]any)
			v = m[k]
			if r, _ := v.(map[string]any); r != nil {
				if ref, ok := r["$ref"].(string); ok {
					v = doc
					for _, part := range strings.Split(strings.TrimPrefix(ref, "#/"), "/") {
						m, _ := v.(map[string]any)
						v = m[part]
					}
				}
			}
		}
		return v
	}
	n, ok := at(doc, "paths", path, "post", "requestBody", "content", "application/json", "schema", "properties", field, "maxItems").(int)
	if !ok {
		return math.MaxInt
	}
	return n
}

var rejected = []struct {
	name, path string
	body       any
}{
	{"empty batch", "/day-count/year-fractions", map[string]any{"convention": "act_360", "values": []any{}}},
	{"unknown convention", "/day-count/year-fractions", map[string]any{"convention": "act_999", "values": []any{map[string]any{"start": "2026-01-01", "end": "2026-02-01"}}}},
	{"no rounding", "/loans/schedules", map[string]any{"values": []any{map[string]any{"principal": "1", "start": "2026-01-01", "method": "annuity", "rates": []any{map[string]any{"from": "2026-01-01", "rate": "0.1"}}, "periods": 1}}}},
	{"scale too large", "/interest/accruals", map[string]any{"rounding": map[string]any{"scale": 19, "mode": "half_up"}, "day_count": "act_360", "round": "segment", "values": []any{}}},
	{"not a date", "/rates/internal", map[string]any{"kind": "dated", "rate_rounding": map[string]any{"places": 4, "mode": "half_up"}, "values": []any{map[string]any{"flows": []any{map[string]any{"date": "2026-13-01", "amount": "1"}, map[string]any{"amount": "1"}}}}}},
	{"one flow", "/rates/apr", map[string]any{"method": "eu_ccd", "rate_rounding": map[string]any{"places": 3, "mode": "half_up"}, "values": []any{map[string]any{"flows": []any{map[string]any{"amount": "1"}}}}}},
	{"too many leases", "/leases/measure", map[string]any{"standard": "ifrs16", "rounding": map[string]any{"scale": 2, "mode": "half_up"}, "values": make([]any, 101)}},
}

func TestRejectedRequests(t *testing.T) {
	server := sync.OnceValue(func() *httptest.Server { return serverWith(t, dataDir(t), gearkit.Config{}) })
	for _, c := range rejected {
		code, ct, body, err := post(server().URL+c.path, c.body)
		var p map[string]any
		_ = json.Unmarshal(body, &p)
		if err != nil || code != http.StatusBadRequest || ct != "application/problem+json" || p["code"] != gearkit.CodeInvalidRequest || p["retryable"] != false {
			t.Errorf("%s: %d %s %s", c.name, code, ct, body)
		}
	}
}

// differs are the vectors of tests/sources whose reference gives other results than the case, with the reason; every
// other vector must agree with its case (launchpad docs/platform/gears.md section 2.4).
var differs = map[string]map[string]string{
	"QuantLib-year-fractions.json": {
		"ISDA 4.16(a): 1": "QuantLib's OneDayCounter counts 1 day for any period; 1/1 counts the actual days and only fixes the fraction at 1 (ISDA 2006 section 4.16(a))",
	},
	"rust_finprim-build-schedules.json": {
		"rounding down to whole units (scale 0)": "rust_finprim rounds each row's unrounded interest and principal on their own, so with rounding down a row pays 33610; the contract pays the rounded instalment, 33611, and takes the principal as instalment less interest (PBC announcement 2021 No. 3)",
	},
}

// The vectors in tests/sources are what the parts' references (candidates.yaml) give for the cases that have a result
// and that they compute; bench/native and bench/vectors write them (launchpad docs/platform/gears.md section 2.4).
// Each must agree with its case: year fractions to 1e-15 relative, as bench/compare compares the float64
// references, everything else exactly.
func TestReferencesAgree(t *testing.T) {
	files, err := filepath.Glob(filepath.Join("tests", "sources", "*.json"))
	if err != nil || len(files) == 0 {
		t.Fatalf("no vectors in tests/sources: %v", err)
	}
	for _, path := range files {
		raw, err := os.ReadFile(path)
		if err != nil {
			t.Fatal(err)
		}
		var v struct {
			Reference string `json:"reference"`
			Cases     string `json:"cases"`
			Vectors   []struct {
				Note   string `json:"note"`
				Output any    `json:"output"`
			} `json:"vectors"`
		}
		if err := casejson.Decode(raw, &v); err != nil || v.Reference == "" || len(v.Vectors) == 0 {
			t.Fatalf("%s: %v", path, err)
		}
		f := readCases(t, filepath.Join("tests", "cases", v.Cases))
		known := differs[filepath.Base(path)]
		for _, vec := range v.Vectors {
			i := slices.IndexFunc(f.Cases, func(c map[string]any) bool { return c["note"] == vec.Note })
			if i < 0 {
				t.Errorf("%s: no case %q in %s", path, vec.Note, v.Cases)
				continue
			}
			want := results(f.Cases[i], batch[f.Operation].item, f.Echo)
			agree := casejson.Same(vec.Output, want)
			if v.Cases == "year-fractions.json" {
				agree = sameYearFraction(vec.Output, want)
			}
			switch why, ok := known[vec.Note]; {
			case !agree && !ok:
				t.Errorf("%s, %s: %q\n %s %v\n case %v", path, v.Cases, vec.Note, v.Reference, vec.Output, want)
			case agree && ok:
				t.Errorf("%s: %q agrees now; remove it from differs (%s)", path, vec.Note, why)
			}
		}
	}
}

func sameYearFraction(got, want any) bool {
	g, _ := got.(map[string]any)
	w, _ := want.(map[string]any)
	a, okA := new(big.Rat).SetString(fmt.Sprint(g["year_fraction"]))
	b, okB := new(big.Rat).SetString(fmt.Sprint(w["year_fraction"]))
	if !okA || !okB || !casejson.Same(g["days"], w["days"]) || len(g) != len(w) {
		return false
	}
	if b.Sign() == 0 {
		return a.Sign() == 0
	}
	d := new(big.Rat).Quo(new(big.Rat).Sub(a, b), b)
	return new(big.Rat).Abs(d).Cmp(big.NewRat(1, 1e15)) <= 0
}
