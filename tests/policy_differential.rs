//! Deterministic differential sweep: a pseudo-random stream of `FC1` requests
//! (ASCII only) answered by the in-process Rust twin, the twin binary and the
//! Rattle binary; every answer must be byte-identical.

use free_council::policy;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const STATUSES: &[&str] = &[
    "200", "400", "401", "402", "403", "404", "408", "418", "429", "500", "502", "599", "600", "0", "none", "abc",
    "-1", "65536",
];
const FLAGS: &[&str] = &["0", "1", "2", ""];
const VERDICTS: &[&str] = &["done", "continue", "none", "DONE", "maybe", ""];
const NUMBERS: &[&str] = &["0", "1", "2", "3", "5", "99", "100", "249", "250", "1000", "x", ""];
const SEAT_NAMES: &[&str] = &["zenith", "ZENITH", "Zenith AI", "openrouter", "OpenRouter", "groq", "nope", "", "a b"];
const TASKS: &[&str] = &["do x", "answer the cost", "fix a: b", "", "x", "first", "irst"];
const GAP_TEXTS: &[&str] = &["missing cost", "one", "none", "n/a", ""];
const ANSWER_LINES: &[&str] = &[
    "Final synthesis.",
    "Answer.",
    "",
    "VERDICT: DONE",
    "VERDICT: CONTINUE",
    "## VERDICT: **DONE**",
    "verdict: continue",
    "VERDICT:DONE",
    "VERDICT: MAYBE",
    "  VERDICT: DONE!",
    "GAPS:",
    "GAPS: one; two",
    "GAPS: none",
    "GAPS: - a; - b; N/A",
    "gaps: foo",
    "NEXT:",
    "NEXT: alpha: do it",
    "NEXT: alpha - do it; beta: x",
    "NEXT: none",
    "next: alpha: x",
    "- bullet",
    "1. numbered",
    "2) paren",
    "* star",
    "plain line",
];

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n
    }

    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[self.below(xs.len())]
    }
}

fn hex(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn pairs(items: &[(&str, &str)]) -> String {
    items.iter().map(|(a, b)| format!("{}={}", hex(a), hex(b))).collect::<Vec<_>>().join(",")
}

fn answer(rng: &mut Lcg) -> String {
    let n = rng.below(7);
    let mut lines: Vec<&str> = Vec::new();
    for _ in 0..n {
        lines.push(rng.pick(ANSWER_LINES));
    }
    lines.join("\n")
}

fn seats(rng: &mut Lcg) -> Vec<(&'static str, &'static str)> {
    let n = rng.below(4);
    let pool =
        [("zenith", "Zenith AI"), ("openrouter", "OpenRouter"), ("groq", "Groq"), ("cf", "Cloudflare Workers AI")];
    let mut out = Vec::new();
    for _ in 0..n {
        out.push(pool[rng.below(pool.len())]);
    }
    out
}

fn selected(rng: &mut Lcg) -> String {
    let n = rng.below(5);
    let mut parts: Vec<String> = Vec::new();
    for _ in 0..n {
        parts.push(format!("{}:{}", rng.below(5), rng.below(2)));
    }
    parts.join(",")
}

fn next_pairs(rng: &mut Lcg) -> Vec<(&'static str, &'static str)> {
    let n = rng.below(4);
    let mut out = Vec::new();
    for _ in 0..n {
        out.push((rng.pick(SEAT_NAMES), rng.pick(TASKS)));
    }
    out
}

fn gaps(rng: &mut Lcg) -> Vec<&'static str> {
    let n = rng.below(3);
    let mut out = Vec::new();
    for _ in 0..n {
        out.push(rng.pick(GAP_TEXTS));
    }
    out
}

fn gen(rng: &mut Lcg, i: usize) -> String {
    let template = if i & 7 == 0 {
        match (i / 8) % 8 {
            0 => format!("FC1\tretryable\t{}\t{}", rng.pick(FLAGS), rng.pick(STATUSES)),
            1 => format!(
                "FC1\tnext_model\t{}\t{}\t{}\t{}\t{}",
                rng.pick(NUMBERS),
                rng.pick(NUMBERS),
                rng.pick(NUMBERS),
                rng.pick(FLAGS),
                rng.pick(NUMBERS)
            ),
            2 => format!(
                "FC1\tstop\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                rng.pick(FLAGS),
                rng.pick(FLAGS),
                rng.pick(FLAGS),
                rng.pick(VERDICTS),
                rng.pick(FLAGS),
                rng.pick(NUMBERS),
                rng.pick(NUMBERS),
                rng.pick(NUMBERS),
                rng.pick(NUMBERS)
            ),
            3 => format!("FC1\tverdict\t{}", hex(answer(rng).as_str())),
            4 => format!(
                "FC1\tselect\t{}\t{}\t{}\t{}",
                pairs(seats(rng).as_slice()),
                selected(rng),
                pairs(next_pairs(rng).as_slice()),
                gaps(rng).iter().map(|g| hex(g)).collect::<Vec<_>>().join(",")
            ),
            5 => format!("FC1\tverdict\t{}", rng.pick(&["", "abc", "ff", "zz", "00"])),
            6 => format!(
                "FC1\tselect\t{}\t{}\t{}\t{}",
                pairs(seats(rng).as_slice()),
                selected(rng),
                pairs(next_pairs(rng).as_slice()),
                ""
            ),
            _ => format!("FC1\tretryable\t0\t{}", rng.pick(STATUSES)),
        }
    } else {
        match rng.below(6) {
            0 => format!("FC1\tretryable\t{}\t{}", rng.pick(FLAGS), rng.pick(STATUSES)),
            1 => format!(
                "FC1\tnext_model\t{}\t{}\t{}\t{}\t{}",
                rng.below(6),
                rng.below(6),
                rng.below(6),
                rng.below(2),
                rng.pick(NUMBERS)
            ),
            2 => format!(
                "FC1\tstop\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                rng.below(2),
                rng.below(2),
                rng.below(2),
                rng.pick(VERDICTS),
                rng.below(2),
                rng.below(5),
                rng.below(5),
                rng.pick(NUMBERS),
                rng.pick(NUMBERS)
            ),
            3 => format!("FC1\tverdict\t{}", hex(answer(rng).as_str())),
            4 => format!(
                "FC1\tselect\t{}\t{}\t{}\t{}",
                pairs(seats(rng).as_slice()),
                selected(rng),
                pairs(next_pairs(rng).as_slice()),
                gaps(rng).iter().map(|g| hex(g)).collect::<Vec<_>>().join(",")
            ),
            _ => format!("FC1\tverdict\t{}", rng.pick(&["", "abc", "ff", "zz", "00", "41"])),
        }
    };
    format!("{template}\n")
}

fn rattle_bin() -> Option<String> {
    if let Ok(p) = std::env::var("FREE_COUNCIL_POLICY_RATTLE_BIN") {
        if !p.is_empty() {
            return Some(p);
        }
    }
    let default = concat!(env!("CARGO_MANIFEST_DIR"), "/rattle/build/free-council-policy-rattle");
    if Path::new(default).exists() {
        Some(default.to_string())
    } else {
        None
    }
}

fn run_bin(path: &str, input: &[u8]) -> String {
    let mut child = Command::new(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("spawn {path}: {e}"));
    child.stdin.as_mut().expect("stdin").write_all(input).expect("write stdin");
    let out = child.wait_with_output().expect("wait");
    assert_eq!(out.status.code(), Some(0), "{path} exit status");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn randomized_sweep_agrees() {
    let required = std::env::var("FREE_COUNCIL_POLICY_REQUIRE_RATTLE").is_ok();
    let rattle = rattle_bin();
    if required {
        assert!(rattle.is_some(), "FREE_COUNCIL_POLICY_REQUIRE_RATTLE set but no Rattle binary found");
    }
    let twin_bin = std::env::var("FREE_COUNCIL_POLICY_TWIN_BIN").ok().filter(|p| !p.is_empty());
    if rattle.is_none() {
        eprintln!("differential sweep: no Rattle binary; twin in-process only");
    }
    let mut rng = Lcg(0x9e3779b97f4a7c15);
    let cases = 1200usize;
    for i in 0..cases {
        let req = gen(&mut rng, i);
        assert!(req.is_ascii(), "generator emits ASCII only");
        let twin = policy::respond_bytes(req.as_bytes());
        if let Some(p) = &rattle {
            let r = run_bin(p, req.as_bytes());
            assert_eq!(r, twin, "rattle mismatch on {req:?}");
        }
        if let Some(p) = &twin_bin {
            let t = run_bin(p, req.as_bytes());
            assert_eq!(t, twin, "twin binary mismatch on {req:?}");
        }
    }
    eprintln!("differential sweep: {cases} cases; rattle={} twin_bin={}", rattle.is_some(), twin_bin.is_some());
}
