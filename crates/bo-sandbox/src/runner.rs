use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use bo_domain::{BoError, BoResult, ErrorCategory, ResourcePolicy, SandboxOutcome};

use crate::workspace::SandboxWorkspace;

/// Executes `command` inside `workspace` with stripped environment variables,
/// Unix `setrlimit` resource caps, process-group isolation, bounded stdout/stderr
/// capture, and wall-clock timeout enforcement.
pub fn execute_in_sandbox(
    workspace: &SandboxWorkspace,
    command: &[String],
    policy: &ResourcePolicy,
) -> BoResult<SandboxOutcome> {
    policy.validate()?;
    if command.is_empty() {
        return Err(BoError::Validation {
            field: "command".to_string(),
            message: "sandbox command cannot be empty".to_string(),
        });
    }

    let program = &command[0];
    let args = &command[1..];
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(workspace.root())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if !policy.allow_host_env {
        cmd.env_clear();
        let safe_path = std::env::var("PATH")
            .unwrap_or_else(|_| "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin".to_string());
        cmd.env("PATH", safe_path);
        cmd.env("HOME", workspace.root());
        cmd.env("TMPDIR", workspace.root());
        cmd.env("LANG", "C.UTF-8");
        cmd.env("LC_ALL", "C.UTF-8");
        cmd.env("PYTHONDONTWRITEBYTECODE", "1");
        cmd.env("PYTHONPATH", workspace.root());
        cmd.env(
            "BO_NETWORK",
            if policy.network_enabled {
                "enabled"
            } else {
                "disabled"
            },
        );
        if !policy.network_enabled {
            cmd.env("NO_PROXY", "*");
            cmd.env("HTTP_PROXY", "http://127.0.0.1:9");
            cmd.env("HTTPS_PROXY", "http://127.0.0.1:9");
        }
    }

    let cpu_secs = policy.cpu_time_secs;
    let fsize_bytes = 32_u64.saturating_mul(1024 * 1024);
    let nofile_cap: u64 = 256;

    // SAFETY: `pre_exec` runs in the forked child prior to `exec` using only async-signal-safe
    // `setpgid` and `setrlimit` syscalls.
    unsafe {
        cmd.pre_exec(move || {
            let _ = libc::setpgid(0, 0);
            let cpu_lim = libc::rlimit {
                rlim_cur: cpu_secs as libc::rlim_t,
                rlim_max: cpu_secs as libc::rlim_t,
            };
            libc::setrlimit(libc::RLIMIT_CPU, &cpu_lim);

            let fsize_lim = libc::rlimit {
                rlim_cur: fsize_bytes as libc::rlim_t,
                rlim_max: fsize_bytes as libc::rlim_t,
            };
            libc::setrlimit(libc::RLIMIT_FSIZE, &fsize_lim);

            let nofile_lim = libc::rlimit {
                rlim_cur: nofile_cap as libc::rlim_t,
                rlim_max: nofile_cap as libc::rlim_t,
            };
            libc::setrlimit(libc::RLIMIT_NOFILE, &nofile_lim);
            Ok(())
        });
    }

    let started = Instant::now();
    let mut child = cmd.spawn().map_err(|source| BoError::Io {
        context: format!("spawn sandbox command '{program}'"),
        source,
    })?;

    let child_pid = child.id() as libc::pid_t;
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let max_out = policy.max_stdout_bytes;
    let max_err = policy.max_stderr_bytes;

    let out_handle = std::thread::spawn(move || read_bounded(stdout_pipe, max_out));
    let err_handle = std::thread::spawn(move || read_bounded(stderr_pipe, max_err));

    let deadline = Duration::from_millis(policy.wall_timeout_ms);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if started.elapsed() >= deadline {
                    timed_out = true;
                    // SAFETY: `child_pid` was placed in its own process group in `pre_exec`.
                    unsafe {
                        libc::killpg(child_pid, libc::SIGKILL);
                    }
                    let _ = child.kill();
                    break child.wait().ok();
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => break None,
        }
    };

    let wall_time_ms = started.elapsed().as_millis() as u64;
    let (stdout, stdout_truncated) = out_handle.join().unwrap_or_default();
    let (stderr, stderr_truncated) = err_handle.join().unwrap_or_default();
    let exit_code = status.and_then(|s| s.code());

    let error_category = classify_sandbox_error(
        timed_out,
        exit_code,
        &stderr,
        policy.network_enabled,
    );

    Ok(SandboxOutcome {
        exit_code,
        timed_out,
        stdout_truncated,
        stderr_truncated,
        stdout,
        stderr,
        wall_time_ms,
        cpu_limit_secs: policy.cpu_time_secs,
        memory_limit_mb: policy.memory_limit_mb,
        network_enabled: policy.network_enabled,
        isolation_mode: if cfg!(target_os = "linux") {
            "unix_rlimit_pgroup_envclear".to_string()
        } else {
            "unix_rlimit_pgroup_envclear_portable".to_string()
        },
        error_category,
    })
}

fn read_bounded<R: Read>(mut reader: Option<R>, limit: usize) -> (String, bool) {
    let Some(ref mut r) = reader else {
        return (String::new(), false);
    };
    let mut captured = Vec::with_capacity(limit.min(8192));
    let mut truncated = false;
    let mut buf = [0u8; 4096];
    loop {
        match r.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if captured.len() < limit {
                    let take = (limit - captured.len()).min(n);
                    captured.extend_from_slice(&buf[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
            Err(_) => break,
        }
    }
    (String::from_utf8_lossy(&captured).to_string(), truncated)
}

fn classify_sandbox_error(
    timed_out: bool,
    exit_code: Option<i32>,
    stderr: &str,
    network_enabled: bool,
) -> ErrorCategory {
    if timed_out {
        return ErrorCategory::Timeout;
    }
    let lower = stderr.to_lowercase();
    if lower.contains("memoryerror") || lower.contains("out of memory") {
        return ErrorCategory::Oom;
    }
    if !network_enabled
        && (lower.contains("network is unreachable")
            || lower.contains("proxyerror")
            || lower.contains("connection refused")
            || lower.contains("bo_network=disabled"))
    {
        return ErrorCategory::NetworkBlocked;
    }
    if lower.contains("syntaxerror") || lower.contains("error[e") {
        return ErrorCategory::CompileError;
    }
    match exit_code {
        Some(0) => ErrorCategory::None,
        Some(_) => ErrorCategory::RuntimeError,
        None => ErrorCategory::EnvError,
    }
}
