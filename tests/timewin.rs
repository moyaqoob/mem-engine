use chrono::{Local, NaiveDate, TimeZone, Timelike};
use mem_engine::timewin::{parse_one, parse_window, resolve, Window};

#[test]
fn parses_on_date() {
    let w = parse_one("on", Some("2026-11-27")).unwrap();
    assert!(matches!(w, Window::On { y: 2026, m: 11, d: 27 }));
}

#[test]
fn parses_day_first_dates() {
    let full = parse_one("on", Some("27/11/2026")).unwrap();
    let short = parse_one("on", Some("27/11/26")).unwrap();
    let unpadded = parse_one("on", Some("6/12/2026")).unwrap();
    assert!(matches!(full, Window::On { y: 2026, m: 11, d: 27 }));
    assert!(matches!(short, Window::On { y: 2026, m: 11, d: 27 }));
    assert!(matches!(unpadded, Window::On { y: 2026, m: 12, d: 6 }));
}

#[test]
fn parse_window_consumes_on_date() {
    let args = ["on", "2026-11-27", "extra"];
    let (w, n) = parse_window(&args).unwrap();
    assert_eq!(n, 2);
    assert!(matches!(w, Window::On { y: 2026, m: 11, d: 27 }));
}

#[test]
fn parse_window_defaults_today() {
    let (w, n) = parse_window(&[]).unwrap();
    assert_eq!(n, 0);
    assert_eq!(w, Window::Today);
}

#[test]
fn today_range_is_local_midnight_to_now() {
    let nd = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
    let now = Local
        .from_local_datetime(&nd.and_hms_opt(15, 30, 0).unwrap())
        .single()
        .unwrap();
    let (start, end) = resolve(&Window::Today, now, None);
    let midnight = now
        .with_hour(0)
        .unwrap()
        .with_minute(0)
        .unwrap()
        .with_second(0)
        .unwrap()
        .with_nanosecond(0)
        .unwrap();
    assert_eq!(start, midnight.timestamp());
    assert_eq!(end, now.timestamp() + 1);
}

#[test]
fn on_date_is_full_local_day() {
    let now = Local::now();
    let (start, end) = resolve(&Window::On { y: 2026, m: 11, d: 27 }, now, None);
    assert_eq!(end - start, 24 * 60 * 60);
}
