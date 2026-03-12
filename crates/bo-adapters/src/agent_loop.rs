use bo_domain::SandboxOutcome;
use serde::{Deserialize, Serialize};

/// Structured diagnostic extracted from a failing Python or Node.js test run
/// to drive bounded repair iterations inside the repo-scoped agent loop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TracebackDiagnostic {
    pub error_type: String,
    pub failing_file: Option<String>,
    pub failing_line: Option<usize>,
    pub summary: String,
}

/// Parses stderr/stdout from `run_visible_tests` into a concise structured diagnostic.
pub fn parse_test_diagnostic(outcome: &SandboxOutcome) -> Option<TracebackDiagnostic> {
    if outcome.exit_code == Some(0) && !outcome.timed_out {
        return None;
    }
    if outcome.timed_out {
        return Some(TracebackDiagnostic {
            error_type: "Timeout".to_string(),
            failing_file: None,
            failing_line: None,
            summary: format!("exceeded {}ms wall limit", outcome.wall_time_ms),
        });
    }
    let combined = format!("{}\n{}", outcome.stderr, outcome.stdout);
    let mut error_type = "RuntimeError".to_string();
    let mut failing_file = None;
    let mut failing_line = None;
    let mut summary = String::new();

    for line in combined.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("File \"")
            && let Some((f, after)) = rest.split_once("\", line ")
        {
            failing_file = Some(f.to_string());
            if let Some(num_s) = after.split(',').next() {
                failing_line = num_s.trim().parse::<usize>().ok();
            }
        }
        if trimmed.contains("AssertionError")
            || trimmed.contains("ValueError")
            || trimmed.contains("KeyError")
            || trimmed.contains("SyntaxError")
            || trimmed.contains("TypeError")
            || trimmed.contains("ReferenceError")
        {
            error_type = trimmed
                .split(':')
                .next()
                .unwrap_or("Error")
                .trim()
                .to_string();
            summary = trimmed.to_string();
        }
    }

    if summary.is_empty() {
        summary = combined
            .lines()
            .rfind(|l| !l.trim().is_empty())
            .unwrap_or("test failed with non-zero exit")
            .trim()
            .to_string();
    }

    Some(TracebackDiagnostic {
        error_type,
        failing_file,
        failing_line,
        summary,
    })
}
