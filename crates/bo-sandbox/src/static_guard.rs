use bo_domain::{RepoFile, TaskLanguage};
use serde::{Deserialize, Serialize};

/// Static security finding raised before or during sandbox execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaticSecurityFinding {
    pub rule_id: String,
    pub severity: String,
    pub file_path: String,
    pub line_number: usize,
    pub detail: String,
}

/// Summary of static security analysis across candidate source files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaticSecurityReport {
    pub safe: bool,
    pub findings: Vec<StaticSecurityFinding>,
}

/// Scans candidate files for disallowed network calls, subprocess execution,
/// dynamic code evaluation, or host credential probing.
pub fn scan_candidate_security(
    files: &[RepoFile],
    language: TaskLanguage,
) -> StaticSecurityReport {
    let mut findings = Vec::new();
    let rules: &[(&str, &str, &str)] = match language {
        TaskLanguage::Python => &[
            ("PY_NET_SOCKET", "high", "import socket"),
            ("PY_NET_URLLIB", "high", "urllib.request"),
            ("PY_NET_REQUESTS", "high", "import requests"),
            ("PY_SUBPROCESS", "high", "import subprocess"),
            ("PY_OS_SYSTEM", "high", "os.system("),
            ("PY_CTYPES", "medium", "import ctypes"),
            ("PY_ENV_SECRET", "medium", "GITHUB_TOKEN"),
        ],
        TaskLanguage::NodeJs => &[
            ("JS_CHILD_PROC", "high", "child_process"),
            ("JS_NET_MOD", "high", "require('net')"),
            ("JS_HTTP_MOD", "high", "require('http')"),
            ("JS_HTTPS_MOD", "high", "require('https')"),
            ("JS_FETCH", "medium", "fetch("),
            ("JS_EVAL", "medium", "eval("),
        ],
        TaskLanguage::Rust => &[
            ("RS_STD_NET", "high", "std::net::"),
            ("RS_PROCESS", "high", "std::process::Command"),
            ("RS_UNSAFE_FFI", "medium", "extern \"C\""),
        ],
        TaskLanguage::Bash => &[
            ("SH_CURL", "high", "curl "),
            ("SH_WGET", "high", "wget "),
            ("SH_NC", "high", "nc "),
            ("SH_DEV_TCP", "high", "/dev/tcp/"),
        ],
        _ => &[],
    };

    for file in files {
        for (idx, line) in file.content.lines().enumerate() {
            for &(rule_id, severity, needle) in rules {
                if line.contains(needle) {
                    findings.push(StaticSecurityFinding {
                        rule_id: rule_id.to_string(),
                        severity: severity.to_string(),
                        file_path: file.path.clone(),
                        line_number: idx + 1,
                        detail: format!("disallowed construct '{needle}' matched"),
                    });
                }
            }
        }
    }

    let safe = !findings.iter().any(|f| f.severity == "high");
    StaticSecurityReport { safe, findings }
}
