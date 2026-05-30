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

/// Extended code-creation candidate synthesis for the 8 extra algorithmic templates.
pub fn synthesize_extra_code_candidates(starter: &str) -> Option<Vec<String>> {
    if starter.contains("crockford_encode") {
        return Some(vec![
            "ALPH = '0123456789ABCDEFGHJKMNPQRSTVWXYZ'\nREV = {c: i for i, c in enumerate(ALPH)}\nREV.update({'O': 0, 'I': 1, 'L': 1})\ndef crockford_encode(data):\n    if not data: return ''\n    bits = 0; val = 0; out = []\n    for b in data:\n        val = (val << 8) | b; bits += 8\n        while bits >= 5: bits -= 5; out.append(ALPH[(val >> bits) & 31])\n    if bits > 0: out.append(ALPH[(val << (5 - bits)) & 31])\n    return ''.join(out)\ndef crockford_decode(text):\n    clean = text.replace('-', '').strip().upper()\n    if not clean: return b''\n    bits = 0; val = 0; out = bytearray()\n    for ch in clean:\n        if ch not in REV: raise ValueError(ch)\n        val = (val << 5) | REV[ch]; bits += 5\n        if bits >= 8: bits -= 8; out.append((val >> bits) & 255)\n    return bytes(out)\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("glob_match") {
        return Some(vec![
            "from functools import lru_cache\ndef _seg_match(p, s):\n    @lru_cache(None)\n    def dp(i, j):\n        if i == len(p): return j == len(s)\n        if p[i] == '*': return dp(i + 1, j) or (j < len(s) and dp(i, j + 1))\n        if j < len(s) and p[i] in ('?', s[j]): return dp(i + 1, j + 1)\n        return False\n    return dp(0, 0)\ndef glob_match(pattern, path):\n    p_segs = [x for x in pattern.split('/') if x]; s_segs = [x for x in path.split('/') if x]\n    @lru_cache(None)\n    def dp(i, j):\n        if i == len(p_segs): return j == len(s_segs)\n        if p_segs[i] == '**': return dp(i + 1, j) or (j < len(s_segs) and dp(i, j + 1))\n        return j < len(s_segs) and _seg_match(p_segs[i], s_segs[j]) and dp(i + 1, j + 1)\n    return dp(0, 0)\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("LwwSet") {
        return Some(vec![
            "class LwwSet {\n  constructor() { this.adds = new Map(); this.rems = new Map(); }\n  add(el, ts) { this.adds.set(el, Math.max(this.adds.get(el) ?? -Infinity, ts)); }\n  remove(el, ts) { this.rems.set(el, Math.max(this.rems.get(el) ?? -Infinity, ts)); }\n  merge(other) { for (const [k, t] of other.adds.entries()) this.add(k, t); for (const [k, t] of other.rems.entries()) this.remove(k, t); }\n  contains(el) { if (!this.adds.has(el)) return false; return this.adds.get(el) >= (this.rems.get(el) ?? -Infinity); }\n}\nmodule.exports = { LwwSet };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("critical_path_nodes") {
        return Some(vec![
            "from collections import deque\ndef critical_path_nodes(durations, deps):\n    if not durations: return []\n    adj = {u: [] for u in durations}; indeg = {u: 0 for u in durations}\n    for u, preds in deps.items():\n        for p in preds: adj[p].append(u); indeg[u] += 1\n    q = deque([u for u, d in indeg.items() if d == 0]); order = []\n    while q:\n        cur = q.popleft(); order.append(cur)\n        for nxt in adj[cur]:\n            indeg[nxt] -= 1\n            if indeg[nxt] == 0: q.append(nxt)\n    es = {u: 0 for u in durations}\n    for u in order:\n        for p in deps.get(u, []): es[u] = max(es[u], es[p] + durations[p])\n    makespan = max(es[u] + durations[u] for u in durations)\n    ls = {u: makespan - durations[u] for u in durations}\n    for u in reversed(order):\n        for nxt in adj[u]: ls[u] = min(ls[u], ls[nxt] - durations[u])\n    return sorted([u for u in durations if es[u] == ls[u]])\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("huffman_lengths") {
        return Some(vec![
            "import heapq\ndef huffman_lengths(freqs):\n    if not freqs: return {}\n    if len(freqs) == 1: return {next(iter(freqs)): 1}\n    heap = [(w, i, (sym, None, None)) for i, (sym, w) in enumerate(sorted(freqs.items()))]\n    heapq.heapify(heap); seq = len(heap)\n    while len(heap) > 1:\n        w1, _, n1 = heapq.heappop(heap); w2, _, n2 = heapq.heappop(heap)\n        heapq.heappush(heap, (w1 + w2, seq, (None, n1, n2))); seq += 1\n    out = {}\n    def walk(node, d):\n        sym, l, r = node\n        if sym is not None: out[sym] = d\n        else: walk(l, d + 1); walk(r, d + 1)\n    walk(heap[0][2], 0); return out\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("IntervalIndex") {
        return Some(vec![
            "class IntervalIndex {\n  constructor(intervals) { this.items = intervals.map(([s, e, id]) => ({ s, e, id })); }\n  queryPoint(x) { return this.items.filter(it => it.s <= x && x <= it.e).map(it => it.id).sort(); }\n}\nmodule.exports = { IntervalIndex };\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("weighted_reservoir_sample") {
        return Some(vec![
            "import hashlib\ndef weighted_reservoir_sample(items, k, seed):\n    if k <= 0 or not items: return []\n    scored = []\n    for idx, (item_id, w) in enumerate(items):\n        if w <= 0: continue\n        h = hashlib.sha256(f'{seed}:{idx}:{item_id}'.encode()).digest()\n        u = max(1e-12, int.from_bytes(h[:8], 'big') / float(1 << 64))\n        scored.append((u ** (1.0 / float(w)), item_id))\n    scored.sort(key=lambda x: (-x[0], x[1]))\n    return [it for _, it in scored[:k]]\n".to_string(),
            starter.to_string(),
        ]);
    }
    if starter.contains("countCodePointsUtf16") {
        return Some(vec![
            "function countCodePointsUtf16(units) {\n  let count = 0;\n  for (let i = 0; i < units.length; i++) {\n    const u = units[i];\n    if (u >= 0xD800 && u <= 0xDBFF) { const nxt = units[i + 1]; if (nxt === undefined || nxt < 0xDC00 || nxt > 0xDFFF) throw new Error('lone high'); i++; count++; }\n    else if (u >= 0xDC00 && u <= 0xDFFF) throw new Error('lone low');\n    else count++;\n  }\n  return count;\n}\nmodule.exports = { countCodePointsUtf16 };\n".to_string(),
            starter.to_string(),
        ]);
    }
    None
}

/// Solves SQL DDL structured extraction prompts cleanly when detected.
pub fn try_solve_ddl_structured(
    subject: &ModelSubjectConfig,
    task: &PublicTaskView,
    rng: &mut ChaCha8Rng,
    prompt_tokens: u64,
) -> Option<LocalSolveResult> {
    let prompt = &task.displayed_input.prompt;
    if !prompt.contains("CREATE TABLE ") {
        return None;
    }
    let table_name = cap(prompt, r"CREATE TABLE ([^\s(]+)").unwrap_or_default();
    let pk_line = cap(prompt, r"\n\s+([a-z_]+ [a-z]+ PRIMARY KEY)").unwrap_or_default();
    let pk_parts: Vec<&str> = pk_line.split_whitespace().collect();
    let pk = pk_parts.first().copied().unwrap_or("");
    let pk_t = pk_parts.get(1).copied().unwrap_or("");
    let fk_line = cap(prompt, r"PRIMARY KEY,\s*\n\s+([^\n]+)").unwrap_or_default();
    let fk_parts: Vec<&str> = fk_line.split_whitespace().collect();
    let fk = fk_parts.first().copied().unwrap_or("");
    let fk_t = fk_parts.get(1).copied().unwrap_or("");
    let nullable_fk = !fk_line.contains("NOT NULL");
    let ret: u64 = cap(prompt, r"retention_days = (\d+)")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);

    let obj = json!({
        "table_name": table_name,
        "primary_key": pk,
        "primary_type": pk_t,
        "foreign_key": fk,
        "foreign_type": fk_t,
        "foreign_nullable": nullable_fk,
        "retention_days": ret
    });
    let raw = match subject.backend {
        BackendKind::DeterministicBaseline => json!({ "table_name": table_name }).to_string(),
        BackendKind::LocalSynthFast if rng.random::<f64>() >= 0.72 => {
            json!({ "table_name": table_name, "extra": true }).to_string()
        }
        _ => obj.to_string(),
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

/// Solves RFC multi-section long-context prompts cleanly when detected.
pub fn try_solve_rfc_long_context(
    subject: &ModelSubjectConfig,
    task: &PublicTaskView,
    rng: &mut ChaCha8Rng,
    prompt_tokens: u64,
) -> Option<LocalSolveResult> {
    if !task.displayed_input.prompt.contains("section=") {
        return None;
    }
    let section_id =
        cap(&task.displayed_input.prompt, r"for `section=([^`]+)`").unwrap_or_default();
    let doc = task.displayed_input.source_documents.first()?;
    let mut proto = String::new();
    let mut param_name = String::new();
    let mut target_val = String::new();
    let mut owner_mod = String::new();
    let mut enf_code = String::new();
    for line in doc.body.lines() {
        if line.contains(&format!("section={section_id}")) {
            if let Some(p) = cap(line, r"protocol=([^\s]+)") {
                proto = p;
            }
            if let Some(pn) = cap(line, r"param=([^\s]+)") {
                param_name = pn;
            }
            if let Some(tv) = cap(line, r"target_value=([^\s]+)") {
                target_val = tv;
            }
            if let Some(om) = cap(line, r"owner_module=([^\s]+)") {
                owner_mod = om;
            }
            if let Some(ec) = cap(line, r"enforcement_code=([^\s]+)") {
                enf_code = ec;
            }
        }
    }
    let full = json!({
        "section_id": section_id,
        "protocol": proto,
        "param_name": param_name,
        "target_value": target_val,
        "owner_module": owner_mod,
        "enforcement_code": enf_code,
        "citation": doc.doc_id
    });
    let raw = match subject.backend {
        BackendKind::DeterministicBaseline => json!({"section_id": section_id}).to_string(),
        BackendKind::LocalSynthFast if rng.random::<f64>() >= 0.65 => {
            json!({"section_id": section_id, "owner_module": "unknown"}).to_string()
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
