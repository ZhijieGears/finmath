package main

import (
	"math/big"
	"time"
)

type date = time.Time

func day(s string) date {
	d, err := time.Parse(time.DateOnly, s)
	if err != nil {
		panic(err)
	}
	return d
}

func ymd(y, m, d int) date { return time.Date(y, time.Month(m), d, 0, 0, 0, 0, time.UTC) }

func iso(d date) string { return d.Format(time.DateOnly) }

func leap(y int) bool { return y%4 == 0 && (y%100 != 0 || y%400 == 0) }

func mdays(y, m int) int { return ymd(y, m+1, 0).Day() }

func lastOfMonth(d date) bool { return d.Day() == mdays(d.Year(), int(d.Month())) }

func daysBetween(a, b date) int { return int(b.Sub(a).Hours() / 24) }

func addDays(d date, n int) date { return d.AddDate(0, 0, n) }

// addMonths moves n months keeping the day of the month, or the month's last day where it is shorter.
func addMonths(d date, n int) date {
	t := d.Year()*12 + int(d.Month()) - 1 + n
	y, m := t/12, t%12
	if m < 0 {
		y, m = y-1, m+12
	}
	return ymd(y, m+1, min(d.Day(), mdays(y, m+1)))
}

var ppy = map[string]int{"weekly": 52, "fortnightly": 26, "monthly": 12, "bimonthly": 6, "quarterly": 4, "semiannual": 2, "annual": 1}

func step(d date, f string, n int) date {
	switch f {
	case "weekly":
		return addDays(d, 7*n)
	case "fortnightly":
		return addDays(d, 14*n)
	}
	return addMonths(d, n*12/ppy[f])
}

func feb29s(a, b date) int {
	n := 0
	for y := a.Year(); y <= b.Year(); y++ {
		if leap(y) {
			f := ymd(y, 2, 29)
			if a.Before(f) && !f.After(b) {
				n++
			}
		}
	}
	return n
}

// missing and problem are the contract's problems a reference function stops with; op recovers them.
type missing struct{ field string }

type problem struct{ problem, field string }

func rat(a, b int) *big.Rat { return big.NewRat(int64(a), int64(b)) }

type refPeriod struct{ start, end date }

// yearFraction is the contract's DayCount (contract/openapi.yaml): the days counted and the exact year fraction.
func yearFraction(conv string, a, b date, freq string, maturity *date, ref *refPeriod, holidays map[date]bool) (int, *big.Rat) {
	if b.Before(a) {
		panic(problem{problem: "end_before_start"})
	}
	days := daysBetween(a, b)
	switch conv {
	case "act_360":
		return days, rat(days, 360)
	case "act_365_fixed":
		return days, rat(days, 365)
	case "act_365_l":
		if freq == "" {
			panic(missing{"frequency"})
		}
		den := 365
		if (freq == "annual" && feb29s(a, b) > 0) || (freq != "annual" && leap(b.Year())) {
			den = 366
		}
		return days, rat(days, den)
	case "act_act_isda":
		f := new(big.Rat)
		for d := a; d.Before(b); {
			next := ymd(d.Year()+1, 1, 1)
			if b.Before(next) {
				next = b
			}
			den := 365
			if leap(d.Year()) {
				den = 366
			}
			f.Add(f, rat(daysBetween(d, next), den))
			d = next
		}
		return days, f
	case "act_act_icma":
		if ref == nil {
			panic(missing{"reference_start"})
		}
		if freq == "" {
			panic(missing{"frequency"})
		}
		if ref.start.After(a) || b.After(ref.end) || !ref.start.Before(ref.end) {
			panic(problem{problem: "outside_reference_period"})
		}
		return days, rat(days, ppy[freq]*daysBetween(ref.start, ref.end))
	case "act_act_afb":
		years, t := 0, b
		for {
			back := addMonths(t, -12)
			if back.Month() == 2 && back.Day() == 28 && leap(back.Year()) {
				back = ymd(back.Year(), 2, 29)
			}
			if back.Before(a) {
				break
			}
			years, t = years+1, back
		}
		den := 365
		for y := a.Year(); y <= t.Year(); y++ {
			if f := ymd(y, 2, 29); leap(y) && !a.After(f) && f.Before(t) {
				den = 366
			}
		}
		f := rat(daysBetween(a, t), den)
		return days, f.Add(f, rat(years, 1))
	case "nl_365":
		n := days - feb29s(a, b)
		return n, rat(n, 365)
	case "bus_252":
		n := 0
		for i := range days {
			d := addDays(a, i)
			if wd := d.Weekday(); wd != time.Saturday && wd != time.Sunday && !holidays[d] {
				n++
			}
		}
		return n, rat(n, 252)
	case "one_one":
		return days, rat(1, 1)
	}
	d1, d2 := a.Day(), b.Day()
	switch conv {
	case "30_360":
		if d1 == 31 {
			d1 = 30
		}
		if d2 == 31 && d1 == 30 {
			d2 = 30
		}
	case "30e_360":
		d1, d2 = min(d1, 30), min(d2, 30)
	case "30e_360_isda":
		if lastOfMonth(a) {
			d1 = 30
		}
		if lastOfMonth(b) {
			if b.Month() == 2 && maturity == nil {
				panic(missing{"maturity"})
			}
			if b.Month() != 2 || !b.Equal(*maturity) {
				d2 = 30
			}
		}
	case "30_360_us":
		feb1 := a.Month() == 2 && lastOfMonth(a)
		if feb1 && b.Month() == 2 && lastOfMonth(b) {
			d2 = 30
		}
		if feb1 {
			d1 = 30
		}
		if d2 == 31 && d1 >= 30 {
			d2 = 30
		}
		if d1 == 31 {
			d1 = 30
		}
	default:
		panic("unknown day count " + conv)
	}
	n := 360*(b.Year()-a.Year()) + 30*(int(b.Month())-int(a.Month())) + d2 - d1
	return n, rat(n, 360)
}
