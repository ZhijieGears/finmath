//! Native benchmark of rust_finprim 0.5.1 (on rust_decimal) for devkit v0.13.0 gearbench (bench/native.yaml):
//! `finprim tvm|irr|convert|annuity` runs one part's cases and prints "value <ns> <cpu-ns> <B>" per sample,
//! "mem <bytes>" when GEARBENCH_MEM=1 and "cases <passed>/<total>"; with FINMATH_VECTORS=1 it prints its output
//! for each case that has a result (not a problem) and that it computes, the vectors of
//! tests/sources/rust_finprim-<case file>. Allocations come from a counting global allocator; mem is the live heap
//! after the cases ran 100 times and were dropped, less the live heap before they were loaded. rust_finprim 0.5.1
//! keeps nothing between calls (no statics, caches or thread-locals in its source), and Rust has no runtime heap of
//! its own, so mem reads 0 because nothing stays, not because nothing is counted: the same allocator counts 170 kB
//! per value for the annuity schedules.
use std::alloc::{GlobalAlloc, Layout, System};
use std::str::FromStr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use rust_decimal::{Decimal, RoundingStrategy};
use rust_finprim::RoundingMode;
use rust_finprim::amort_dep_tax::amort_schedule;
use rust_finprim::rate::{apr, ear, irr, xirr};
use rust_finprim::tvm::{fv, pmt, pv};
use serde_json::{Map, Value, json};

struct Counting;
static ALLOCATED: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(l.size(), Ordering::Relaxed);
        LIVE.fetch_add(l.size(), Ordering::Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

unsafe extern "C" {
    fn clock_gettime(clock: i32, ts: *mut Timespec) -> i32;
}

fn cpu_ns() -> u128 {
    let mut ts = Timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { clock_gettime(2, &mut ts) };
    ts.tv_sec as u128 * 1_000_000_000 + ts.tv_nsec as u128
}

const UNSUPPORTED: &str = "unsupported";

fn dec(v: &Value) -> Option<Decimal> {
    Decimal::from_str(v.as_str()?).ok()
}

fn opt(v: &Value, k: &str) -> Option<Decimal> {
    match v.get(k) {
        None => Some(Decimal::ZERO),
        Some(x) => dec(x),
    }
}

fn strategy(mode: &str) -> Option<RoundingStrategy> {
    Some(match mode {
        "half_up" => RoundingStrategy::MidpointAwayFromZero,
        "half_even" => RoundingStrategy::MidpointNearestEven,
        "half_down" => RoundingStrategy::MidpointTowardZero,
        "up" => RoundingStrategy::AwayFromZero,
        "down" => RoundingStrategy::ToZero,
        "ceiling" => RoundingStrategy::ToPositiveInfinity,
        "floor" => RoundingStrategy::ToNegativeInfinity,
        _ => return None,
    })
}

fn library_mode(mode: &str) -> Option<RoundingMode> {
    Some(match mode {
        "half_up" => RoundingMode::HalfAwayFromZero,
        "half_even" => RoundingMode::HalfToEven,
        "half_down" => RoundingMode::HalfTowardZero,
        "up" => RoundingMode::AwayFromZero,
        "down" => RoundingMode::TowardZero,
        "ceiling" => RoundingMode::ToInfinity,
        "floor" => RoundingMode::ToNegativeInfinity,
        _ => return None,
    })
}

fn fixed(d: Decimal, r: &Value, key: &str) -> Value {
    let (Some(places), Some(s)) = (r[key].as_u64(), r["mode"].as_str().and_then(strategy)) else {
        return json!(UNSUPPORTED);
    };
    let mut out = d.round_dp_with_strategy(places as u32, s);
    out.rescale(places as u32);
    if out.is_zero() {
        out.set_sign_positive(true);
    }
    json!(out.to_string())
}

fn tvm(c: &Value) -> Option<Value> {
    let v = &c["value"];
    let (rate, n, p, payment, f) = (opt(v, "rate")?, opt(v, "periods")?, opt(v, "present_value")?, opt(v, "payment")?, opt(v, "future_value")?);
    let due = Some(v["due"].as_str() == Some("start"));
    let out = match v["solve"].as_str()? {
        "future_value" => fv(rate, n, payment, Some(p), due),
        "present_value" => pv(rate, n, payment, Some(f), due),
        "payment" => pmt(rate, n, p, Some(f), due),
        _ => return Some(json!(UNSUPPORTED)),
    };
    Some(json!({"result": fixed(out, &c["params"]["rounding"], "scale")}))
}

fn days(s: &str) -> Option<i64> {
    let mut it = s.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + d - 1;
    Some(era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy)
}

fn ratio(n: u128, d: u128) -> String {
    if n == 0 {
        return "0".into();
    }
    let int = n / d;
    let mut rem = n % d;
    let mut digits: Vec<u8> = int.to_string().bytes().map(|b| b - b'0').collect();
    let point = digits.len();
    let lead = if int == 0 { 0 } else { digits.len() };
    let mut significant = lead;
    let mut seen = int != 0;
    while significant < 35 {
        rem *= 10;
        let q = (rem / d) as u8;
        rem %= d;
        digits.push(q);
        if seen || q != 0 {
            seen = true;
            significant += 1;
        }
    }
    let last = digits.pop().unwrap_or(0);
    let tie = last == 5 && rem == 0;
    if last > 5 || (last == 5 && !tie) || (tie && digits.last().is_some_and(|d| d % 2 == 1)) {
        let mut i = digits.len();
        loop {
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let s: String = digits.iter().map(|d| (b'0' + d) as char).collect();
    let (a, b) = s.split_at(point);
    let b = b.trim_end_matches('0');
    if b.is_empty() { a.to_string() } else { format!("{a}.{b}") }
}

fn rate(c: &Value) -> Option<Value> {
    let p = &c["params"];
    let flows = c["value"]["flows"].as_array()?;
    let tolerance = Some(Decimal::new(1, 12));
    let r = if p["kind"].as_str() == Some("dated") {
        if !matches!(p["day_count"].as_str(), Some("act_365_fixed")) {
            return Some(json!(UNSUPPORTED));
        }
        let mut ds = Vec::with_capacity(flows.len());
        for f in flows {
            let Some(d) = f["date"].as_str() else {
                return Some(json!({"problem": "missing_field", "field": "date"}));
            };
            ds.push(days(d)?);
        }
        let first = *ds.iter().min()?;
        let mut table = Vec::with_capacity(flows.len());
        for (f, d) in flows.iter().zip(&ds) {
            table.push((dec(&f["amount"])?, (d - first) as i32));
        }
        let times: Vec<String> = ds.iter().map(|d| ratio((d - first) as u128, 365)).collect();
        let mut out = match xirr(&table, None, tolerance, Some(100)) {
            Ok(r) => json!({"rate": fixed(r, &p["rate_rounding"], "places")}),
            Err(_) => json!({"problem": "no_rate"}),
        };
        out["times"] = json!(times);
        return Some(out);
    } else {
        let amounts: Option<Vec<Decimal>> = flows.iter().map(|f| dec(&f["amount"])).collect();
        irr(&amounts?, None, tolerance, Some(100))
    };
    Some(match r {
        Ok(r) => json!({"rate": fixed(r, &p["rate_rounding"], "places")}),
        Err(_) => json!({"problem": "no_rate"}),
    })
}

fn convert(c: &Value) -> Option<Value> {
    let v = &c["value"];
    let r = dec(&v["rate"])?;
    let out = match (v["from"]["kind"].as_str()?, v["to"]["kind"].as_str()?) {
        ("nominal", "effective") => ear(r, Decimal::from(v["from"]["periods"].as_u64()?)),
        ("effective", "nominal") => apr(r, Decimal::from(v["to"]["periods"].as_u64()?)),
        _ => return Some(json!(UNSUPPORTED)),
    };
    Some(json!({"rate": fixed(out, &c["params"]["rate_rounding"], "places")}))
}

fn add_months(day: &str, k: i64, step: i64) -> Option<String> {
    let mut it = day.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    let t = y * 12 + (m - 1) + k * step;
    let (y2, m2) = (t.div_euclid(12), t.rem_euclid(12) + 1);
    let leap = (y2 % 4 == 0 && y2 % 100 != 0) || y2 % 400 == 0;
    let last = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(m2 - 1) as usize];
    Some(format!("{y2:04}-{m2:02}-{:02}", d.min(last)))
}

fn annuity(c: &Value) -> Option<Value> {
    let v = &c["value"];
    let r = &c["params"]["rounding"];
    let rates = v["rates"].as_array()?;
    if v.get("dates").is_some() || v.get("first_payment").is_some() || v["interest"].as_str() != Some("periodic") {
        return Some(json!(UNSUPPORTED));
    }
    let step = match v["frequency"].as_str() {
        Some("monthly") => 1,
        Some("quarterly") => 3,
        Some("annual") => 12,
        _ => return Some(json!(UNSUPPORTED)),
    };
    let n = v["periods"].as_u64()? as u32;
    let principal = dec(&v["principal"])?;
    let annual = dec(&rates[0]["rate"])?;
    let i = annual / Decimal::from(12 / step);
    let (scale, mode) = (r["scale"].as_u64()? as u32, library_mode(r["mode"].as_str()?)?);
    let payment = pmt(i, Decimal::from(n), principal, None, None);
    let rows = amort_schedule(i, n, principal, payment, Some((scale, mode, Decimal::ZERO)));
    let start = v["start"].as_str()?;
    let (mut total_pay, mut total_int) = (Decimal::ZERO, Decimal::ZERO);
    let mut out = Vec::with_capacity(rows.len());
    for (k, row) in rows.iter().enumerate() {
        let (pr, int) = (row.principal_payment.abs(), row.interest_payment.abs());
        total_pay += pr + int;
        total_int += int;
        let mut m = Map::new();
        m.insert("period".into(), json!(k + 1));
        m.insert("date".into(), json!(add_months(start, k as i64 + 1, step)?));
        m.insert("rate".into(), rates[0]["rate"].clone());
        m.insert("payment".into(), fixed(pr + int, r, "scale"));
        m.insert("principal".into(), fixed(pr, r, "scale"));
        m.insert("interest".into(), fixed(int, r, "scale"));
        m.insert("balance".into(), fixed(row.remaining_balance, r, "scale"));
        out.push(Value::Object(m));
    }
    Some(json!({
        "instalment": fixed(-payment, r, "scale"), "rows": out,
        "total_payment": fixed(total_pay, r, "scale"), "total_interest": fixed(total_int, r, "scale"),
    }))
}

fn want(c: &Value) -> Value {
    let mut m = c.as_object().cloned().unwrap_or_default();
    for k in ["value", "params", "note", "source"] {
        m.remove(k);
    }
    Value::Object(m)
}

fn main() {
    let part = std::env::args().nth(1).unwrap_or_default();
    let (file, run): (&str, fn(&Value) -> Option<Value>) = match part.as_str() {
        "tvm" => ("solve-time-values.json", tvm),
        "irr" => ("internal-rates.json", rate),
        "convert" => ("convert-rates.json", convert),
        "annuity" => ("build-schedules.json", annuity),
        _ => panic!("part: tvm, irr, convert or annuity"),
    };
    let annuity_case = |c: &Value| {
        c["value"]["method"].as_str() == Some("annuity") && c["value"]["rates"].as_array().is_some_and(|r| r.len() == 1)
    };
    let load = || -> Vec<Value> {
        let b = std::fs::read(format!("../../tests/cases/{file}")).expect("case file");
        let f: Value = serde_json::from_slice(&b).expect("case JSON");
        let all = f["cases"].as_array().cloned().unwrap_or_default();
        all.into_iter().filter(|c| part != "annuity" || annuity_case(c)).collect()
    };
    if std::env::var("FINMATH_VECTORS").as_deref() == Ok("1") {
        let unsupported = format!("\"{UNSUPPORTED}\"");
        let vectors: Vec<Value> = load()
            .iter()
            .filter(|c| c.get("problem").is_none())
            .filter_map(|c| run(c).filter(|g| !g.to_string().contains(&unsupported)).map(|g| json!({"note": c["note"], "output": g})))
            .collect();
        let doc = json!({"reference": "rust_finprim 0.5.1", "cases": file, "vectors": vectors});
        println!("{}", serde_json::to_string_pretty(&doc).expect("vectors JSON"));
        return;
    }
    let mem = std::env::var("GEARBENCH_MEM").as_deref() == Ok("1");
    if mem {
        let before = LIVE.load(Ordering::Relaxed);
        let cases = load();
        for _ in 0..100 {
            for c in &cases {
                std::hint::black_box(run(c));
            }
        }
        drop(cases);
        println!("mem {}", LIVE.load(Ordering::Relaxed) as i64 - before as i64);
    }
    let cases = load();
    let passed = cases.iter().filter(|c| run(c).is_some_and(|g| g == want(c))).count();
    println!("cases {passed}/{}", cases.len());
    let a0 = ALLOCATED.load(Ordering::Relaxed);
    for c in &cases {
        std::hint::black_box(run(c));
    }
    let per = (ALLOCATED.load(Ordering::Relaxed) - a0) as f64 / cases.len() as f64;
    let count: usize = std::env::var("GEARBENCH_COUNT").ok().and_then(|s| s.parse().ok()).unwrap_or(5);
    for _ in 0..count {
        let (w0, c0) = (Instant::now(), cpu_ns());
        let mut n = 0usize;
        while w0.elapsed().as_secs() < 1 {
            for c in &cases {
                std::hint::black_box(run(c));
            }
            n += cases.len();
        }
        let (wall, cpu) = (w0.elapsed().as_nanos(), cpu_ns() - c0);
        println!("value {:.0} {:.0} {per:.0}", wall as f64 / n as f64, cpu as f64 / n as f64);
    }
}
