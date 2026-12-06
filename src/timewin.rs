use chrono::{DateTime, Datelike, Local, NaiveDate, TimeZone, Timelike};

/// Time window for lens queries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Window {
    Today,
    Yesterday,
    Since,
    On { y: i32, m: u32, d: u32 },
}

const DATE_HINT: &str = "dd/mm/yyyy, dd/mm/yy, or YYYY-MM-DD";

/// Parse a single window token pair. `on` accepts `dd/mm/yyyy`, `dd/mm/yy`, or `YYYY-MM-DD`.
pub fn parse_one(token: &str, date: Option<&str>) -> Result<Window, String> {
    match token {
        "today" => Ok(Window::Today),
        "yesterday" => Ok(Window::Yesterday),
        "since" => Ok(Window::Since),
        "on" => {
            let date = date.ok_or_else(|| format!("usage: on {DATE_HINT}"))?;
            let nd = parse_on_date(date)?;
            Ok(Window::On {
                y: nd.year(),
                m: nd.month(),
                d: nd.day(),
            })
        }
        other => Err(format!("unknown window '{other}' (today|yesterday|since|on {DATE_HINT})")),
    }
}

/// Day-first (`6/12/2026`, `06/12/26`) or ISO (`2026-12-06`). Dashes work the same as slashes.
fn parse_on_date(date: &str) -> Result<NaiveDate, String> {
    if let Ok(nd) = NaiveDate::parse_from_str(date, "%Y-%m-%d") {
        return Ok(nd);
    }
    let parts: Vec<&str> = date.split(['/', '-']).collect();
    if parts.len() == 3 && parts[0].len() <= 2 {
        let d: u32 = parts[0].parse().map_err(|_| date_err(date))?;
        let m: u32 = parts[1].parse().map_err(|_| date_err(date))?;
        let y = expand_year(parts[2]).map_err(|_| date_err(date))?;
        return NaiveDate::from_ymd_opt(y, m, d).ok_or_else(|| date_err(date));
    }
    Err(date_err(date))
}

/// Two-digit years: 00–68 → 2000–2068, 69–99 → 1969–1999.
fn expand_year(raw: &str) -> Result<i32, ()> {
    match raw.len() {
        4 => raw.parse().map_err(|_| ()),
        2 => {
            let yy: i32 = raw.parse().map_err(|_| ())?;
            Ok(if yy <= 68 { 2000 + yy } else { 1900 + yy })
        }
        _ => Err(()),
    }
}

fn date_err(date: &str) -> String {
    format!("invalid date '{date}', want {DATE_HINT}")
}

/// Parse leading window from argv-like slice. Empty → Today.
/// Returns the window and how many args were consumed.
pub fn parse_window(args: &[&str]) -> Result<(Window, usize), String> {
    if args.is_empty() {
        return Ok((Window::Today, 0));
    }
    match args[0] {
        "on" => {
            let date = args.get(1).copied();
            Ok((parse_one("on", date)?, 2))
        }
        "today" | "yesterday" | "since" => Ok((parse_one(args[0], None)?, 1)),
        _ => Ok((Window::Today, 0)),
    }
}

fn start_of_local_day(now: DateTime<Local>) -> DateTime<Local> {
    now.with_hour(0)
        .and_then(|t| t.with_minute(0))
        .and_then(|t| t.with_second(0))
        .and_then(|t| t.with_nanosecond(0))
        .expect("midnight")
}

/// Resolve window to half-open unix range `[start, end)` in local time.
/// For `Since`, `earliest_ts` is the first event ts (or `now` if none).
pub fn resolve(window: &Window, now: DateTime<Local>, earliest_ts: Option<i64>) -> (i64, i64) {
    let end = now.timestamp();
    match window {
        Window::Today => {
            let start = start_of_local_day(now).timestamp();
            (start, end + 1)
        }
        Window::Yesterday => {
            let today = start_of_local_day(now);
            let start = today - chrono::Duration::days(1);
            (start.timestamp(), today.timestamp())
        }
        Window::Since => {
            let start = earliest_ts.unwrap_or(end);
            (start, end + 1)
        }
        Window::On { y, m, d } => {
            let nd = NaiveDate::from_ymd_opt(*y, *m, *d).expect("valid On date");
            let start = Local
                .from_local_datetime(&nd.and_hms_opt(0, 0, 0).unwrap())
                .single()
                .expect("local midnight");
            let end_day = start + chrono::Duration::days(1);
            (start.timestamp(), end_day.timestamp())
        }
    }
}
