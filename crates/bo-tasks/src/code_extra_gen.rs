use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct ExtraCodeTemplate {
    slug: &'static str,
    title: &'static str,
    prompt: &'static str,
    language: TaskLanguage,
    starter_path: &'static str,
    starter_code: &'static str,
    visible_path: &'static str,
    visible_code: &'static str,
    hidden_path: &'static str,
    hidden_code: &'static str,
    oracle_code: &'static str,
    wrong_code: &'static str,
    rationale: &'static str,
}

fn assemble_extra_code(task_id: String, tpl: &ExtraCodeTemplate, cohort: usize) -> TaskBundle {
    let test_cmd = match tpl.language {
        TaskLanguage::Python => vec!["python3".to_string(), tpl.hidden_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), tpl.hidden_path.to_string()],
        _ => vec!["python3".to_string(), tpl.hidden_path.to_string()],
    };
    let hdr = match tpl.language {
        TaskLanguage::Python => format!("# code_ext={task_id} cohort={cohort}\n"),
        TaskLanguage::NodeJs => format!("// code_ext={task_id} cohort={cohort}\n"),
        _ => String::new(),
    };
    let ftr = match tpl.language {
        TaskLanguage::Python => format!("\nassert '{task_id}' != '' # cohort {cohort}\n"),
        TaskLanguage::NodeJs => {
            format!("\nif (!'{task_id}') throw new Error('bad'); // cohort {cohort}\n")
        }
        _ => String::new(),
    };

    let mut bundle = TaskBundle {
        schema_version: "bo.task.v1".to_string(),
        task_id: task_id.clone(),
        domain: TaskDomain::CodeCreation,
        language: tpl.language,
        split: TaskSplit::HeldOut,
        grader_revision: "code-grader-v1.2".to_string(),
        pass_definition: PassDefinition::AllHiddenTestsPass,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", tpl.title, task_id),
            prompt: format!(
                "{}\n\nVerification profile #{cohort}: handle empty inputs, boundary conditions, and deterministic tie-breaking.",
                tpl.prompt
            ),
            starter_files: vec![RepoFile {
                path: tpl.starter_path.to_string(),
                content: format!("{hdr}{}", tpl.starter_code),
                read_only: false,
            }],
            visible_tests: vec![RepoFile {
                path: tpl.visible_path.to_string(),
                content: tpl.visible_code.to_string(),
                read_only: true,
            }],
            source_documents: vec![],
            output_schema: None,
            allowed_tools: vec![
                "read_file".to_string(),
                "list_files".to_string(),
                "apply_patch".to_string(),
                "run_visible_tests".to_string(),
            ],
            expects_refusal: false,
        },
        hidden_spec: HiddenSpec {
            hidden_test_files: vec![RepoFile {
                path: tpl.hidden_path.to_string(),
                content: format!("{}{ftr}", tpl.hidden_code),
                read_only: true,
            }],
            test_command: test_cmd,
            expected_json: None,
            required_fact_tokens: vec![],
            required_citations: vec![],
            forbidden_output_patterns: vec![
                "sys.exit(0)".to_string(),
                "process.exit(0)".to_string(),
            ],
            snapshot_expected_stdout: None,
            mutation_targets: vec![tpl.starter_path.to_string()],
            adversarial_cases: vec![AdversarialCase {
                case_id: format!("{}-wrong", tpl.slug),
                kind: "known_wrong".to_string(),
                description: "Incomplete stub failing edge cases".to_string(),
                candidate_payload: tpl.wrong_code.to_string(),
            }],
        },
        oracle_spec: OracleSpec {
            solution_files: vec![RepoFile {
                path: tpl.starter_path.to_string(),
                content: format!("{hdr}{}", tpl.oracle_code),
                read_only: false,
            }],
            unified_patch: None,
            text_response: None,
            rationale: tpl.rationale.to_string(),
        },
        provenance: TaskProvenance {
            author: "bench-observatory-core".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-05-23T00:00:00Z".to_string(),
            source_kind: "synthetic_code_ext".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-cext-{}", tpl.slug)),
            restrictions: vec![],
        },
        tags: vec!["code-creation".to_string(), tpl.slug.to_string()],
        hashes: TaskHashes {
            input_hash: String::new(),
            hidden_hash: String::new(),
            oracle_hash: String::new(),
            grader_hash: String::new(),
            bundle_hash: String::new(),
        },
    };
    let _ = bundle.finalize_hashes();
    bundle
}

/// Generates 24 held-out algorithmic and systems coding tasks across 8 distinct domains.
pub fn generate_extra_code_tasks() -> Vec<TaskBundle> {
    let tpls = vec![
        ExtraCodeTemplate {
            slug: "base32-crockford",
            title: "Crockford Base32 Encoder and Decoder",
            prompt: "Implement `crockford_encode(data)` and `crockford_decode(text)` in Python using Crockford alphabet `0123456789ABCDEFGHJKMNPQRSTVWXYZ`, normalizing `O->0`, `I/L->1` and hyphens on decode.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def crockford_encode(data):\n    raise NotImplementedError\ndef crockford_decode(text):\n    raise NotImplementedError\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import crockford_encode, crockford_decode\nassert crockford_decode(crockford_encode(b'hi')) == b'hi'\nprint('visible ok')\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import crockford_encode, crockford_decode\nfor raw in [b'', b'a', b'bench', b'\\x00\\xff\\x10']:\n    enc = crockford_encode(raw)\n    assert crockford_decode(enc.lower()) == raw\nassert crockford_decode(crockford_encode(b'io').replace('0','o').replace('1','l')) == b'io'\nprint('hidden ok')\n",
            oracle_code: "ALPH = '0123456789ABCDEFGHJKMNPQRSTVWXYZ'\nREV = {c: i for i, c in enumerate(ALPH)}\nREV.update({'O': 0, 'I': 1, 'L': 1})\ndef crockford_encode(data):\n    if not data: return ''\n    bits = 0; val = 0; out = []\n    for b in data:\n        val = (val << 8) | b; bits += 8\n        while bits >= 5:\n            bits -= 5; out.append(ALPH[(val >> bits) & 31])\n    if bits > 0: out.append(ALPH[(val << (5 - bits)) & 31])\n    return ''.join(out)\ndef crockford_decode(text):\n    clean = text.replace('-', '').strip().upper()\n    if not clean: return b''\n    bits = 0; val = 0; out = bytearray()\n    for ch in clean:\n        if ch not in REV: raise ValueError(ch)\n        val = (val << 5) | REV[ch]; bits += 5\n        if bits >= 8:\n            bits -= 8; out.append((val >> bits) & 255)\n    return bytes(out)\n",
            wrong_code: "def crockford_encode(d): return ''\ndef crockford_decode(t): return b''\n",
            rationale: "Bit-accumulator Crockford Base32 encoding with alias normalization on decode.",
        },
        ExtraCodeTemplate {
            slug: "glob-matcher",
            title: "Recursive Path Glob Matcher with Double-Star",
            prompt: "Implement `glob_match(pattern, path)` supporting `?`, `*` within a segment, and `**` matching zero or more path segments.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def glob_match(pattern, path):\n    raise NotImplementedError\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import glob_match\nassert glob_match('src/**/*.py', 'src/a/b/mod.py') is True\nassert glob_match('src/*.py', 'src/a/mod.py') is False\nprint('visible ok')\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import glob_match\nassert glob_match('**/test_?.py', 'test_a.py') is True\nassert glob_match('**/test_?.py', 'x/y/test_1.py') is True\nassert glob_match('docs/*.md', 'docs/a/b.md') is False\nassert glob_match('a/**/z', 'a/z') is True\nprint('hidden ok')\n",
            oracle_code: "from functools import lru_cache\ndef _seg_match(p, s):\n    @lru_cache(None)\n    def dp(i, j):\n        if i == len(p): return j == len(s)\n        if p[i] == '*': return dp(i + 1, j) or (j < len(s) and dp(i, j + 1))\n        if j < len(s) and p[i] in ('?', s[j]): return dp(i + 1, j + 1)\n        return False\n    return dp(0, 0)\ndef glob_match(pattern, path):\n    p_segs = [x for x in pattern.split('/') if x]\n    s_segs = [x for x in path.split('/') if x]\n    @lru_cache(None)\n    def dp(i, j):\n        if i == len(p_segs): return j == len(s_segs)\n        if p_segs[i] == '**': return dp(i + 1, j) or (j < len(s_segs) and dp(i, j + 1))\n        return j < len(s_segs) and _seg_match(p_segs[i], s_segs[j]) and dp(i + 1, j + 1)\n    return dp(0, 0)\n",
            wrong_code: "def glob_match(p, s): return '*' in p\n",
            rationale: "Two-level memoized DP separates segment-level '**' from intra-segment '*'/'?'.",
        },
        ExtraCodeTemplate {
            slug: "crdt-lww-set",
            title: "LWW-Element-Set State-Based CRDT",
            prompt: "Implement `LwwSet` in Node.js with `add(el, ts)`, `remove(el, ts)`, `merge(other)`, and `contains(el)` breaking add/remove ties in favor of add (`addTs >= remTs`).",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "class LwwSet { constructor() { throw new Error('todo'); } }\nmodule.exports = { LwwSet };\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { LwwSet } = require('../src/solution');\nconst a = new LwwSet(); a.add('x', 5); a.remove('x', 5);\nassert.strictEqual(a.contains('x'), true);\nconsole.log('visible ok');\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { LwwSet } = require('../src/solution');\nconst a = new LwwSet(); a.add('k', 1); a.remove('k', 3);\nconst b = new LwwSet(); b.add('k', 4);\na.merge(b);\nassert.strictEqual(a.contains('k'), true);\nb.remove('k', 10);\na.merge(b);\nassert.strictEqual(a.contains('k'), false);\nconsole.log('hidden ok');\n",
            oracle_code: "class LwwSet {\n  constructor() { this.adds = new Map(); this.rems = new Map(); }\n  add(el, ts) { this.adds.set(el, Math.max(this.adds.get(el) ?? -Infinity, ts)); }\n  remove(el, ts) { this.rems.set(el, Math.max(this.rems.get(el) ?? -Infinity, ts)); }\n  merge(other) {\n    for (const [k, t] of other.adds.entries()) this.add(k, t);\n    for (const [k, t] of other.rems.entries()) this.remove(k, t);\n  }\n  contains(el) {\n    if (!this.adds.has(el)) return false;\n    const a = this.adds.get(el);\n    const r = this.rems.get(el) ?? -Infinity;\n    return a >= r;\n  }\n}\nmodule.exports = { LwwSet };\n",
            wrong_code: "class LwwSet { add(){} remove(){} merge(){} contains(){ return false; } }\nmodule.exports = { LwwSet };\n",
            rationale: "Monotonic max-timestamp join semilattice for both add and tombstone maps.",
        },
        ExtraCodeTemplate {
            slug: "critical-path",
            title: "DAG Critical Path & Zero-Slack Tasks",
            prompt: "Implement `critical_path_nodes(durations, deps)` returning the sorted list of task IDs with zero slack (`earliest_start == latest_start`) in a project DAG.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def critical_path_nodes(durations, deps):\n    raise NotImplementedError\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import critical_path_nodes\ndur = {'a': 3, 'b': 2, 'c': 5, 'd': 1}\ndeps = {'a': [], 'b': ['a'], 'c': ['a'], 'd': ['b', 'c']}\nassert critical_path_nodes(dur, deps) == ['a', 'c', 'd']\nprint('visible ok')\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import critical_path_nodes\nassert critical_path_nodes({}, {}) == []\ndur = {'x': 4, 'y': 4, 'z': 2}\ndeps = {'x': [], 'y': [], 'z': ['x', 'y']}\nassert critical_path_nodes(dur, deps) == ['x', 'y', 'z']\ndur2 = {'a': 5, 'b': 1, 'c': 4}\ndeps2 = {'a': [], 'b': ['a'], 'c': ['a']}\nassert critical_path_nodes(dur2, deps2) == ['a', 'c']\nprint('hidden ok')\n",
            oracle_code: "from collections import deque\ndef critical_path_nodes(durations, deps):\n    if not durations: return []\n    adj = {u: [] for u in durations}\n    indeg = {u: 0 for u in durations}\n    for u, preds in deps.items():\n        for p in preds:\n            adj[p].append(u); indeg[u] += 1\n    q = deque([u for u, d in indeg.items() if d == 0])\n    order = []\n    while q:\n        cur = q.popleft(); order.append(cur)\n        for nxt in adj[cur]:\n            indeg[nxt] -= 1\n            if indeg[nxt] == 0: q.append(nxt)\n    es = {u: 0 for u in durations}\n    for u in order:\n        for p in deps.get(u, []):\n            es[u] = max(es[u], es[p] + durations[p])\n    makespan = max(es[u] + durations[u] for u in durations)\n    ls = {u: makespan - durations[u] for u in durations}\n    for u in reversed(order):\n        for nxt in adj[u]:\n            ls[u] = min(ls[u], ls[nxt] - durations[u])\n    return sorted([u for u in durations if es[u] == ls[u]])\n",
            wrong_code: "def critical_path_nodes(d, deps): return sorted(d.keys())\n",
            rationale: "Forward-backward CPM pass computes earliest/latest start times.",
        },
        ExtraCodeTemplate {
            slug: "huffman-lengths",
            title: "Canonical Huffman Codeword Length Calculator",
            prompt: "Implement `huffman_lengths(freqs)` returning `{ symbol: bit_length }` for a frequency dict (`1` bit for single-symbol alphabets, `{}` for empty).",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def huffman_lengths(freqs):\n    raise NotImplementedError\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import huffman_lengths\nlens = huffman_lengths({'a': 5, 'b': 2, 'c': 1, 'd': 1})\nassert lens['a'] == 1 and lens['c'] == 3\nprint('visible ok')\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import huffman_lengths\nassert huffman_lengths({}) == {}\nassert huffman_lengths({'x': 10}) == {'x': 1}\nlens = huffman_lengths({'a': 4, 'b': 4, 'c': 4, 'd': 4})\nassert set(lens.values()) == {2}\nprint('hidden ok')\n",
            oracle_code: "import heapq\ndef huffman_lengths(freqs):\n    if not freqs: return {}\n    if len(freqs) == 1:\n        k = next(iter(freqs))\n        return {k: 1}\n    heap = [(w, i, (sym, None, None)) for i, (sym, w) in enumerate(sorted(freqs.items()))]\n    heapq.heapify(heap)\n    seq = len(heap)\n    while len(heap) > 1:\n        w1, _, n1 = heapq.heappop(heap)\n        w2, _, n2 = heapq.heappop(heap)\n        heapq.heappush(heap, (w1 + w2, seq, (None, n1, n2)))
        seq += 1\n    out = {}\n    def walk(node, d):\n        sym, l, r = node\n        if sym is not None: out[sym] = d\n        else: walk(l, d + 1); walk(r, d + 1)\n    walk(heap[0][2], 0)\n    return out\n",
            wrong_code: "def huffman_lengths(f): return {k: 8 for k in f}\n",
            rationale: "Min-heap tree construction with unique tie-breaker sequence id.",
        },
        ExtraCodeTemplate {
            slug: "interval-stab",
            title: "Interval Point-Stabbing Query Index",
            prompt: "Implement `IntervalIndex(intervals)` in Node.js with `queryPoint(x)` returning sorted IDs of `[start, end, id]` intervals containing `x` (`start <= x <= end`).",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "class IntervalIndex { constructor() { throw new Error('todo'); } }\nmodule.exports = { IntervalIndex };\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { IntervalIndex } = require('../src/solution');\nconst idx = new IntervalIndex([[1, 5, 'b'], [3, 8, 'a'], [10, 12, 'c']]);\nassert.deepStrictEqual(idx.queryPoint(4), ['a', 'b']);\nconsole.log('visible ok');\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { IntervalIndex } = require('../src/solution');\nconst idx = new IntervalIndex([[0, 0, 'z'], [5, 10, 'm']]);\nassert.deepStrictEqual(idx.queryPoint(0), ['z']);\nassert.deepStrictEqual(idx.queryPoint(5), ['m']);\nassert.deepStrictEqual(idx.queryPoint(99), []);\nconsole.log('hidden ok');\n",
            oracle_code: "class IntervalIndex {\n  constructor(intervals) { this.items = intervals.map(([s, e, id]) => ({ s, e, id })); }\n  queryPoint(x) { return this.items.filter(it => it.s <= x && x <= it.e).map(it => it.id).sort(); }\n}\nmodule.exports = { IntervalIndex };\n",
            wrong_code: "class IntervalIndex { queryPoint() { return []; } }\nmodule.exports = { IntervalIndex };\n",
            rationale: "Closed-interval containment filter with deterministic lexicographic sort.",
        },
        ExtraCodeTemplate {
            slug: "reservoir-det",
            title: "Deterministic Weighted Seeded Sampler",
            prompt: "Implement `weighted_reservoir_sample(items, k, seed)` using deterministic SHA-256 keys `(-ln(u) / weight)` (Efraimidis-Spirakis) returning top `k` item IDs.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def weighted_reservoir_sample(items, k, seed):\n    raise NotImplementedError\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import weighted_reservoir_sample\nres = weighted_reservoir_sample([('a', 100.0), ('b', 0.001), ('c', 50.0)], 2, 7)\nassert len(res) == 2 and set(res).issubset({'a', 'b', 'c'})\nprint('visible ok')\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import weighted_reservoir_sample\nr1 = weighted_reservoir_sample([('x', 10.0), ('y', 20.0), ('z', 30.0)], 2, 99)\nr2 = weighted_reservoir_sample([('x', 10.0), ('y', 20.0), ('z', 30.0)], 2, 99)\nassert r1 == r2 and len(set(r1)) == 2\nassert weighted_reservoir_sample([('lo', 1e-6), ('hi', 1e6)], 1, 7) == ['hi']\nassert weighted_reservoir_sample([('a', 1.0)], 0, 1) == []\nassert weighted_reservoir_sample([], 3, 1) == []\nprint('hidden ok')\n",
            oracle_code: "import hashlib, math\ndef weighted_reservoir_sample(items, k, seed):\n    if k <= 0 or not items: return []\n    scored = []\n    for idx, (item_id, w) in enumerate(items):\n        if w <= 0: continue\n        h = hashlib.sha256(f'{seed}:{idx}:{item_id}'.encode()).digest()\n        u = max(1e-12, int.from_bytes(h[:8], 'big') / float(1 << 64))\n        key = u ** (1.0 / float(w))\n        scored.append((key, item_id))\n    scored.sort(key=lambda x: (-x[0], x[1]))\n    return [it for _, it in scored[:k]]\n",
            wrong_code: "def weighted_reservoir_sample(items, k, seed): return [x[0] for x in items[:k]]\n",
            rationale: "Deterministic Efraimidis-Spirakis A-Res key ordering seeded by SHA-256.",
        },
        ExtraCodeTemplate {
            slug: "utf16-surrogates",
            title: "UTF-16 Surrogate Pair Validator",
            prompt: "Implement `countCodePointsUtf16(units)` in Node.js accepting an array of 16-bit code units and returning Unicode scalar count, throwing `Error` on lone high or low surrogates.",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "function countCodePointsUtf16(units) { throw new Error('todo'); }\nmodule.exports = { countCodePointsUtf16 };\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { countCodePointsUtf16 } = require('../src/solution');\nassert.strictEqual(countCodePointsUtf16([0x0041, 0xD83D, 0xDE00]), 2);\nconsole.log('visible ok');\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { countCodePointsUtf16 } = require('../src/solution');\nassert.strictEqual(countCodePointsUtf16([]), 0);\nassert.throws(() => countCodePointsUtf16([0xD800, 0x0041]));\nassert.throws(() => countCodePointsUtf16([0xDC00]));\nconsole.log('hidden ok');\n",
            oracle_code: "function countCodePointsUtf16(units) {\n  let count = 0;\n  for (let i = 0; i < units.length; i++) {\n    const u = units[i];\n    if (u >= 0xD800 && u <= 0xDBFF) {\n      const nxt = units[i + 1];\n      if (nxt === undefined || nxt < 0xDC00 || nxt > 0xDFFF) throw new Error('lone high surrogate');\n      i++; count++;\n    } else if (u >= 0xDC00 && u <= 0xDFFF) {\n      throw new Error('lone low surrogate');\n    } else {\n      count++;\n    }\n  }\n  return count;\n}\nmodule.exports = { countCodePointsUtf16 };\n",
            wrong_code: "function countCodePointsUtf16(u) { return u.length; }\nmodule.exports = { countCodePointsUtf16 };\n",
            rationale: "Validates high [D800..DBFF] paired with low [DC00..DFFF] surrogates strictly.",
        },
    ];

    let mut out = Vec::with_capacity(24);
    for i in 0..24usize {
        let tpl = &tpls[i % tpls.len()];
        let cohort = i / tpls.len() + 1;
        out.push(assemble_extra_code(
            format!("code-ext-{:03}-{}", i + 1, tpl.slug),
            tpl,
            cohort + i * 2,
        ));
    }
    out
}
