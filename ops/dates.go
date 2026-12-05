package ops

import "time"

// Day is a calendar date as days since 1970-01-01.
type Day int

func DayOf(t time.Time) Day {
	return Day(time.Date(t.Year(), t.Month(), t.Day(), 0, 0, 0, 0, time.UTC).Unix() / 86400)
}

func (d Day) Time() time.Time { return time.Unix(int64(d)*86400, 0).UTC() }

func (d Day) ymd() (int, int, int) {
	t := d.Time()
	return t.Year(), int(t.Month()), t.Day()
}

func dayOf(y, m, dd int) Day {
	return Day(time.Date(y, time.Month(m), dd, 0, 0, 0, 0, time.UTC).Unix() / 86400)
}

func leap(y int) bool { return y%4 == 0 && (y%100 != 0 || y%400 == 0) }

func monthDays(y, m int) int {
	switch m {
	case 2:
		if leap(y) {
			return 29
		}
		return 28
	case 4, 6, 9, 11:
		return 30
	}
	return 31
}

func (d Day) lastOfMonth() bool {
	y, m, dd := d.ymd()
	return dd == monthDays(y, m)
}

func (d Day) addMonths(n int) Day {
	y, m, dd := d.ymd()
	t := (y*12 + m - 1) + n
	y, m = t/12, t%12+1
	return dayOf(y, m, min(dd, monthDays(y, m)))
}

// feb29s counts the 29 Februaries after a and up to b.
func feb29s(a, b Day) int {
	n := 0
	ya, _, _ := a.ymd()
	yb, _, _ := b.ymd()
	for y := ya; y <= yb; y++ {
		if leap(y) {
			if f := dayOf(y, 2, 29); f > a && f <= b {
				n++
			}
		}
	}
	return n
}

func periodsPerYear(f string) int {
	switch f {
	case "weekly":
		return 52
	case "fortnightly":
		return 26
	case "bimonthly":
		return 6
	case "quarterly":
		return 4
	case "semiannual":
		return 2
	case "annual":
		return 1
	}
	return 12
}

func step(d Day, f string, n int) Day {
	switch f {
	case "weekly":
		return d + Day(7*n)
	case "fortnightly":
		return d + Day(14*n)
	}
	return d.addMonths(n * 12 / periodsPerYear(f))
}
