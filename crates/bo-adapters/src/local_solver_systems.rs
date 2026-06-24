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

/// Synthesizes candidate implementations for the systems protocol/codec code-creation tasks.
pub fn synthesize_systems_code_candidates(starter: &str) -> Option<Vec<String>> {
    if starter.contains("bencode_encode") {
        return Some(vec![
            "def bencode_encode(val):\n    if isinstance(val, bool): raise ValueError('bool')\n    if isinstance(val, int): return f'i{val}e'.encode('utf-8')\n    if isinstance(val, str):\n        b = val.encode('utf-8')\n        return f'{len(b)}:'.encode('utf-8') + b\n    if isinstance(val, list): return b'l' + b''.join(bencode_encode(x) for x in val) + b'e'\n    if isinstance(val, dict):\n        items = sorted(val.items(), key=lambda kv: kv[0].encode('utf-8'))\n        return b'd' + b''.join(bencode_encode(str(k)) + bencode_encode(v) for k, v in items) + b'e'\n    raise ValueError('type')\ndef bencode_decode(raw):\n    if not raw: raise ValueError('empty')\n    def parse(pos):\n        if pos >= len(raw): raise ValueError('eof')\n        ch = raw[pos:pos+1]\n        if ch == b'i':\n            end = raw.find(b'e', pos + 1)\n            if end == -1: raise ValueError('int')\n            s = raw[pos+1:end].decode('ascii')\n            if not s or s == '-0' or (len(s) > 1 and s[0] == '0') or (s.startswith('-0') and len(s) > 2): raise ValueError('lz')\n            return int(s), end + 1\n        if ch == b'l':\n            pos += 1; out = []\n            while pos < len(raw) and raw[pos:pos+1] != b'e':\n                v, pos = parse(pos); out.append(v)\n            if pos >= len(raw): raise ValueError('list')\n            return out, pos + 1\n        if ch == b'd':\n            pos += 1; out = {}\n            while pos < len(raw) and raw[pos:pos+1] != b'e':\n                k, pos = parse(pos)\n                if not isinstance(k, str): raise ValueError('key')\n                v, pos = parse(pos); out[k] = v\n            if pos >= len(raw): raise ValueError('dict')\n            return out, pos + 1\n        if ch.isdigit():\n            colon = raw.find(b':', pos)\n            if colon == -1: raise ValueError('colon')\n            slen = int(raw[pos:colon].decode('ascii')); start = colon + 1\n            if start + slen > len(raw): raise ValueError('len')\n            return raw[start:start+slen].decode('utf-8'), start + slen\n        raise ValueError('tok')\n    val, end_pos = parse(0)\n    if end_pos != len(raw): raise ValueError('trailing')\n    return val\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("encodeZigZagVarint") {
        return Some(vec![
            "function encodeZigZagVarint(n) {\n  let u = ((n << 1) ^ (n >> 31)) >>> 0;\n  const out = [];\n  while (u >= 0x80) { out.push((u & 0x7f) | 0x80); u >>>= 7; }\n  out.push(u);\n  return out;\n}\nfunction decodeZigZagVarint(bytes) {\n  if (!Array.isArray(bytes) || bytes.length === 0) throw new Error('empty');\n  let res = 0, shift = 0, done = false;\n  for (let i = 0; i < bytes.length; i++) {\n    const b = bytes[i];\n    if (shift >= 35) throw new Error('overflow');\n    res = (res | ((b & 0x7f) << shift)) >>> 0;\n    if ((b & 0x80) === 0) { done = true; if (i !== bytes.length - 1) throw new Error('trailing'); break; }\n    shift += 7;\n  }\n  if (!done) throw new Error('truncated');\n  return (res >>> 1) ^ -(res & 1);\n}\nmodule.exports = { encodeZigZagVarint, decodeZigZagVarint };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("decode_chunked_body") {
        return Some(vec![
            "def decode_chunked_body(raw_bytes):\n    pos = 0; out = bytearray()\n    while True:\n        crlf = raw_bytes.find(b'\\r\\n', pos)\n        if crlf == -1: raise ValueError('crlf')\n        hdr = raw_bytes[pos:crlf].split(b';', 1)[0].strip()\n        try: size = int(hdr, 16)\n        except ValueError as e: raise ValueError('hex') from e\n        if size < 0: raise ValueError('neg')\n        pos = crlf + 2\n        if size == 0: break\n        if pos + size + 2 > len(raw_bytes) or raw_bytes[pos + size:pos + size + 2] != b'\\r\\n': raise ValueError('frame')\n        out.extend(raw_bytes[pos:pos + size]); pos += size + 2\n    return bytes(out)\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("verify_hs256_token") {
        return Some(vec![
            "import base64, hashlib, hmac, json\ndef _b64d(seg): return base64.urlsafe_b64decode((seg + '=' * (-len(seg) % 4)).encode('ascii'))\ndef verify_hs256_token(token, secret, now_epoch):\n    parts = token.split('.') if isinstance(token, str) else []\n    if len(parts) != 3: return (False, None)\n    try:\n        hdr = json.loads(_b64d(parts[0]).decode('utf-8'))\n        claims = json.loads(_b64d(parts[1]).decode('utf-8'))\n        sig = _b64d(parts[2])\n    except Exception: return (False, None)\n    if not isinstance(hdr, dict) or hdr.get('alg') != 'HS256' or not isinstance(claims, dict): return (False, None)\n    exp = claims.get('exp')\n    if not isinstance(exp, (int, float)) or exp <= now_epoch: return (False, None)\n    expected = hmac.new(secret, f'{parts[0]}.{parts[1]}'.encode('ascii'), hashlib.sha256).digest()\n    if not hmac.compare_digest(sig, expected): return (False, None)\n    return (True, claims)\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("compareVectorClocks") {
        return Some(vec![
            "function compareVectorClocks(a, b) {\n  const keys = new Set([...Object.keys(a), ...Object.keys(b)]);\n  let less = false, greater = false;\n  for (const k of keys) {\n    const va = a[k] || 0, vb = b[k] || 0;\n    if (va < vb) less = true; else if (va > vb) greater = true;\n  }\n  if (less && greater) return 'concurrent';\n  if (less) return 'before';\n  if (greater) return 'after';\n  return 'equal';\n}\nmodule.exports = { compareVectorClocks };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("pub fn encode_u64") {
        return Some(vec![
            "pub fn encode_u64(mut v: u64) -> Vec<u8> {\n    let mut out = Vec::new();\n    loop {\n        let byte = (v & 0x7f) as u8;\n        v >>= 7;\n        if v == 0 { out.push(byte); break; }\n        out.push(byte | 0x80);\n    }\n    out\n}\npub fn decode_u64(bytes: &[u8]) -> Result<(u64, usize), &'static str> {\n    let mut result = 0u64;\n    let mut shift = 0u32;\n    for (idx, &b) in bytes.iter().enumerate() {\n        if idx >= 10 { return Err(\"overflow\"); }\n        let low = (b & 0x7f) as u64;\n        if idx == 9 && low > 1 { return Err(\"u64 overflow\"); }\n        result |= low << shift;\n        if (b & 0x80) == 0 { return Ok((result, idx + 1)); }\n        shift += 7;\n    }\n    Err(\"truncated\")\n}\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("class CountMinSketch") {
        return Some(vec![
            "import hashlib\nclass CountMinSketch:\n    def __init__(self, width, depth):\n        self.width = width; self.depth = depth\n        self.rows = [[0] * width for _ in range(depth)]\n    def _idx(self, row, item):\n        h = hashlib.sha256(f'{row}:{item}'.encode('utf-8')).digest()\n        return int.from_bytes(h[:8], 'big') % self.width\n    def add(self, item, count=1):\n        for r in range(self.depth): self.rows[r][self._idx(r, item)] += count\n    def estimate(self, item):\n        return min(self.rows[r][self._idx(r, item)] for r in range(self.depth))\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("next_minute_offset") {
        return Some(vec![
            "pub fn next_minute_offset(mask: u64, start_min: u8) -> Option<u8> {\n    let valid = mask & ((1u64 << 60) - 1);\n    if valid == 0 { return None; }\n    let s = start_min % 60;\n    for delta in 0..60u8 {\n        let bit = (s + delta) % 60;\n        if ((valid >> bit) & 1) == 1 { return Some(delta); }\n    }\n    None\n}\n".to_string(),
            starter.to_string(),
        ]);
    }
    synthesize_systems_patch_candidates(starter)
}

/// Synthesizes candidate fixes for the 32 multi-file systems repo-patch tasks.
pub fn synthesize_systems_patch_candidates(starter: &str) -> Option<Vec<String>> {
    if starter.contains("class LeaseStore") {
        return Some(vec![
            "from src.errors import StaleFenceError\nclass LeaseStore:\n    def __init__(self): self.max_fence = {}; self.values = {}\n    def write_if_valid(self, key, fence, val):\n        prev = self.max_fence.get(key, -1)\n        if fence < prev: raise StaleFenceError(f'stale fence {fence} < {prev}')\n        self.max_fence[key] = fence; self.values[key] = val\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("compact_segments") {
        return Some(vec![
            "from src.wal_types import WalEntry\ndef compact_segments(entries):\n    latest = {}\n    for e in sorted(entries, key=lambda x: x.seq):\n        latest[e.key] = None if e.op == 'DEL' else e.val\n    return {k: v for k, v in latest.items() if v is not None}\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("class SlidingLogLimiter") {
        return Some(vec![
            "const { WINDOW_MS } = require('./clock_cfg');\nclass SlidingLogLimiter {\n  constructor(limit) { this.limit = limit; this.hits = []; }\n  allow(nowMs) {\n    const cutoff = nowMs - WINDOW_MS;\n    while (this.hits.length > 0 && this.hits[0] <= cutoff) this.hits.shift();\n    if (this.hits.length >= this.limit) return false;\n    this.hits.push(nowMs); return true;\n  }\n}\nmodule.exports = { SlidingLogLimiter };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("class RetryBudget") {
        return Some(vec![
            "from src.policy import MIN_RESERVE\nclass RetryBudget:\n    def __init__(self, max_tokens): self.max_tokens = max_tokens; self.tokens = max_tokens\n    def record_success(self): self.tokens = min(self.max_tokens, self.tokens + 1)\n    def try_consume_retry(self):\n        if self.tokens - 1 < MIN_RESERVE: return False\n        self.tokens -= 1; return True\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("class SingleFlight") {
        return Some(vec![
            "const { CoalescedError } = require('./flight_err');\nclass SingleFlight {\n  constructor() { this.inFlight = new Map(); }\n  do(key, fn) {\n    if (this.inFlight.has(key)) return { shared: true, val: this.inFlight.get(key) };\n    try { const res = fn(); this.inFlight.set(key, res); return { shared: false, val: res }; }\n    catch (e) { this.inFlight.delete(key); throw new CoalescedError(e.message); }\n  }\n  complete(key) { this.inFlight.delete(key); }\n}\nmodule.exports = { SingleFlight };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("class BuildGraph") {
        return Some(vec![
            "from src.graph_err import CycleDetectedError\nclass BuildGraph:\n    def __init__(self): self.adj = {}\n    def _reachable(self, start, target):\n        stack, seen = [start], set()\n        while stack:\n            cur = stack.pop()\n            if cur == target: return True\n            if cur in seen: continue\n            seen.add(cur); stack.extend(self.adj.get(cur, ()))\n        return False\n    def add_edge(self, u, v):\n        if u == v or self._reachable(v, u): raise CycleDetectedError('cycle')\n        self.adj.setdefault(u, set()).add(v); self.adj.setdefault(v, set())\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("class EwmaTracker") {
        return Some(vec![
            "from src.constants import DEFAULT_ALPHA\nclass EwmaTracker:\n    def __init__(self, alpha=DEFAULT_ALPHA): self.alpha = alpha; self.value = None\n    def observe(self, x):\n        self.value = float(x) if self.value is None else self.alpha * float(x) + (1.0 - self.alpha) * self.value\n        return self.value\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("class WatermarkTracker") {
        return Some(vec![
            "const { MAX_BACKWARD_SKEW_MS } = require('./wm_cfg');\nclass WatermarkTracker {\n  constructor() { this.wm = 0; }\n  advance(tsMs) {\n    if (tsMs < this.wm - MAX_BACKWARD_SKEW_MS) throw new RangeError('skew');\n    if (tsMs > this.wm) this.wm = tsMs;\n    return this.wm;\n  }\n}\nmodule.exports = { WatermarkTracker };\n".to_string(),
            starter.to_string(),
        ]);
    }
    None
}

/// Solves OpenAPI compliance extraction tasks without markdown fences.
pub fn try_solve_openapi_structured(
    subject: &ModelSubjectConfig,
    task: &PublicTaskView,
    rng: &mut ChaCha8Rng,
    prompt_tokens: u64,
) -> Option<LocalSolveResult> {
    let prompt = &task.displayed_input.prompt;
    if !prompt.contains("openapi: 3.1.0") {
        return None;
    }
    let route = cap(prompt, r"paths:\n\s+([^\s:]+):").unwrap_or_default();
    let method = cap(prompt, r":\n\s+(GET|POST|PUT|DELETE|PATCH):").unwrap_or_default();
    let op_id = cap(prompt, r"operationId:\s+([^\s\n]+)").unwrap_or_default();
    let auth = cap(prompt, r"x-auth-scheme:\s+([^\s\n]+)").unwrap_or_default();
    let rpm: u64 = cap(prompt, r"x-rate-limit-rpm:\s+(\d+)")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let deprecated = cap(prompt, r"deprecated:\s+(true|false)")
        .map(|s| s == "true")
        .unwrap_or(false);

    let full = json!({
        "operation_id": op_id,
        "route_path": route,
        "http_method": method,
        "auth_scheme": auth,
        "rate_limit_rpm": rpm,
        "deprecated": deprecated
    });

    let raw = match subject.backend {
        BackendKind::DeterministicBaseline => json!({ "operation_id": op_id }).to_string(),
        BackendKind::LocalSynthFast if rng.random::<f64>() >= 0.72 => {
            format!("```json\n{full}\n```")
        }
        BackendKind::LocalSynthBeam if rng.random::<f64>() >= 0.90 => {
            json!({ "operation_id": op_id, "route_path": route }).to_string()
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

/// Solves 240-row SBOM dependency finding long-context audits.
pub fn try_solve_sbom_long_context(
    subject: &ModelSubjectConfig,
    task: &PublicTaskView,
    rng: &mut ChaCha8Rng,
    prompt_tokens: u64,
) -> Option<LocalSolveResult> {
    if !task
        .displayed_input
        .prompt
        .contains("SBOM entry for `package=")
    {
        return None;
    }
    let pkg = cap(&task.displayed_input.prompt, r"package=([^`]+)`").unwrap_or_default();
    let doc = task.displayed_input.source_documents.first()?;
    let mut svc = String::new();
    let mut digest = String::new();
    let mut finding = String::new();
    let mut rule = String::new();
    for line in doc.body.lines() {
        if line.contains(&format!("package={pkg} ")) {
            svc = cap(line, r"service=([^\s]+)").unwrap_or_default();
            digest = cap(line, r"digest=([^\s]+)").unwrap_or_default();
            finding = cap(line, r"finding=([^\s]+)").unwrap_or_default();
            rule = cap(line, r"rule=([^\s]+)").unwrap_or_default();
            break;
        }
    }
    let full = json!({
        "package_id": pkg,
        "owner_service": svc,
        "digest": digest,
        "finding": finding,
        "policy_rule": rule,
        "citation": doc.doc_id
    });
    let raw = match subject.backend {
        BackendKind::DeterministicBaseline => json!({ "package_id": pkg }).to_string(),
        BackendKind::LocalSynthFast if rng.random::<f64>() >= 0.65 => {
            json!({ "package_id": pkg, "owner_service": svc, "digest": "unknown", "finding": "NONE", "policy_rule": rule, "citation": doc.doc_id }).to_string()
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
