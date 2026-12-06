// Package gofinancial runs github.com/razorpay/go-financial v1.1.0 on the cases.
package gofinancial

import (
	"time"

	gofinancial "github.com/razorpay/go-financial"
	"github.com/razorpay/go-financial/enums/frequency"
	"github.com/razorpay/go-financial/enums/interesttype"
	"github.com/razorpay/go-financial/enums/paymentperiod"
	"github.com/shopspring/decimal"

	"github.com/ZhijieGears/finmath/bench/kit"
)

func TimeValue(in any) any {
	c := kit.Case(in)
	t := kit.TimeValueOf(c)
	when := paymentperiod.ENDING
	if t.Due {
		when = paymentperiod.BEGINNING
	}
	if !t.N.IsInteger() {
		return kit.Unsupported
	}
	n := t.N.IntPart()
	switch t.Solve {
	case "future_value":
		return kit.Result(t.Money.Fixed(gofinancial.Fv(t.Rate, n, t.PMT, t.PV, when)))
	case "present_value":
		return kit.Result(t.Money.Fixed(gofinancial.Pv(t.Rate, n, t.PMT, t.FV, when)))
	case "payment":
		return kit.Result(t.Money.Fixed(gofinancial.Pmt(t.Rate, n, t.PV, t.FV, when)))
	case "periods":
		r, err := gofinancial.Nper(t.Rate, t.PMT, t.PV, t.FV, when)
		if err != nil {
			return kit.Problem("no_solution")
		}
		return kit.Result(t.Places.Fixed(r))
	}
	r, err := gofinancial.Rate(t.PV, t.FV, t.PMT, n, when, 100, decimal.New(1, -12), decimal.New(1, -1))
	if err != nil {
		return kit.Problem("no_solution")
	}
	return kit.Result(t.Places.Fixed(r))
}

func Schedule(in any) any {
	c := kit.Case(in)
	v := kit.Value(c)
	r := kit.ScaleOf(c)
	rates := kit.List(v["rates"])
	if len(rates) != 1 || v["dates"] != nil || v["first_payment"] != nil || kit.Str(v["interest"]) != "periodic" || v["periods"] == nil {
		return kit.Unsupported
	}
	freq, step := frequency.MONTHLY, kit.AddMonths
	end := func(t time.Time, n int) time.Time { return t.AddDate(0, n, -1) }
	switch kit.Str(v["frequency"]) {
	case "monthly":
	case "weekly":
		freq, step = frequency.WEEKLY, func(t time.Time, k int) time.Time { return t.AddDate(0, 0, 7*k) }
		end = func(t time.Time, n int) time.Time { return t.AddDate(0, 0, 7*n-1) }
	case "annual":
		freq, step = frequency.ANNUALLY, func(t time.Time, k int) time.Time { return t.AddDate(k, 0, 0) }
		end = func(t time.Time, n int) time.Time { return t.AddDate(n, 0, -1) }
	default:
		return kit.Unsupported
	}
	n := kit.Num(v["periods"])
	// go-financial v1.1.0 counts months by repeated AddDate, which drifts from the 29th to the 31st
	// (getMonthsBetweenDates then fails with ErrUnevenEndDate); its amounts do not depend on the dates.
	anchor := time.Date(2000, 1, 1, 0, 0, 0, 0, time.UTC)
	start := kit.Date(v["start"])
	principal := kit.Dec(v["principal"])
	rate := kit.Dec(kit.Obj(rates[0])["rate"])
	a, err := gofinancial.NewAmortization(&gofinancial.Config{
		StartDate: anchor, EndDate: end(anchor, n), Frequency: freq, AmountBorrowed: principal,
		InterestType: interesttype.REDUCING, Interest: rate.Mul(decimal.New(10000, 0)), PaymentPeriod: paymentperiod.ENDING,
		EnableRounding: true, RoundingPlaces: int32(kit.Num(kit.Obj(kit.Params(c)["rounding"])["scale"])),
		RoundingErrorTolerance: decimal.New(1, 0),
	})
	if err != nil {
		return kit.Problem("missing_field")
	}
	table, err := a.GenerateTable()
	if err != nil || len(table) == 0 {
		return kit.Problem("payment_below_interest")
	}
	balance, totalPay, totalInt := principal, decimal.Zero, decimal.Zero
	rows := make([]any, 0, len(table))
	for i, row := range table {
		pay, pr, in := row.Payment.Abs(), row.Principal.Abs(), row.Interest.Abs()
		balance = balance.Sub(pr)
		totalPay, totalInt = totalPay.Add(pay), totalInt.Add(in)
		rows = append(rows, map[string]any{
			"period": float64(i + 1), "date": step(start, i+1).Format(time.DateOnly), "rate": kit.Str(kit.Obj(rates[0])["rate"]),
			"payment": r.Fixed(pay), "principal": r.Fixed(pr), "interest": r.Fixed(in), "balance": r.Fixed(balance),
		})
	}
	return map[string]any{
		"instalment": r.Fixed(table[0].Payment.Abs()), "rows": rows,
		"total_payment": r.Fixed(totalPay), "total_interest": r.Fixed(totalInt),
	}
}
