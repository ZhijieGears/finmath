package finmath

import (
	"context"
	_ "embed"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"

	gearkit "github.com/ZhijieGears/gearkit/go"

	"github.com/ZhijieGears/finmath/gen"
	"github.com/ZhijieGears/finmath/ops"
)

//go:embed gear.yaml
var Manifest []byte

type Gear struct {
	limits ops.Limits
}

var _ gen.Handler = (*Gear)(nil)

// New builds the Gear. It has no data and builds nothing from code that is worth a load unit: every operation
// computes from its request alone (launchpad docs/platform/performance.md section 2).
func New(dataDir string, c gearkit.Config) (*Gear, *gearkit.Units, error) {
	units := gearkit.NewUnits(c)
	if _, err := units.Data(dataDir, Manifest); err != nil {
		return nil, nil, err
	}
	l, err := limitsOf(c)
	if err != nil {
		return nil, nil, err
	}
	g := &Gear{limits: l}
	if err := units.Start(); err != nil {
		return nil, nil, err
	}
	return g, units, nil
}

func limitsOf(c gearkit.Config) (ops.Limits, error) {
	l := ops.DefaultLimits()
	if len(c.Raw) == 0 {
		return l, nil
	}
	var raw struct {
		Limits *ops.Limits `json:"limits"`
	}
	raw.Limits = &l
	if err := json.Unmarshal(c.Raw, &raw); err != nil {
		return l, fmt.Errorf("config: %w", err)
	}
	switch {
	case l.Periods < 1 || l.Periods > 100000:
		return l, errors.New("config: limits.periods must be 1 to 100000")
	case l.Flows < 2 || l.Flows > 100000:
		return l, errors.New("config: limits.flows must be 2 to 100000")
	case l.Movements < 1 || l.Movements > 100000:
		return l, errors.New("config: limits.movements must be 1 to 100000")
	}
	return l, nil
}

func Open(dataDir string, c gearkit.Config) (http.Handler, error) {
	g, _, err := New(dataDir, c)
	if err != nil {
		return nil, err
	}
	return Handler(g)
}

func Handler(g *Gear) (http.Handler, error) {
	return gen.NewServer(g,
		gen.WithErrorHandler(gearkit.ErrorHandler),
		gen.WithNotFound(gearkit.NotFound),
		gen.WithMethodNotAllowed(gearkit.MethodNotAllowed),
	)
}

func (g *Gear) YearFractions(ctx context.Context, req *gen.YearFractionRequest) (*gen.YearFractionsOK, error) {
	return &gen.YearFractionsOK{Results: ops.YearFractions(ctx, req)}, nil
}

func (g *Gear) BuildSchedules(ctx context.Context, req *gen.ScheduleRequest) (*gen.BuildSchedulesOK, error) {
	return &gen.BuildSchedulesOK{Results: ops.BuildSchedules(ctx, req, g.limits)}, nil
}

func (g *Gear) SolveTimeValues(ctx context.Context, req *gen.TimeValueRequest) (*gen.SolveTimeValuesOK, error) {
	return &gen.SolveTimeValuesOK{Results: ops.SolveTimeValues(ctx, req)}, nil
}

func (g *Gear) AccrueInterest(ctx context.Context, req *gen.AccrualRequest) (*gen.AccrueInterestOK, error) {
	return &gen.AccrueInterestOK{Results: ops.AccrueInterest(ctx, req, g.limits)}, nil
}

func (g *Gear) InternalRates(ctx context.Context, req *gen.InternalRateRequest) (*gen.InternalRatesOK, error) {
	return &gen.InternalRatesOK{Results: ops.InternalRates(ctx, req, g.limits)}, nil
}

func (g *Gear) AnnualPercentageRates(ctx context.Context, req *gen.AprRequest) (*gen.AnnualPercentageRatesOK, error) {
	return &gen.AnnualPercentageRatesOK{Results: ops.AnnualPercentageRates(ctx, req, g.limits)}, nil
}

func (g *Gear) ConvertRates(ctx context.Context, req *gen.ConvertRateRequest) (*gen.ConvertRatesOK, error) {
	return &gen.ConvertRatesOK{Results: ops.ConvertRates(ctx, req)}, nil
}

func (g *Gear) Depreciate(ctx context.Context, req *gen.DepreciationRequest) (*gen.DepreciateOK, error) {
	return &gen.DepreciateOK{Results: ops.Depreciate(ctx, req, g.limits)}, nil
}

func (g *Gear) CompareDepreciation(ctx context.Context, req *gen.DepreciationDifferenceRequest) (*gen.CompareDepreciationOK, error) {
	return &gen.CompareDepreciationOK{Results: ops.CompareDepreciation(ctx, req, g.limits)}, nil
}

func (g *Gear) CostInventory(ctx context.Context, req *gen.InventoryRequest) (*gen.CostInventoryOK, error) {
	return &gen.CostInventoryOK{Results: ops.CostInventory(ctx, req, g.limits)}, nil
}

func (g *Gear) AmortiseEffectiveInterest(ctx context.Context, req *gen.EffectiveInterestRequest) (*gen.AmortiseEffectiveInterestOK, error) {
	return &gen.AmortiseEffectiveInterestOK{Results: ops.AmortiseEffectiveInterest(ctx, req, g.limits)}, nil
}

func (g *Gear) MeasureLeases(ctx context.Context, req *gen.LeaseRequest) (*gen.MeasureLeasesOK, error) {
	return &gen.MeasureLeasesOK{Results: ops.MeasureLeases(ctx, req, g.limits)}, nil
}

func (g *Gear) NewError(ctx context.Context, err error) *gen.ProblemStatusCode {
	p := gearkit.ProblemFor(ctx, err)
	return &gen.ProblemStatusCode{StatusCode: p.Status, Response: gen.Problem{
		Type: "about:blank", Status: p.Status, Code: p.Code, Retryable: p.Retryable,
		Detail: gen.NewOptString(p.Detail),
	}}
}
