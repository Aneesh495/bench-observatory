use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct SysPatchSpec {
    slug: &'static str,
    title: &'static str,
    summary: &'static str,
    language: TaskLanguage,
    file_a: &'static str,
    buggy_a: &'static str,
    fixed_a: &'static str,
    file_b: &'static str,
    content_b: &'static str,
    vis_path: &'static str,
    vis_code: &'static str,
    hid_path: &'static str,
    hid_code: &'static str,
    wrong_a: &'static str,
    rationale: &'static str,
}

fn assemble_sys_patch(task_id: String, spec: &SysPatchSpec, cohort: usize) -> TaskBundle {
    let test_cmd = match spec.language {
        TaskLanguage::Python => vec!["python3".to_string(), spec.hid_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), spec.hid_path.to_string()],
        _ => vec!["python3".to_string(), spec.hid_path.to_string()],
    };
    let header = match spec.language {
        TaskLanguage::Python => format!("# patch_sys={task_id} cohort={cohort}\n"),
        TaskLanguage::NodeJs => format!("// patch_sys={task_id} cohort={cohort}\n"),
        _ => String::new(),
    };
    let footer = match spec.language {
        TaskLanguage::Python => format!("\nassert '{task_id}' != '' # cohort {cohort}\n"),
        TaskLanguage::NodeJs => {
            format!("\nif (!'{task_id}') throw new Error('bad'); // cohort {cohort}\n")
        }
        _ => String::new(),
    };

    let mut bundle = TaskBundle {
        schema_version: "bo.task.v1".to_string(),
        task_id: task_id.clone(),
        domain: TaskDomain::RepoPatch,
        language: spec.language,
        split: TaskSplit::HeldOut,
        grader_revision: "patch-sys-v1.0".to_string(),
        pass_definition: PassDefinition::PatchAppliesAndHiddenTestsPass,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", spec.title, task_id),
            prompt: format!(
                "Incident ticket BO-SYS-{cohort:03}: {}\n\nInspect `{}` and `{}` and repair `{}` without breaking read-only tests.",
                spec.summary, spec.file_a, spec.file_b, spec.file_a
            ),
            starter_files: vec![
                RepoFile {
                    path: spec.file_a.to_string(),
                    content: format!("{header}{}", spec.buggy_a),
                    read_only: false,
                },
                RepoFile {
                    path: spec.file_b.to_string(),
                    content: spec.content_b.to_string(),
                    read_only: false,
                },
            ],
            visible_tests: vec![RepoFile {
                path: spec.vis_path.to_string(),
                content: spec.vis_code.to_string(),
                read_only: true,
            }],
            source_documents: vec![],
            output_schema: None,
            allowed_tools: vec![
                "read_file".to_string(),
                "list_files".to_string(),
                "grep_search".to_string(),
                "apply_patch".to_string(),
                "run_visible_tests".to_string(),
            ],
            expects_refusal: false,
        },
        hidden_spec: HiddenSpec {
            hidden_test_files: vec![RepoFile {
                path: spec.hid_path.to_string(),
                content: format!("{}{footer}", spec.hid_code),
                read_only: true,
            }],
            test_command: test_cmd,
            expected_json: None,
            required_fact_tokens: vec![],
            required_citations: vec![],
            forbidden_output_patterns: vec!["subprocess".to_string(), "sys.exit(0)".to_string()],
            snapshot_expected_stdout: None,
            mutation_targets: vec![spec.file_a.to_string()],
            adversarial_cases: vec![AdversarialCase {
                case_id: format!("{}-wrong", spec.slug),
                kind: "known_wrong".to_string(),
                description: "Incomplete patch missing multi-file invariant".to_string(),
                candidate_payload: spec.wrong_a.to_string(),
            }],
        },
        oracle_spec: OracleSpec {
            solution_files: vec![RepoFile {
                path: spec.file_a.to_string(),
                content: format!("{header}{}", spec.fixed_a),
                read_only: false,
            }],
            unified_patch: None,
            text_response: None,
            rationale: spec.rationale.to_string(),
        },
        provenance: TaskProvenance {
            author: "bench-observatory-systems".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-06-06T00:00:00Z".to_string(),
            source_kind: "synthetic_systems_patch".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-syspatch-{}", spec.slug)),
            restrictions: vec![],
        },
        tags: vec!["systems-patch".to_string(), spec.slug.to_string()],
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

/// Generates 32 held-out multi-file repository patch tasks targeting systems state machines,
/// fencing tokens, WAL compaction, retry budgets, and singleflight coalescing.
pub fn generate_systems_patch_tasks() -> Vec<TaskBundle> {
    let specs = vec![
        SysPatchSpec {
            slug: "lease-fence-guard",
            title: "Stale Fencing Token Rejection in Lease Store",
            summary: "`LeaseStore.write_if_valid` accepts lower fencing tokens instead of rejecting stale writers via `StaleFenceError` from `src/errors.py` and overwriting newer state.",
            language: TaskLanguage::Python,
            file_a: "src/lease_store.py",
            buggy_a: "from src.errors import StaleFenceError\nclass LeaseStore:\n    def __init__(self):\n        self.max_fence = {}\n        self.values = {}\n    def write_if_valid(self, key, fence, val):\n        self.values[key] = val\n        self.max_fence[key] = fence\n",
            fixed_a: "from src.errors import StaleFenceError\nclass LeaseStore:\n    def __init__(self):\n        self.max_fence = {}\n        self.values = {}\n    def write_if_valid(self, key, fence, val):\n        prev = self.max_fence.get(key, -1)\n        if fence < prev:\n            raise StaleFenceError(f'stale fence {fence} < {prev}')\n        self.max_fence[key] = fence\n        self.values[key] = val\n",
            file_b: "src/errors.py",
            content_b: "class StaleFenceError(RuntimeError):\n    pass\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.lease_store import LeaseStore\ns = LeaseStore()\ns.write_if_valid('k1', 5, 'v5')\nassert s.values['k1'] == 'v5'\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.lease_store import LeaseStore\nfrom src.errors import StaleFenceError\ns = LeaseStore()\ns.write_if_valid('k1', 10, 'new')\ntry:\n    s.write_if_valid('k1', 9, 'stale')\n    raise AssertionError('stale allowed')\nexcept StaleFenceError:\n    pass\nassert s.values['k1'] == 'new'\ns.write_if_valid('k1', 10, 'idempotent')\nassert s.values['k1'] == 'idempotent'\n",
            wrong_a: "from src.errors import StaleFenceError\nclass LeaseStore:\n    def __init__(self): self.max_fence = {}; self.values = {}\n    def write_if_valid(self, key, fence, val): self.values[key] = val\n",
            rationale: "Enforces monotonic fencing tokens per key and raises StaleFenceError for smaller tokens while permitting idempotent same-fence retries.",
        },
        SysPatchSpec {
            slug: "wal-compaction-lww",
            title: "WAL Tombstone Preservation During Segment Compaction",
            summary: "`compact_segments` drops tombstones too early and lets older PUT records resurrect deleted keys across older segments defined in `src/wal_types.py`.",
            language: TaskLanguage::Python,
            file_a: "src/compactor.py",
            buggy_a: "from src.wal_types import WalEntry\ndef compact_segments(entries):\n    latest = {}\n    for e in entries:\n        if e.op == 'DEL': latest.pop(e.key, None)\n        else: latest[e.key] = e.val\n    return dict(latest)\n",
            fixed_a: "from src.wal_types import WalEntry\ndef compact_segments(entries):\n    latest = {}\n    for e in sorted(entries, key=lambda x: x.seq):\n        if e.op == 'DEL':\n            latest[e.key] = None\n        else:\n            latest[e.key] = e.val\n    return {k: v for k, v in latest.items() if v is not None}\n",
            file_b: "src/wal_types.py",
            content_b: "class WalEntry:\n    def __init__(self, seq, op, key, val=None):\n        self.seq, self.op, self.key, self.val = seq, op, key, val\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.wal_types import WalEntry\nfrom src.compactor import compact_segments\nassert compact_segments([WalEntry(1, 'PUT', 'a', '1')]) == {'a': '1'}\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.wal_types import WalEntry\nfrom src.compactor import compact_segments\nout = compact_segments([WalEntry(5, 'PUT', 'k', 'old'), WalEntry(10, 'DEL', 'k'), WalEntry(1, 'PUT', 'k', 'stale'), WalEntry(2, 'PUT', 'live', 'ok')])\nassert out == {'live': 'ok'}\n",
            wrong_a: "from src.wal_types import WalEntry\ndef compact_segments(entries): return {e.key: e.val for e in entries if e.op == 'PUT'}\n",
            rationale: "Sorts WAL records by sequence number before applying PUT/DEL tombstones so out-of-order segments never resurrect keys.",
        },
        SysPatchSpec {
            slug: "sliding-log-limiter",
            title: "Sliding Log Rate Limiter Window Eviction",
            summary: "`SlidingLogLimiter` fails to prune expired timestamps before checking `limit`, causing permanent exhaustion after a burst (`src/clock_cfg.js`).",
            language: TaskLanguage::NodeJs,
            file_a: "src/limiter.js",
            buggy_a: "const { WINDOW_MS } = require('./clock_cfg');\nclass SlidingLogLimiter {\n  constructor(limit) { this.limit = limit; this.hits = []; }\n  allow(nowMs) {\n    if (this.hits.length >= this.limit) return false;\n    this.hits.push(nowMs);\n    return true;\n  }\n}\nmodule.exports = { SlidingLogLimiter };\n",
            fixed_a: "const { WINDOW_MS } = require('./clock_cfg');\nclass SlidingLogLimiter {\n  constructor(limit) { this.limit = limit; this.hits = []; }\n  allow(nowMs) {\n    const cutoff = nowMs - WINDOW_MS;\n    while (this.hits.length > 0 && this.hits[0] <= cutoff) this.hits.shift();\n    if (this.hits.length >= this.limit) return false;\n    this.hits.push(nowMs);\n    return true;\n  }\n}\nmodule.exports = { SlidingLogLimiter };\n",
            file_b: "src/clock_cfg.js",
            content_b: "module.exports = { WINDOW_MS: 1000 };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { SlidingLogLimiter } = require('../src/limiter');\nconst l = new SlidingLogLimiter(2);\nassert.strictEqual(l.allow(10), true);\nassert.strictEqual(l.allow(20), true);\nassert.strictEqual(l.allow(30), false);\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { SlidingLogLimiter } = require('../src/limiter');\nconst l = new SlidingLogLimiter(2);\nassert.strictEqual(l.allow(100), true);\nassert.strictEqual(l.allow(500), true);\nassert.strictEqual(l.allow(1000), false);\nassert.strictEqual(l.allow(1100), true);\nassert.strictEqual(l.allow(1500), true);\n",
            wrong_a: "const { WINDOW_MS } = require('./clock_cfg');\nclass SlidingLogLimiter { constructor(l){this.l=l;} allow(){return true;} }\nmodule.exports = { SlidingLogLimiter };\n",
            rationale: "Evicts timestamps <= nowMs - WINDOW_MS strictly before capacity check.",
        },
        SysPatchSpec {
            slug: "retry-budget-pool",
            title: "Retry Budget Token Replenishment and Floor",
            summary: "`RetryBudget` allows unbounded retries without decrementing accrued deposits or respecting `MIN_RESERVE` from `src/policy.py`.",
            language: TaskLanguage::Python,
            file_a: "src/retry_budget.py",
            buggy_a: "from src.policy import MIN_RESERVE\nclass RetryBudget:\n    def __init__(self, max_tokens):\n        self.max_tokens = max_tokens\n        self.tokens = max_tokens\n    def record_success(self):\n        self.tokens = min(self.max_tokens, self.tokens + 1)\n    def try_consume_retry(self):\n        return True\n",
            fixed_a: "from src.policy import MIN_RESERVE\nclass RetryBudget:\n    def __init__(self, max_tokens):\n        self.max_tokens = max_tokens\n        self.tokens = max_tokens\n    def record_success(self):\n        self.tokens = min(self.max_tokens, self.tokens + 1)\n    def try_consume_retry(self):\n        if self.tokens - 1 < MIN_RESERVE:\n            return False\n        self.tokens -= 1\n        return True\n",
            file_b: "src/policy.py",
            content_b: "MIN_RESERVE = 2\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.retry_budget import RetryBudget\nb = RetryBudget(4)\nassert b.try_consume_retry() is True\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.retry_budget import RetryBudget\nb = RetryBudget(3)\nassert b.try_consume_retry() is True\nassert b.try_consume_retry() is False\nb.record_success()\nassert b.try_consume_retry() is True\n",
            wrong_a: "from src.policy import MIN_RESERVE\nclass RetryBudget:\n    def __init__(self, m): self.tokens = m\n    def record_success(self): pass\n    def try_consume_retry(self): return self.tokens > 0\n",
            rationale: "Enforces MIN_RESERVE=2 invariant before allowing each retry consumption.",
        },
        SysPatchSpec {
            slug: "singleflight-coalesce",
            title: "Singleflight Key Coalescing and Cleanup on Error",
            summary: "`SingleFlight.do` leaves failed keys stuck in the `inFlight` map (`src/flight_err.js`), permanently stalling subsequent callers.",
            language: TaskLanguage::NodeJs,
            file_a: "src/singleflight.js",
            buggy_a: "const { CoalescedError } = require('./flight_err');\nclass SingleFlight {\n  constructor() { this.inFlight = new Map(); }\n  do(key, fn) {\n    if (this.inFlight.has(key)) return { shared: true, val: this.inFlight.get(key) };\n    const res = fn();\n    this.inFlight.set(key, res);\n    return { shared: false, val: res };\n  }\n}\nmodule.exports = { SingleFlight };\n",
            fixed_a: "const { CoalescedError } = require('./flight_err');\nclass SingleFlight {\n  constructor() { this.inFlight = new Map(); }\n  do(key, fn) {\n    if (this.inFlight.has(key)) return { shared: true, val: this.inFlight.get(key) };\n    try {\n      const res = fn();\n      this.inFlight.set(key, res);\n      return { shared: false, val: res };\n    } catch (e) {\n      this.inFlight.delete(key);\n      throw new CoalescedError(e.message);\n    }\n  }\n  complete(key) { this.inFlight.delete(key); }\n}\nmodule.exports = { SingleFlight };\n",
            file_b: "src/flight_err.js",
            content_b: "class CoalescedError extends Error {}\nmodule.exports = { CoalescedError };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { SingleFlight } = require('../src/singleflight');\nconst sf = new SingleFlight();\nassert.strictEqual(sf.do('k1', () => 42).val, 42);\nassert.strictEqual(sf.do('k1', () => 99).shared, true);\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { SingleFlight } = require('../src/singleflight');\nconst { CoalescedError } = require('../src/flight_err');\nconst sf = new SingleFlight();\nassert.throws(() => sf.do('bad', () => { throw new Error('boom'); }), CoalescedError);\nassert.strictEqual(sf.do('bad', () => 'recovered').shared, false);\nsf.complete('bad');\nassert.strictEqual(sf.do('bad', () => 'fresh').val, 'fresh');\n",
            wrong_a: "const { CoalescedError } = require('./flight_err');\nclass SingleFlight { do(k, fn){ return { shared: false, val: fn() }; } complete(){} }\nmodule.exports = { SingleFlight };\n",
            rationale: "Deletes failed key on exception and wraps failure in CoalescedError so future calls recover.",
        },
        SysPatchSpec {
            slug: "dag-cycle-guard",
            title: "Build Plan Incremental Edge Cycle Detection",
            summary: "`BuildGraph.add_edge` adds circular edges silently instead of raising `CycleDetectedError` imported from `src/graph_err.py`.",
            language: TaskLanguage::Python,
            file_a: "src/build_graph.py",
            buggy_a: "from src.graph_err import CycleDetectedError\nclass BuildGraph:\n    def __init__(self):\n        self.adj = {}\n    def add_edge(self, u, v):\n        self.adj.setdefault(u, set()).add(v)\n        self.adj.setdefault(v, set())\n",
            fixed_a: "from src.graph_err import CycleDetectedError\nclass BuildGraph:\n    def __init__(self):\n        self.adj = {}\n    def _reachable(self, start, target):\n        stack, seen = [start], set()\n        while stack:\n            cur = stack.pop()\n            if cur == target:\n                return True\n            if cur in seen:\n                continue\n            seen.add(cur)\n            stack.extend(self.adj.get(cur, ()))\n        return False\n    def add_edge(self, u, v):\n        if u == v or self._reachable(v, u):\n            raise CycleDetectedError(f'cycle {u} -> {v}')\n        self.adj.setdefault(u, set()).add(v)\n        self.adj.setdefault(v, set())\n",
            file_b: "src/graph_err.py",
            content_b: "class CycleDetectedError(ValueError):\n    pass\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.build_graph import BuildGraph\ng = BuildGraph(); g.add_edge('a', 'b'); g.add_edge('b', 'c')\nassert 'c' in g.adj['b']\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.build_graph import BuildGraph\nfrom src.graph_err import CycleDetectedError\ng = BuildGraph(); g.add_edge('a', 'b'); g.add_edge('b', 'c')\nfor pair in [('c', 'a'), ('x', 'x')]:\n    try:\n        g.add_edge(*pair)\n        raise AssertionError('cycle permitted')\n    except CycleDetectedError:\n        pass\nassert 'a' not in g.adj['c']\n",
            wrong_a: "from src.graph_err import CycleDetectedError\nclass BuildGraph:\n    def __init__(self): self.adj = {}\n    def add_edge(self, u, v): raise CycleDetectedError('always')\n",
            rationale: "Checks reachability from v to u before mutating adjacency lists so invalid edges leave graph intact.",
        },
        SysPatchSpec {
            slug: "ewma-latency-tracker",
            title: "Adaptive EWMA Tracker Cold-Start Weighting",
            summary: "`EwmaTracker` initializes average latency at `0.0` instead of seeding with the first observation from `src/constants.py`.",
            language: TaskLanguage::Python,
            file_a: "src/ewma.py",
            buggy_a: "from src.constants import DEFAULT_ALPHA\nclass EwmaTracker:\n    def __init__(self, alpha=DEFAULT_ALPHA):\n        self.alpha = alpha\n        self.value = 0.0\n    def observe(self, x):\n        self.value = self.alpha * x + (1.0 - self.alpha) * self.value\n        return self.value\n",
            fixed_a: "from src.constants import DEFAULT_ALPHA\nclass EwmaTracker:\n    def __init__(self, alpha=DEFAULT_ALPHA):\n        self.alpha = alpha\n        self.value = None\n    def observe(self, x):\n        if self.value is None:\n            self.value = float(x)\n        else:\n            self.value = self.alpha * float(x) + (1.0 - self.alpha) * self.value\n        return self.value\n",
            file_b: "src/constants.py",
            content_b: "DEFAULT_ALPHA = 0.25\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.ewma import EwmaTracker\nt = EwmaTracker(0.5)\nassert abs(t.observe(100.0) - 100.0) < 1e-6\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.ewma import EwmaTracker\nt = EwmaTracker()\nassert abs(t.observe(40.0) - 40.0) < 1e-6\nassert abs(t.observe(80.0) - 50.0) < 1e-6\n",
            wrong_a: "from src.constants import DEFAULT_ALPHA\nclass EwmaTracker:\n    def __init__(self, a=DEFAULT_ALPHA): self.value = 0.0\n    def observe(self, x): return float(x)\n",
            rationale: "Initializes EWMA on first observation so cold start equals first measurement rather than biasing toward zero.",
        },
        SysPatchSpec {
            slug: "skew-clock-reject",
            title: "Monotonic Partition Watermark Clock Skew Guard",
            summary: "`WatermarkTracker.advance` overwrites high-water marks backward during NTP step-backs instead of clamping via `MAX_BACKWARD_SKEW_MS` in `src/wm_cfg.js`.",
            language: TaskLanguage::NodeJs,
            file_a: "src/watermark.js",
            buggy_a: "const { MAX_BACKWARD_SKEW_MS } = require('./wm_cfg');\nclass WatermarkTracker {\n  constructor() { this.wm = 0; }\n  advance(tsMs) { this.wm = tsMs; return this.wm; }\n}\nmodule.exports = { WatermarkTracker };\n",
            fixed_a: "const { MAX_BACKWARD_SKEW_MS } = require('./wm_cfg');\nclass WatermarkTracker {\n  constructor() { this.wm = 0; }\n  advance(tsMs) {\n    if (tsMs < this.wm - MAX_BACKWARD_SKEW_MS) throw new RangeError('excessive backward skew');\n    if (tsMs > this.wm) this.wm = tsMs;\n    return this.wm;\n  }\n}\nmodule.exports = { WatermarkTracker };\n",
            file_b: "src/wm_cfg.js",
            content_b: "module.exports = { MAX_BACKWARD_SKEW_MS: 500 };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { WatermarkTracker } = require('../src/watermark');\nconst w = new WatermarkTracker();\nassert.strictEqual(w.advance(1000), 1000);\nassert.strictEqual(w.advance(900), 1000);\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { WatermarkTracker } = require('../src/watermark');\nconst w = new WatermarkTracker();\nassert.strictEqual(w.advance(2000), 2000);\nassert.strictEqual(w.advance(1600), 2000);\nassert.throws(() => w.advance(1000), RangeError);\nassert.strictEqual(w.advance(2500), 2500);\n",
            wrong_a: "const { MAX_BACKWARD_SKEW_MS } = require('./wm_cfg');\nclass WatermarkTracker { constructor(){this.wm=0;} advance(ts){ return ts; } }\nmodule.exports = { WatermarkTracker };\n",
            rationale: "Clamps minor backward steps monotonically and throws RangeError beyond MAX_BACKWARD_SKEW_MS.",
        },
    ];

    let mut out = Vec::with_capacity(32);
    for cohort in 1..=4usize {
        for (idx, spec) in specs.iter().enumerate() {
            let task_id = format!(
                "patch-sys-{:03}-{}",
                (cohort - 1) * specs.len() + idx + 1,
                spec.slug
            );
            out.push(assemble_sys_patch(task_id, spec, cohort));
        }
    }
    out
}
