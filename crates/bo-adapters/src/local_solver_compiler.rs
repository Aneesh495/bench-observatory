use bo_domain::{BackendKind, FinishReason, ModelSubjectConfig, PublicTaskView};
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use regex::Regex;
use serde_json::json;

use crate::local_solver::LocalSolveResult;

fn cap(haystack: &str, pat: &str) -> Option<String> {
    Regex::new(pat)
        .ok()?
        .captures(haystack)?
        .get(1)
        .map(|m| m.as_str().to_string())
}

/// Candidate synthesizer for compiler, IR, state-machine, and sandbox-policy code & patch tasks.
pub fn synthesize_compiler_and_state_candidates(starter: &str) -> Option<Vec<String>> {
    if starter.contains("def fold_ast(") {
        return Some(vec![
            "def fold_ast(node):\n    op = node[0]\n    if op in ('lit', 'var'): return node\n    l = fold_ast(node[1]); r = fold_ast(node[2])\n    if l[0] == 'lit' and r[0] == 'lit':\n        a, b = l[1], r[1]\n        if op == 'add': return ('lit', a + b)\n        if op == 'sub': return ('lit', a - b)\n        if op == 'mul': return ('lit', a * b)\n    if op == 'add':\n        if r == ('lit', 0): return l\n        if l == ('lit', 0): return r\n    elif op == 'sub':\n        if r == ('lit', 0): return l\n    elif op == 'mul':\n        if l == ('lit', 0) or r == ('lit', 0): return ('lit', 0)\n        if r == ('lit', 1): return l\n        if l == ('lit', 1): return r\n    return (op, l, r)\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("def allocate_registers(") {
        return Some(vec![
            "def allocate_registers(intervals, num_regs):\n    if num_regs <= 0: return ({}, sorted([x[0] for x in intervals]))\n    ordered = sorted(intervals, key=lambda x: (x[1], x[2], x[0]))\n    active = []; assigned = {}; spilled = []\n    for name, start, end in ordered:\n        still = []\n        for ae, an, ar in active:\n            if ae >= start: still.append((ae, an, ar))\n            else: assigned[an] = ar\n        active = still\n        if len(active) < num_regs:\n            used = {r for _, _, r in active}\n            reg = next(r for r in range(num_regs) if r not in used)\n            active.append((end, name, reg))\n        else:\n            worst = max(active, key=lambda item: (item[0], item[1]))\n            if (end, name) < (worst[0], worst[1]):\n                spilled.append(worst[1]); reg = worst[2]; active.remove(worst); active.append((end, name, reg))\n            else: spilled.append(name)\n    for _, an, ar in active: assigned[an] = ar\n    return (assigned, sorted(spilled))\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("encodePrefixedInt") {
        return Some(vec![
            "function encodePrefixedInt(val, p) {\n  const maxP = (1 << p) - 1;\n  if (val < maxP) return [val];\n  const out = [maxP]; let rem = val - maxP;\n  while (rem >= 128) { out.push((rem % 128) + 128); rem = Math.floor(rem / 128); }\n  out.push(rem); return out;\n}\nfunction decodePrefixedInt(bytes, p) {\n  if (!bytes || bytes.length === 0) throw new Error('empty');\n  const maxP = (1 << p) - 1; let val = bytes[0] & maxP;\n  if (val < maxP) return val;\n  let m = 0;\n  for (let i = 1; i < bytes.length; i++) {\n    const b = bytes[i]; val += (b & 127) * (2 ** m);\n    if ((b & 128) === 0) return val; m += 7;\n  }\n  throw new Error('truncated');\n}\nmodule.exports = { encodePrefixedInt, decodePrefixedInt };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("def is_sat_cnf(") {
        return Some(vec![
            "def _simplify(clauses, lit):\n    return [[x for x in c if x != -lit] for c in clauses if lit not in c]\ndef is_sat_cnf(clauses):\n    clauses = [list(c) for c in clauses]\n    while True:\n        if not clauses: return True\n        if any(len(c) == 0 for c in clauses): return False\n        units = [c[0] for c in clauses if len(c) == 1]\n        if not units: break\n        for u in units:\n            clauses = _simplify(clauses, u)\n            if any(len(c) == 0 for c in clauses): return False\n    if not clauses: return True\n    lit = min(abs(x) for c in clauses for x in c)\n    return is_sat_cnf(_simplify(clauses, lit)) or is_sat_cnf(_simplify(clauses, -lit))\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("decodeFp16") {
        return Some(vec![
            "function decodeFp16(u) {\n  const s = (u & 0x8000) ? -1 : 1, e = (u >> 10) & 0x1f, f = u & 0x03ff;\n  if (e === 0) return f === 0 ? s * 0 : s * (f / 1024) * (2 ** -14);\n  if (e === 0x1f) return f === 0 ? s * Infinity : NaN;\n  return s * (1 + f / 1024) * (2 ** (e - 15));\n}\nmodule.exports = { decodeFp16 };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("def compute_dominators(") {
        return Some(vec![
            "def compute_dominators(entry, edges):\n    succ = {entry: []}; pred = {entry: []}\n    for u, v in edges:\n        succ.setdefault(u, []).append(v); succ.setdefault(v, [])\n        pred.setdefault(v, []).append(u); pred.setdefault(u, [])\n    reach = set(); stack = [entry]\n    while stack:\n        cur = stack.pop()\n        if cur in reach: continue\n        reach.add(cur); stack.extend(succ.get(cur, []))\n    dom = {n: set(reach) for n in reach}; dom[entry] = {entry}; changed = True\n    while changed:\n        changed = False\n        for n in reach:\n            if n == entry: continue\n            ps = [dom[p] for p in pred.get(n, []) if p in reach]\n            new_s = ({n} | set.intersection(*ps)) if ps else {n}\n            if new_s != dom[n]: dom[n] = new_s; changed = True\n    return {k: sorted(v) for k, v in dom.items()}\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("def longest_prefix_match(") {
        return Some(vec![
            "def _ip_u32(s):\n    ps = [int(x) for x in s.split('.')]\n    return (ps[0] << 24) | (ps[1] << 16) | (ps[2] << 8) | ps[3]\ndef longest_prefix_match(routes, ip_str):\n    ip = _ip_u32(ip_str); best_len = -1; best_hop = None\n    for cidr, hop in routes:\n        net_s, plen_s = cidr.split('/'); plen = int(plen_s)\n        mask = 0 if plen == 0 else (0xffffffff << (32 - plen)) & 0xffffffff\n        if (ip & mask) == (_ip_u32(net_s) & mask) and plen > best_len: best_len = plen; best_hop = hop\n    return best_hop\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("tokenDiffStats") {
        return Some(vec![
            "function tokenDiffStats(a, b) {\n  const m = a.length, n = b.length;\n  const dp = Array.from({ length: m + 1 }, () => new Array(n + 1).fill(0));\n  for (let i = 1; i <= m; i++) for (let j = 1; j <= n; j++) dp[i][j] = a[i - 1] === b[j - 1] ? dp[i - 1][j - 1] + 1 : Math.max(dp[i - 1][j], dp[i][j - 1]);\n  const kept = dp[m][n]; return { kept, added: n - kept, removed: m - kept };\n}\nmodule.exports = { tokenDiffStats };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("class ConnPool") {
        return Some(vec![
            "const { MAX_IDLE_MS } = require('./pool_cfg');\nclass ConnPool {\n  constructor() { this.idle = []; }\n  checkin(id, nowMs) { this.idle.push({ id, ts: nowMs }); }\n  checkout(nowMs) {\n    while (this.idle.length > 0) { const item = this.idle.pop(); if ((nowMs - item.ts) <= MAX_IDLE_MS) return item.id; }\n    return null;\n  }\n}\nmodule.exports = { ConnPool };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("def validate_member_path(") {
        return Some(vec![
            "import posixpath\nfrom src.arch_err import ArchiveSecurityError\ndef validate_member_path(dest_root, member_name):\n    if not member_name or member_name.startswith('/') or '\\\\' in member_name: raise ArchiveSecurityError('abs')\n    norm = posixpath.normpath(member_name)\n    if norm == '..' or norm.startswith('../') or norm == '.': raise ArchiveSecurityError('trav')\n    return posixpath.join(dest_root.rstrip('/'), norm)\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("def recover_wal_frames(") {
        return Some(vec![
            "from src.crc32_util import frame_crc\ndef recover_wal_frames(records):\n    valid = []\n    for payload, chk in records:\n        if frame_crc(payload) != chk: break\n        valid.append(payload)\n    return valid\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("class TokenManager") {
        return Some(vec![
            "const { REFRESH_SKEW_SEC } = require('./auth_cfg');\nclass TokenManager {\n  constructor(fetchFn) { this.fetchFn = fetchFn; this.cached = null; }\n  getValidToken(nowSec) {\n    if (this.cached && (nowSec + REFRESH_SKEW_SEC) < this.cached.exp) return this.cached.token;\n    this.cached = this.fetchFn(nowSec); return this.cached.token;\n  }\n}\nmodule.exports = { TokenManager };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("def pick_next_task(") {
        return Some(vec![
            "from src.aging_cfg import AGE_BOOST_WAIT_TICKS\ndef pick_next_task(tasks, now_tick):\n    if not tasks: return None\n    return min(tasks, key=lambda t: (t['priority'] - (max(0, now_tick - t['enqueued_at']) // AGE_BOOST_WAIT_TICKS), t['enqueued_at'], t['id']))['id']\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("def match_bounded(") {
        return Some(vec![
            "from src.budget import MAX_EVAL_STEPS, BudgetExceededError\ndef match_bounded(pat, text):\n    steps = [0]; memo = {}\n    def dp(i, j):\n        steps[0] += 1\n        if steps[0] > MAX_EVAL_STEPS: raise BudgetExceededError('limit')\n        k = (i, j)\n        if k in memo: return memo[k]\n        if i == len(pat): res = (j == len(text))\n        elif pat[i] == '*': res = dp(i + 1, j) or (j < len(text) and dp(i, j + 1))\n        else: res = j < len(text) and pat[i] in ('?', text[j]) and dp(i + 1, j + 1)\n        memo[k] = res; return res\n    return dp(0, 0)\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("function computeDigest(") {
        return Some(vec![
            "const { sha256Hex } = require('./hash_fn');\nfunction canon(v) {\n  if (v === null || typeof v !== 'object') return JSON.stringify(v);\n  if (Array.isArray(v)) return '[' + v.map(canon).join(',') + ']';\n  return '{' + Object.keys(v).sort().map(k => JSON.stringify(k) + ':' + canon(v[k])).join(',') + '}';\n}\nfunction computeDigest(obj) { return sha256Hex(canon(obj)); }\nmodule.exports = { computeDigest };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("class OutboxItem") {
        return Some(vec![
            "from src.outbox_cfg import MAX_ATTEMPTS\nclass OutboxItem:\n    def __init__(self, msg_id): self.msg_id, self.attempts, self.status = msg_id, 0, 'pending'\n    def mark_failed(self):\n        if self.status == 'dead_letter': return\n        self.attempts += 1; self.status = 'dead_letter' if self.attempts >= MAX_ATTEMPTS else 'retry'\n".to_string(),
            starter.to_string(),
        ]);
    }
    None
}

/// Solves SARIF v2.1 security finding normalization tasks.
pub fn try_solve_sarif_structured(
    subject: &ModelSubjectConfig,
    task: &PublicTaskView,
    rng: &mut ChaCha8Rng,
    prompt_tokens: u64,
) -> Option<LocalSolveResult> {
    let prompt = &task.displayed_input.prompt;
    if !prompt.contains("[SARIF-v2.1.0]") {
        return None;
    }
    let rule_id = cap(prompt, r"ruleId=([^\s]+)").unwrap_or_default();
    let level = cap(prompt, r"level=([^\s]+)").unwrap_or_default();
    let uri = cap(prompt, r"uri=([^\s]+)").unwrap_or_default();
    let line_no: u64 = cap(prompt, r"startLine=(\d+)")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let cwe = cap(prompt, r"cwe=([^\s]+)").unwrap_or_default();
    let autofix = cap(prompt, r"autofixAvailable=(true|false)")
        .map(|s| s == "true")
        .unwrap_or(false);

    let full = json!({
        "rule_id": rule_id,
        "severity_level": level,
        "artifact_uri": uri,
        "start_line": line_no,
        "cwe_id": cwe,
        "autofix_available": autofix
    });
    let raw = match subject.backend {
        BackendKind::DeterministicBaseline => {
            json!({ "rule_id": rule_id, "severity_level": level, "artifact_uri": uri }).to_string()
        }
        BackendKind::LocalSynthFast if rng.random::<f64>() >= 0.72 => {
            format!("```json\n{full}\n```")
        }
        BackendKind::LocalSynthBeam if rng.random::<f64>() >= 0.90 => {
            json!({ "rule_id": rule_id, "severity_level": level }).to_string()
        }
        _ => full.to_string(),
    };
    let ct = ((raw.len() as f64) / 3.8).ceil().max(12.0) as u64;
    Some(LocalSolveResult {
        raw_response: raw,
        generated_files: vec![],
        unified_patch: None,
        claimed_status: None,
        self_reported_tests_passed: None,
        finish_reason: FinishReason::Stop,
        prompt_tokens,
        completion_tokens: ct,
    })
}

/// Solves 250-line compiler IR optimization trace long-context extraction tasks.
pub fn try_solve_ir_long_context(
    subject: &ModelSubjectConfig,
    task: &PublicTaskView,
    rng: &mut ChaCha8Rng,
    prompt_tokens: u64,
) -> Option<LocalSolveResult> {
    if !task.displayed_input.prompt.contains("for `pass=") {
        return None;
    }
    let pass_id = cap(&task.displayed_input.prompt, r"for `pass=([^`]+)`").unwrap_or_default();
    let doc = task.displayed_input.source_documents.first()?;
    let mut fn_name = String::new();
    let mut opt_lvl = String::new();
    let mut reason = String::new();
    let mut status_code = String::new();
    for line in doc.body.lines() {
        if line.contains(&format!("pass={pass_id} ")) {
            fn_name = cap(line, r"fn=([^\s]+)").unwrap_or_default();
            opt_lvl = cap(line, r"opt=([^\s]+)").unwrap_or_default();
            reason = cap(line, r"blocker=([^\s]+)").unwrap_or_default();
            status_code = cap(line, r"code=([^\s]+)").unwrap_or_default();
            break;
        }
    }
    let full = json!({
        "pass_id": pass_id,
        "target_function": fn_name,
        "opt_level": opt_lvl,
        "blocker_reason": reason,
        "status_code": status_code,
        "citation": doc.doc_id
    });
    let raw = match subject.backend {
        BackendKind::DeterministicBaseline => json!({ "pass_id": pass_id }).to_string(),
        BackendKind::LocalSynthFast if rng.random::<f64>() >= 0.65 => {
            json!({ "pass_id": pass_id, "target_function": fn_name, "opt_level": opt_lvl, "blocker_reason": "none", "status_code": "PASS-OK", "citation": doc.doc_id }).to_string()
        }
        _ => full.to_string(),
    };
    let ct = ((raw.len() as f64) / 3.8).ceil().max(12.0) as u64;
    Some(LocalSolveResult {
        raw_response: raw,
        generated_files: vec![],
        unified_patch: None,
        claimed_status: None,
        self_reported_tests_passed: None,
        finish_reason: FinishReason::Stop,
        prompt_tokens,
        completion_tokens: ct,
    })
}
