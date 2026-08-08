use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct StorageCodeTpl {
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

fn assemble_storage_code(task_id: String, tpl: &StorageCodeTpl, cohort: usize) -> TaskBundle {
    let test_cmd = match tpl.language {
        TaskLanguage::Python => vec!["python3".to_string(), tpl.hidden_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), tpl.hidden_path.to_string()],
        _ => vec!["python3".to_string(), tpl.hidden_path.to_string()],
    };
    let hdr = match tpl.language {
        TaskLanguage::Python => format!("# storage_code={task_id} cohort={cohort}\n"),
        TaskLanguage::NodeJs => format!("// storage_code={task_id} cohort={cohort}\n"),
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
        grader_revision: "storage-code-v1.0".to_string(),
        pass_definition: PassDefinition::AllHiddenTestsPass,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", tpl.title, task_id),
            prompt: format!(
                "{}\n\nStorage engine cohort #{cohort}: satisfy strict edge cases, ordering, and empty-input contracts.",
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
            forbidden_output_patterns: vec!["subprocess".to_string(), "sys.exit(0)".to_string()],
            snapshot_expected_stdout: None,
            mutation_targets: vec![tpl.starter_path.to_string()],
            adversarial_cases: vec![AdversarialCase {
                case_id: format!("{}-wrong", tpl.slug),
                kind: "known_wrong".to_string(),
                description: "Naive storage routine missing merge or boundary handling".to_string(),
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
            author: "bench-observatory-storage".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-06-20T00:00:00Z".to_string(),
            source_kind: "synthetic_storage_engine".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-stcode-{}", tpl.slug)),
            restrictions: vec![],
        },
        tags: vec!["storage".to_string(), tpl.slug.to_string()],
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

/// Generates 32 held-out database storage engine, LSM compaction, B+tree scan, and query execution tasks.
pub fn generate_storage_code_tasks() -> Vec<TaskBundle> {
    let tpls = vec![
        StorageCodeTpl {
            slug: "lsm-level-merge",
            title: "LSM-Tree Multi-Run Tombstone-Aware Merge Compactor",
            prompt: "Implement `merge_lsm_runs(runs, drop_tombstones)` in `src/solution.py` where `runs` is ordered newest-to-oldest (`[(key, seq, val_or_none), ...]`). Keep only the entry with highest `seq` per key; if `drop_tombstones` is True, omit entries whose newest `val_or_none` is `None`. Return sorted by `key`.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def merge_lsm_runs(runs, drop_tombstones=False):\n    return []\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import merge_lsm_runs\nassert merge_lsm_runs([[('a', 2, 'new')], [('a', 1, 'old'), ('b', 1, 'x')]], True) == [('a', 2, 'new'), ('b', 1, 'x')]\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import merge_lsm_runs\nr = [[('a', 5, None)], [('a', 3, 'alive'), ('b', 2, None)]]\nassert merge_lsm_runs(r, True) == []\nassert merge_lsm_runs(r, False) == [('a', 5, None), ('b', 2, None)]\n",
            oracle_code: "def merge_lsm_runs(runs, drop_tombstones=False):\n    best = {}\n    for run in runs:\n        for k, seq, val in run:\n            prev = best.get(k)\n            if prev is None or seq > prev[1]:\n                best[k] = (k, seq, val)\n    items = sorted(best.values(), key=lambda x: x[0])\n    if drop_tombstones:\n        items = [it for it in items if it[2] is not None]\n    return items\n",
            wrong_code: "def merge_lsm_runs(runs, drop_tombstones=False): return [x for run in runs for x in run if x[2] is not None]\n",
            rationale: "Keeps highest sequence per key across all SSTable runs before optionally stripping tombstones at bottommost level.",
        },
        StorageCodeTpl {
            slug: "bptree-range-scan",
            title: "B+Tree Linked Leaf Inclusive Range Scanner",
            prompt: "Implement `scanRange(leaves, loKey, hiKey)` in `src/solution.js` where `leaves` is `[ { keys: [[k, v], ...], next: idxOrNull } ]` sorted ascending within leaves. Return matching `[k, v]` pairs in `[loKey, hiKey]` ascending.",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "function scanRange(leaves, lo, hi){return [];}\nmodule.exports={scanRange};\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { scanRange } = require('../src/solution');\nconst ls = [{ keys: [[1,'a'],[3,'b']], next: 1 }, { keys: [[5,'c'],[8,'d']], next: null }];\nassert.deepStrictEqual(scanRange(ls, 2, 6), [[3,'b'],[5,'c']]);\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { scanRange } = require('../src/solution');\nconst ls = [{ keys: [[10,'x'],[20,'y']], next: 1 }, { keys: [[30,'z']], next: null }];\nassert.deepStrictEqual(scanRange(ls, 20, 30), [[20,'y'],[30,'z']]);\nassert.deepStrictEqual(scanRange([], 0, 10), []);\n",
            oracle_code: "function scanRange(leaves, lo, hi) {\n  if (!leaves || leaves.length === 0 || lo > hi) return [];\n  const out = []; let cur = 0; const seen = new Set();\n  while (cur !== null && cur !== undefined && !seen.has(cur) && cur < leaves.length) {\n    seen.add(cur);\n    for (const [k, v] of leaves[cur].keys) {\n      if (k > hi) return out;\n      if (k >= lo) out.push([k, v]);\n    }\n    cur = leaves[cur].next;\n  }\n  return out;\n}\nmodule.exports = { scanRange };\n",
            wrong_code: "function scanRange(){return [];}\nmodule.exports={scanRange};\n",
            rationale: "Walks leaf chain greedily with cycle protection and early termination past hi.",
        },
        StorageCodeTpl {
            slug: "hash-join-inner",
            title: "Deterministic Inner Equi-Join Over Partitioned Rows",
            prompt: "Implement `hash_join(left_rows, right_rows, left_key, right_key)` in `src/solution.py` outputting merged row dicts sorted deterministically by `(left[left_key], right_index)`. On duplicate keys, prefer right-row values except preserving distinct keys.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def hash_join(left_rows, right_rows, left_key, right_key):\n    return []\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import hash_join\nl = [{'id': 1, 'name': 'a'}]\nr = [{'uid': 1, 'role': 'admin'}]\nassert hash_join(l, r, 'id', 'uid') == [{'id': 1, 'uid': 1, 'name': 'a', 'role': 'admin'}]\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import hash_join\nl = [{'id': 2, 'x': 1}, {'id': 1, 'x': 2}]\nr = [{'uid': 1, 'y': 10}, {'uid': 1, 'y': 20}, {'uid': 9, 'y': 99}]\nout = hash_join(l, r, 'id', 'uid')\nassert [row['y'] for row in out] == [10, 20]\nassert hash_join([], r, 'id', 'uid') == []\n",
            oracle_code: "def hash_join(left_rows, right_rows, left_key, right_key):\n    idx = {}\n    for r_i, rr in enumerate(right_rows):\n        k = rr.get(right_key)\n        idx.setdefault(k, []).append((r_i, rr))\n    matches = []\n    for lr in left_rows:\n        k = lr.get(left_key)\n        for r_i, rr in idx.get(k, []):\n            merged = dict(lr)\n            merged.update(rr)\n            matches.append((k, r_i, merged))\n    matches.sort(key=lambda item: (item[0], item[1]))\n    return [m[2] for m in matches]\n",
            wrong_code: "def hash_join(l, r, lk, rk): return []\n",
            rationale: "Builds hash bucket index over right relation preserving duplicate multiplicities and deterministic output ordering.",
        },
        StorageCodeTpl {
            slug: "inverted-intersect",
            title: "Sorted Posting List Gallop Intersection & Difference",
            prompt: "Implement `eval_posting_query(include_lists, exclude_list)` in `src/solution.py` over strictly sorted integer posting lists returning sorted IDs present in every list of `include_lists` and absent from `exclude_list`.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def eval_posting_query(include_lists, exclude_list):\n    return []\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import eval_posting_query\nassert eval_posting_query([[1, 3, 5, 7], [3, 5, 8]], [3]) == [5]\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import eval_posting_query\nassert eval_posting_query([], [1, 2]) == []\nassert eval_posting_query([[1, 2, 3, 4], [2, 3, 4], [2, 4, 9]], [2]) == [4]\nassert eval_posting_query([[1, 2], []], []) == []\n",
            oracle_code: "def eval_posting_query(include_lists, exclude_list):\n    if not include_lists or any(not lst for lst in include_lists):\n        return []\n    ordered = sorted(include_lists, key=len)\n    cur = list(ordered[0])\n    for nxt in ordered[1:]:\n        i = j = 0; merged = []\n        while i < len(cur) and j < len(nxt):\n            if cur[i] == nxt[j]: merged.append(cur[i]); i += 1; j += 1\n            elif cur[i] < nxt[j]: i += 1\n            else: j += 1\n        cur = merged\n        if not cur: return []\n    excl = set(exclude_list)\n    return [doc_id for doc_id in cur if doc_id not in excl]\n",
            wrong_code: "def eval_posting_query(inc, exc): return inc[0] if inc else []\n",
            rationale: "Intersects shortest-first posting lists in O(N) two-pointer pass then filters excluded IDs.",
        },
        StorageCodeTpl {
            slug: "time-wheel-timers",
            title: "Hashed Hierarchical Single-Wheel Timer Advance",
            prompt: "Implement `TimeWheel(slotCount)` in `src/solution.js` with `schedule(delayTicks, id)` and `advance(ticks)` returning fired IDs sorted by `(fireTick, id)` at each step.",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "class TimeWheel { constructor(slots){this.slots=slots;} schedule(d, id){} advance(t){return [];} }\nmodule.exports={TimeWheel};\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { TimeWheel } = require('../src/solution');\nconst tw = new TimeWheel(8); tw.schedule(3, 'a'); tw.schedule(5, 'b');\nassert.deepStrictEqual(tw.advance(3), ['a']);\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { TimeWheel } = require('../src/solution');\nconst tw = new TimeWheel(4); tw.schedule(6, 'z'); tw.schedule(2, 'a'); tw.schedule(6, 'b');\nassert.deepStrictEqual(tw.advance(2), ['a']);\nassert.deepStrictEqual(tw.advance(3), []);\nassert.deepStrictEqual(tw.advance(1), ['b', 'z']);\n",
            oracle_code: "class TimeWheel {\n  constructor(slotCount) { this.slots = slotCount; this.now = 0; this.buckets = Array.from({ length: slotCount }, () => []); }\n  schedule(delayTicks, id) {\n    const d = Math.max(0, delayTicks); const fireAt = this.now + d;\n    const rounds = Math.floor(d / this.slots); const slot = fireAt % this.slots;\n    this.buckets[slot].push({ id, fireAt, rounds });\n  }\n  advance(ticks) {\n    const fired = [];\n    for (let step = 0; step < ticks; step++) {\n      this.now += 1; const slot = this.now % this.slots; const rem = []; const due = [];\n      for (const t of this.buckets[slot]) {\n        if (t.fireAt <= this.now) due.push(t.id);\n        else rem.push(t);\n      }\n      this.buckets[slot] = rem;\n      due.sort(); fired.push(...due);\n    }\n    return fired;\n  }\n}\nmodule.exports = { TimeWheel };\n",
            wrong_code: "class TimeWheel { constructor(){} schedule(){} advance(){return [];} }\nmodule.exports={TimeWheel};\n",
            rationale: "Tracks exact target tick inside modulo wheel buckets so multi-rotation timers never misfire prematurely.",
        },
        StorageCodeTpl {
            slug: "topk-heavy-hitter",
            title: "Exact Deterministic Top-K Frequent Key Aggregator",
            prompt: "Implement `top_k_keys(events, k)` in `src/solution.py` over `(key, count)` pairs summing counts per key and returning top `k` keys sorted by `(-total_count, key)`.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def top_k_keys(events, k):\n    return []\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import top_k_keys\nassert top_k_keys([('b', 2), ('a', 2), ('c', 5)], 2) == ['c', 'a']\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import top_k_keys\nassert top_k_keys([('x', 3), ('y', 1), ('x', 2), ('z', 5)], 2) == ['x', 'z']\nassert top_k_keys([('a', 1)], 0) == []\nassert top_k_keys([], 5) == []\n",
            oracle_code: "def top_k_keys(events, k):\n    if k <= 0 or not events: return []\n    totals = {}\n    for key, cnt in events:\n        totals[key] = totals.get(key, 0) + cnt\n    ordered = sorted(totals.items(), key=lambda kv: (-kv[1], kv[0]))\n    return [key for key, _ in ordered[:k]]\n",
            wrong_code: "def top_k_keys(events, k): return [e[0] for e in events[:k]]\n",
            rationale: "Aggregates counts then sorts deterministically by descending count and ascending key.",
        },
        StorageCodeTpl {
            slug: "wal-lsn-alloc",
            title: "Monotonic Multi-Segment LSN Address Allocator",
            prompt: "Implement `SegmentLsnAllocator(segSize)` in `src/solution.js` with `alloc(bytesLen)` returning `{ segmentId, offset, lsn }`, advancing to `(segmentId + 1, offset: 0)` whenever a contiguous record won't fit in the active segment (reject `bytesLen <= 0 || bytesLen > segSize`).",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "class SegmentLsnAllocator { constructor(s){this.segSize=s;} alloc(n){return null;} }\nmodule.exports={SegmentLsnAllocator};\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { SegmentLsnAllocator } = require('../src/solution');\nconst a = new SegmentLsnAllocator(16);\nassert.deepStrictEqual(a.alloc(10), { segmentId: 0, offset: 0, lsn: 0 });\nassert.deepStrictEqual(a.alloc(10), { segmentId: 1, offset: 0, lsn: 16 });\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { SegmentLsnAllocator } = require('../src/solution');\nconst a = new SegmentLsnAllocator(10);\nassert.deepStrictEqual(a.alloc(4), { segmentId: 0, offset: 0, lsn: 0 });\nassert.deepStrictEqual(a.alloc(6), { segmentId: 0, offset: 4, lsn: 4 });\nassert.deepStrictEqual(a.alloc(2), { segmentId: 1, offset: 0, lsn: 10 });\nassert.throws(() => a.alloc(11));\nassert.throws(() => a.alloc(0));\n",
            oracle_code: "class SegmentLsnAllocator {\n  constructor(segSize) { this.segSize = segSize; this.segId = 0; this.off = 0; }\n  alloc(bytesLen) {\n    if (bytesLen <= 0 || bytesLen > this.segSize) throw new RangeError('invalid record size');\n    if (this.off + bytesLen > this.segSize) { this.segId += 1; this.off = 0; }\n    const res = { segmentId: this.segId, offset: this.off, lsn: this.segId * this.segSize + this.off };\n    this.off += bytesLen; return res;\n  }\n}\nmodule.exports = { SegmentLsnAllocator };\n",
            wrong_code: "class SegmentLsnAllocator { alloc(n){return {segmentId:0, offset:0, lsn:0};} }\nmodule.exports={SegmentLsnAllocator};\n",
            rationale: "Maintains segment boundary alignment and computes global byte LSN = segId * segSize + offset.",
        },
        StorageCodeTpl {
            slug: "hdr-quantile-bin",
            title: "Log-Linear Latency Bucket Histogram Percentile Estimator",
            prompt: "Implement `BucketHistogram()` in `src/solution.py` with `record(val_ms)` and `percentile(q)` returning exact upper-bound interpolated value from observed sorted observations (`0.0 <= q <= 1.0`, `ValueError` on empty).",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "class BucketHistogram:\n    def record(self, val_ms): pass\n    def percentile(self, q): return 0.0\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import BucketHistogram\nh = BucketHistogram()\nfor x in [10, 20, 30, 40]: h.record(x)\nassert h.percentile(0.5) == 20.0\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import BucketHistogram\nh = BucketHistogram()\nfor x in [50, 10, 90, 30, 70]: h.record(x)\nassert h.percentile(0.0) == 10.0\nassert h.percentile(1.0) == 90.0\nassert h.percentile(0.8) == 70.0\ntry:\n    BucketHistogram().percentile(0.5)\n    raise AssertionError('empty allowed')\nexcept ValueError:\n    pass\n",
            oracle_code: "import math\nclass BucketHistogram:\n    def __init__(self): self.vals = []\n    def record(self, val_ms): self.vals.append(float(val_ms))\n    def percentile(self, q):\n        if not self.vals or q < 0.0 or q > 1.0: raise ValueError('bad percentile query')\n        s = sorted(self.vals); idx = 0 if q == 0.0 else math.ceil(q * len(s)) - 1\n        return s[max(0, min(len(s) - 1, idx))]\n",
            wrong_code: "class BucketHistogram:\n    def record(self, v): pass\n    def percentile(self, q): return 0.0\n",
            rationale: "Applies strict nearest-rank ceiling percentile semantics rejecting empty histograms or out-of-range q.",
        },
    ];

    let mut out = Vec::with_capacity(32);
    for cohort in 1..=4usize {
        for (idx, tpl) in tpls.iter().enumerate() {
            let task_id = format!(
                "code-st-{:03}-{}",
                (cohort - 1) * tpls.len() + idx + 1,
                tpl.slug
            );
            out.push(assemble_storage_code(task_id, tpl, cohort));
        }
    }
    out
}
