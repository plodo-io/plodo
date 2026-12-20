//! Frame check: reads the timestamp file of `p3-sprites` or of the Electron baseline and applies the
//! pass rule of plan line 981 (P3, criterion 1).
//!
//! File format: first line `# plodo-frames v1 app=<name> sprites=<n> width=<px> height=<px> scale=<f>`,
//! then one line per drawn frame with its time in milliseconds (rising).
//!
//! Rule: drop the warm-up (default 5 s from the first timestamp), take the next 30 s. The run passes
//! when every whole 1 s window has at least `refresh - 1` frames AND no interval between two frames
//! is longer than 1.5 x the refresh period. An interval belongs to the measured part when the later
//! of its two frames lies in it. A file shorter than warm-up plus 30 s is "too short".

use std::fmt;

/// Header of a timestamp file.
#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub app: String,
    pub sprites: u32,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

/// A parsed timestamp file.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    pub header: Header,
    /// Frame times in milliseconds, rising.
    pub frames_ms: Vec<f64>,
}

/// A bad file; `line` is 1-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

fn err<T>(line: usize, message: impl Into<String>) -> Result<T, ParseError> {
    Err(ParseError {
        line,
        message: message.into(),
    })
}

fn parse_header(line: &str) -> Result<Header, ParseError> {
    let mut parts = line.split_whitespace();
    if parts.next() != Some("#") || parts.next() != Some("plodo-frames") {
        return err(1, "expected `# plodo-frames v1 ...` as the first line");
    }
    if parts.next() != Some("v1") {
        return err(1, "unsupported format version (want v1)");
    }
    let (mut app, mut sprites, mut width, mut height, mut scale) = (None, None, None, None, None);
    for part in parts {
        let Some((key, value)) = part.split_once('=') else {
            return err(1, format!("header field `{part}` is not key=value"));
        };
        let num = |v: &str| -> Result<f64, ParseError> {
            match v.parse::<f64>() {
                Ok(n) if n.is_finite() && n >= 0.0 => Ok(n),
                _ => err(1, format!("header field `{key}` is not a number: `{v}`")),
            }
        };
        match key {
            "app" => app = Some(value.to_owned()),
            "sprites" => match value.parse::<u32>() {
                Ok(n) => sprites = Some(n),
                Err(_) => {
                    return err(
                        1,
                        format!("header field `sprites` is not a whole number: `{value}`"),
                    );
                }
            },
            "width" => width = Some(num(value)?),
            "height" => height = Some(num(value)?),
            "scale" => scale = Some(num(value)?),
            _ => {} // unknown fields are ignored: a later writer may add some
        }
    }
    let missing = |name: &str| ParseError {
        line: 1,
        message: format!("header field `{name}` is missing"),
    };
    Ok(Header {
        app: app.ok_or_else(|| missing("app"))?,
        sprites: sprites.ok_or_else(|| missing("sprites"))?,
        width: width.ok_or_else(|| missing("width"))?,
        height: height.ok_or_else(|| missing("height"))?,
        scale: scale.ok_or_else(|| missing("scale"))?,
    })
}

/// Parses the text of a timestamp file. Blank lines are skipped.
pub fn parse(text: &str) -> Result<Recording, ParseError> {
    let mut lines = text.lines().enumerate();
    let Some((_, first)) = lines.next() else {
        return err(1, "the file is empty");
    };
    let header = parse_header(first.trim_start_matches('\u{feff}'))?;
    let mut frames_ms: Vec<f64> = Vec::new();
    for (i, raw) in lines {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(t) = line.parse::<f64>() else {
            return err(i + 1, format!("not a timestamp: `{line}`"));
        };
        if !t.is_finite() {
            return err(i + 1, format!("timestamp is not finite: `{line}`"));
        }
        if let Some(prev) = frames_ms.last()
            && t < *prev
        {
            return err(
                i + 1,
                format!("timestamp {t} is before the one above ({prev})"),
            );
        }
        frames_ms.push(t);
    }
    Ok(Recording { header, frames_ms })
}

/// The settings of a check.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    /// Display refresh rate in Hz (not in the file).
    pub refresh_hz: f64,
    /// Seconds dropped from the start.
    pub warmup_s: f64,
    /// Seconds measured after the warm-up.
    pub measure_s: f64,
}

impl Rule {
    pub fn new(refresh_hz: f64) -> Self {
        Self {
            refresh_hz,
            warmup_s: 5.0,
            measure_s: 30.0,
        }
    }

    /// Longest allowed gap between two frames, in ms.
    pub fn max_interval_ms(&self) -> f64 {
        1.5 * 1000.0 / self.refresh_hz
    }

    /// Fewest frames a 1 s window may hold.
    pub fn min_per_window(&self) -> f64 {
        self.refresh_hz - 1.0
    }
}

/// Outcome of one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail,
    /// Shorter than warm-up plus the measured span: neither pass nor fail.
    TooShort,
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Verdict::Pass => "PASS",
            Verdict::Fail => "FAIL",
            Verdict::TooShort => "TOO-SHORT",
        })
    }
}

/// Result of checking one recording.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Report {
    pub verdict: Verdict,
    /// Fewest frames in any whole 1 s window of the measured span (`None` when too short).
    pub worst_window: Option<usize>,
    /// Longest interval ending in the measured span, ms (`None` when too short).
    pub longest_interval_ms: Option<f64>,
}

/// Applies the pass rule.
pub fn check(rec: &Recording, rule: &Rule) -> Report {
    let too_short = Report {
        verdict: Verdict::TooShort,
        worst_window: None,
        longest_interval_ms: None,
    };
    let (Some(&first), Some(&last)) = (rec.frames_ms.first(), rec.frames_ms.last()) else {
        return too_short;
    };
    let start = first + rule.warmup_s * 1000.0;
    let end = start + rule.measure_s * 1000.0;
    let windows = rule.measure_s.floor() as usize;
    if last < end || windows == 0 || rule.refresh_hz.is_nan() || rule.refresh_hz <= 0.0 {
        return too_short;
    }
    let mut counts = vec![0usize; windows];
    let mut longest = 0.0_f64;
    let mut prev: Option<f64> = None;
    for &t in &rec.frames_ms {
        if t >= start && t < end {
            let w = (((t - start) / 1000.0) as usize).min(windows - 1);
            counts[w] += 1;
            if let Some(p) = prev {
                longest = longest.max(t - p);
            }
        }
        prev = Some(t);
    }
    let worst = counts.iter().copied().min().unwrap_or(0);
    let ok = worst as f64 >= rule.min_per_window() && longest <= rule.max_interval_ms();
    Report {
        verdict: if ok { Verdict::Pass } else { Verdict::Fail },
        worst_window: Some(worst),
        longest_interval_ms: Some(longest),
    }
}

/// One output line for a file.
pub fn format_line(name: &str, header: &Header, report: &Report) -> String {
    let worst = report
        .worst_window
        .map_or("-".to_owned(), |n| n.to_string());
    let longest = report
        .longest_interval_ms
        .map_or("-".to_owned(), |ms| format!("{ms:.1}"));
    format!(
        "{name} app={} sprites={} {} worst-window={worst} frames longest-interval={longest} ms",
        header.app, header.sprites, report.verdict
    )
}

/// The highest sprite count of one app below which (and at which) no run fails: counts are taken in
/// rising order and the walk stops at the first one that does not pass (a too-short run stops it too).
/// `None` when the lowest count already does not pass or `runs` has none.
pub fn highest_clean_count(runs: &[(u32, Verdict)]) -> Option<u32> {
    let mut sorted: Vec<(u32, Verdict)> = runs.to_vec();
    sorted.sort_by_key(|r| r.0);
    let mut best = None;
    for (count, verdict) in sorted {
        if verdict != Verdict::Pass {
            break;
        }
        best = Some(count);
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "# plodo-frames v1 app=rune-p3 sprites=300 width=1920 height=1080 scale=1";

    /// Frame times for `secs` seconds at `hz`, starting at `t0` ms.
    fn steady(hz: f64, secs: f64, t0: f64) -> Vec<f64> {
        let n = (secs * hz) as usize;
        (0..=n).map(|i| t0 + i as f64 * 1000.0 / hz).collect()
    }

    fn rec(frames: Vec<f64>) -> Recording {
        Recording {
            header: Header {
                app: "rune-p3".into(),
                sprites: 300,
                width: 1920.0,
                height: 1080.0,
                scale: 1.0,
            },
            frames_ms: frames,
        }
    }

    fn text_of(frames: &[f64]) -> String {
        let mut s = format!("{HEADER}\n");
        for t in frames {
            s.push_str(&format!("{t}\n"));
        }
        s
    }

    #[test]
    fn perfect_60_hz_passes() {
        let r = check(&rec(steady(60.0, 40.0, 100.0)), &Rule::new(60.0));
        assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
        assert!(r.worst_window.unwrap() >= 59);
        assert!(r.longest_interval_ms.unwrap() < 17.0);
    }

    /// A 60 Hz run in which the whole second [10 s, 11 s) holds `n` evenly spaced frames, so a short
    /// count does not by itself make a long gap.
    fn with_second_of(n: usize) -> Recording {
        let mut f: Vec<f64> = steady(60.0, 40.0, 0.0)
            .into_iter()
            .filter(|t| !(10_000.0..11_000.0).contains(t))
            .collect();
        f.extend((0..n).map(|i| 10_000.0 + i as f64 * 1000.0 / n as f64));
        f.sort_by(f64::total_cmp);
        rec(f)
    }

    #[test]
    fn one_missing_frame_in_a_second_passes() {
        let r = check(&with_second_of(59), &Rule::new(60.0));
        assert_eq!(r.worst_window, Some(59));
        assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
    }

    #[test]
    fn two_missing_frames_in_a_second_fail() {
        let r = check(&with_second_of(58), &Rule::new(60.0));
        assert_eq!(r.worst_window, Some(58));
        assert_eq!(r.verdict, Verdict::Fail);
    }

    #[test]
    fn a_dropped_frame_from_a_perfect_grid_fails_the_interval_rule() {
        // 59 frames in the window, but one gap of 33 ms > 25 ms: the second criterion catches it
        let mut f = steady(60.0, 40.0, 0.0);
        let i = f.iter().position(|t| *t >= 10_000.0).unwrap();
        f.remove(i);
        let r = check(&rec(f), &Rule::new(60.0));
        assert_eq!(r.worst_window, Some(59));
        assert_eq!(r.verdict, Verdict::Fail);
    }

    /// A 60 Hz run in which the interval before the frame at 10 s is `gap` ms; the later frames shift.
    fn with_gap(gap: f64) -> Recording {
        let mut f = steady(60.0, 40.0, 0.0);
        let i = f.iter().position(|t| *t >= 10_000.0).unwrap();
        let shift = gap - (f[i] - f[i - 1]);
        for t in f.iter_mut().skip(i) {
            *t += shift;
        }
        rec(f)
    }

    #[test]
    fn interval_of_26_ms_fails_and_24_ms_passes() {
        let long = check(&with_gap(26.0), &Rule::new(60.0));
        assert_eq!(long.verdict, Verdict::Fail, "{long:?}");
        assert!(long.longest_interval_ms.unwrap() > 25.0);
        // 24 ms is below 1.5 x 16.667 = 25 ms
        let ok = check(&with_gap(24.0), &Rule::new(60.0));
        assert_eq!(ok.verdict, Verdict::Pass, "{ok:?}");
    }

    #[test]
    fn works_at_120_hz() {
        let r = check(&rec(steady(120.0, 40.0, 0.0)), &Rule::new(120.0));
        assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
        assert!(r.worst_window.unwrap() >= 119);
        // the same 60 Hz run does not pass against a 120 Hz display
        let slow = check(&rec(steady(60.0, 40.0, 0.0)), &Rule::new(120.0));
        assert_eq!(slow.verdict, Verdict::Fail);
    }

    #[test]
    fn too_short_is_neither_pass_nor_fail() {
        let r = check(&rec(steady(60.0, 34.0, 0.0)), &Rule::new(60.0));
        assert_eq!(r.verdict, Verdict::TooShort);
        assert_eq!(r.worst_window, None);
        // a ruined short file is still too short
        let r = check(&rec(steady(10.0, 20.0, 0.0)), &Rule::new(60.0));
        assert_eq!(r.verdict, Verdict::TooShort);
        assert_eq!(
            check(&rec(vec![]), &Rule::new(60.0)).verdict,
            Verdict::TooShort
        );
    }

    #[test]
    fn warm_up_frames_do_not_count() {
        // a stutter in the first 4 s, then a perfect run
        let mut f: Vec<f64> = (0..10).map(|i| i as f64 * 400.0).collect();
        f.extend(steady(60.0, 40.0, 4000.0));
        let r = check(&rec(f), &Rule::new(60.0));
        assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
    }

    #[test]
    fn parses_header_and_frames() {
        let r = parse(&text_of(&[0.0, 16.7, 33.4])).unwrap();
        assert_eq!(r.header.app, "rune-p3");
        assert_eq!(r.header.sprites, 300);
        assert_eq!(r.header.width, 1920.0);
        assert_eq!(r.frames_ms, vec![0.0, 16.7, 33.4]);
    }

    #[test]
    fn parses_the_baseline_header() {
        let r = parse("# plodo-frames v1 app=electron-baseline sprites=150 width=3840 height=2160 scale=2\n1000.5\n1017.2\n\n").unwrap();
        assert_eq!(r.header.app, "electron-baseline");
        assert_eq!(r.header.scale, 2.0);
        assert_eq!(r.frames_ms, vec![1000.5, 1017.2]);
    }

    #[test]
    fn a_bad_line_names_its_line_number() {
        let e = parse(&format!("{HEADER}\n1.0\n2.0\nabc\n5.0\n")).unwrap_err();
        assert_eq!(e.line, 4);
        assert!(e.to_string().starts_with("line 4:"), "{e}");
        let e = parse(&format!("{HEADER}\n5.0\n4.0\n")).unwrap_err();
        assert_eq!(e.line, 3);
        let e = parse(&format!("{HEADER}\n1.0\nNaN\n")).unwrap_err();
        assert_eq!(e.line, 3);
    }

    #[test]
    fn a_bad_header_is_line_one() {
        assert_eq!(parse("").unwrap_err().line, 1);
        assert_eq!(parse("1.0\n2.0\n").unwrap_err().line, 1);
        assert_eq!(
            parse("# plodo-frames v2 app=x sprites=1 width=1 height=1 scale=1\n")
                .unwrap_err()
                .line,
            1
        );
        assert_eq!(
            parse("# plodo-frames v1 app=x sprites=1 width=1 height=1\n")
                .unwrap_err()
                .line,
            1
        );
        assert_eq!(
            parse("# plodo-frames v1 app=x sprites=many width=1 height=1 scale=1\n")
                .unwrap_err()
                .line,
            1
        );
    }

    #[test]
    fn line_format_matches_the_spec() {
        let r = rec(steady(60.0, 40.0, 0.0));
        let report = check(&r, &Rule::new(60.0));
        let line = format_line("frames-300.txt", &r.header, &report);
        assert!(
            line.starts_with("frames-300.txt app=rune-p3 sprites=300 PASS worst-window="),
            "{line}"
        );
        assert!(line.contains(" frames longest-interval="), "{line}");
        let short = Report {
            verdict: Verdict::TooShort,
            worst_window: None,
            longest_interval_ms: None,
        };
        assert!(format_line("x", &r.header, &short).contains("TOO-SHORT worst-window=- frames"));
    }

    #[test]
    fn counts_100_to_400_where_300_fails_and_350_passes() {
        let runs = [
            (100, Verdict::Pass),
            (150, Verdict::Pass),
            (200, Verdict::Pass),
            (250, Verdict::Pass),
            (300, Verdict::Fail),
            (350, Verdict::Pass),
            (400, Verdict::Fail),
        ];
        assert_eq!(highest_clean_count(&runs), Some(250));
        let mut shuffled = runs;
        shuffled.reverse();
        assert_eq!(highest_clean_count(&shuffled), Some(250));
        assert_eq!(
            highest_clean_count(&[(100, Verdict::Fail), (150, Verdict::Pass)]),
            None
        );
        assert_eq!(highest_clean_count(&[]), None);
        assert_eq!(
            highest_clean_count(&[(100, Verdict::Pass), (150, Verdict::TooShort)]),
            Some(100)
        );
    }
}
