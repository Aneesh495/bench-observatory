use bo_domain::{BackendKind, FinishReason, ModelSubjectConfig};
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use serde_json::json;

use crate::local_solver::LocalSolveResult;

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
    None
}

#[allow(dead_code)]
pub fn deterministic_json_fallback(
    key: &str,
    subject: &ModelSubjectConfig,
    rng: &mut ChaCha8Rng,
    prompt_tokens: u64,
) -> LocalSolveResult {
    let raw = match subject.backend {
        BackendKind::DeterministicBaseline => json!({ "key": key }).to_string(),
        BackendKind::LocalSynthFast if rng.random::<f64>() >= 0.7 => {
            json!({ "key": key }).to_string()
        }
        _ => json!({ "key": key }).to_string(),
    };
    LocalSolveResult {
        raw_response: raw,
        generated_files: vec![],
        unified_patch: None,
        claimed_status: None,
        self_reported_tests_passed: None,
        finish_reason: FinishReason::Stop,
        prompt_tokens,
        completion_tokens: 16,
    }
}
