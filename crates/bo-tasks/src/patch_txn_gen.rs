use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct TxnPatchSpec {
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

fn assemble_txn_patch(task_id: String, spec: &TxnPatchSpec, cohort: usize) -> TaskBundle {
    let test_cmd = match spec.language {
        TaskLanguage::Python => vec!["python3".to_string(), spec.hid_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), spec.hid_path.to_string()],
        _ => vec!["python3".to_string(), spec.hid_path.to_string()],
    };
    let header = match spec.language {
        TaskLanguage::Python => format!("# patch_txn={task_id} cohort={cohort}\n"),
        TaskLanguage::NodeJs => format!("// patch_txn={task_id} cohort={cohort}\n"),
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
        grader_revision: "patch-txn-v1.0".to_string(),
        pass_definition: PassDefinition::PatchAppliesAndHiddenTestsPass,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", spec.title, task_id),
            prompt: format!(
                "Incident ticket BO-TXN-{cohort:03}: {}\n\nInspect `{}` and `{}` and repair `{}` preserving atomicity and rollback invariants.",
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
                description: "Drops rollback or write-skew validation".to_string(),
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
            author: "bench-observatory-concurrency".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-06-12T00:00:00Z".to_string(),
            source_kind: "synthetic_txn_patch".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-txnpatch-{}", spec.slug)),
            restrictions: vec![],
        },
        tags: vec!["txn-patch".to_string(), spec.slug.to_string()],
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

/// Generates 32 held-out multi-file repository patch tasks covering atomic transaction logs,
/// SSI write-skew rejection, idempotency dedup, semaphore cleanup, and offset commits.
pub fn generate_txn_patch_tasks() -> Vec<TaskBundle> {
    let specs = vec![
        TxnPatchSpec {
            slug: "ssi-write-skew",
            title: "Serializable Snapshot Write-Skew Conflict Detector",
            summary: "`TxnCoordinator.commit` checks only direct write-write overlap and ignores read-set keys mutated by concurrent commits (`src/txn_err.py`), allowing SSI write skew.",
            language: TaskLanguage::Python,
            file_a: "src/coordinator.py",
            buggy_a: "from src.txn_err import SerializationError\nclass TxnCoordinator:\n    def __init__(self):\n        self.commits = []\n    def can_commit(self, start_ts, read_set, write_set):\n        for cts, _r, w in self.commits:\n            if cts > start_ts and (set(write_set) & set(w)):\n                return False\n        return True\n    def commit(self, commit_ts, start_ts, read_set, write_set):\n        if not self.can_commit(start_ts, read_set, write_set):\n            raise SerializationError('conflict')\n        self.commits.append((commit_ts, set(read_set), set(write_set)))\n",
            fixed_a: "from src.txn_err import SerializationError\nclass TxnCoordinator:\n    def __init__(self):\n        self.commits = []\n    def can_commit(self, start_ts, read_set, write_set):\n        rw = set(read_set) | set(write_set)\n        for cts, _r, w in self.commits:\n            if cts > start_ts and (rw & set(w)):\n                return False\n        return True\n    def commit(self, commit_ts, start_ts, read_set, write_set):\n        if not self.can_commit(start_ts, read_set, write_set):\n            raise SerializationError('conflict')\n        self.commits.append((commit_ts, set(read_set), set(write_set)))\n",
            file_b: "src/txn_err.py",
            content_b: "class SerializationError(RuntimeError):\n    pass\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.coordinator import TxnCoordinator\nc = TxnCoordinator()\nc.commit(5, 1, ['a'], ['b'])\nassert len(c.commits) == 1\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.coordinator import TxnCoordinator\nfrom src.txn_err import SerializationError\nc = TxnCoordinator()\nc.commit(10, 2, ['a', 'b'], ['a'])\ntry:\n    c.commit(11, 2, ['a', 'b'], ['b'])\n    raise AssertionError('write skew allowed')\nexcept SerializationError:\n    pass\nc.commit(12, 10, ['b'], ['b'])\nassert len(c.commits) == 2\n",
            wrong_a: "from src.txn_err import SerializationError\nclass TxnCoordinator:\n    def __init__(self): self.commits=[]\n    def can_commit(self, s, r, w): return True\n    def commit(self, ct, s, r, w): self.commits.append((ct,r,w))\n",
            rationale: "Checks overlap against (read_set | write_set) vs committed writes after start_ts.",
        },
        TxnPatchSpec {
            slug: "idemp-dedup-ttl",
            title: "Idempotency Key Cache Result Replay and Expiry",
            summary: "`IdempotencyStore.execute` never expires keys after `DEDUP_TTL_MS` in `src/cfg.js` and re-executes failed non-cached keys incorrectly.",
            language: TaskLanguage::NodeJs,
            file_a: "src/idemp.js",
            buggy_a: "const { DEDUP_TTL_MS } = require('./cfg');\nclass IdempotencyStore {\n  constructor() { this.seen = new Map(); }\n  execute(key, nowMs, fn) {\n    if (this.seen.has(key)) return { cached: true, result: this.seen.get(key).val };\n    const res = fn();\n    this.seen.set(key, { val: res, ts: nowMs });\n    return { cached: false, result: res };\n  }\n}\nmodule.exports = { IdempotencyStore };\n",
            fixed_a: "const { DEDUP_TTL_MS } = require('./cfg');\nclass IdempotencyStore {\n  constructor() { this.seen = new Map(); }\n  execute(key, nowMs, fn) {\n    const prev = this.seen.get(key);\n    if (prev && (nowMs - prev.ts) < DEDUP_TTL_MS) return { cached: true, result: prev.val };\n    const res = fn();\n    this.seen.set(key, { val: res, ts: nowMs });\n    return { cached: false, result: res };\n  }\n}\nmodule.exports = { IdempotencyStore };\n",
            file_b: "src/cfg.js",
            content_b: "module.exports = { DEDUP_TTL_MS: 5000 };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { IdempotencyStore } = require('../src/idemp');\nconst s = new IdempotencyStore();\nassert.deepStrictEqual(s.execute('k1', 100, () => 7), { cached: false, result: 7 });\nassert.deepStrictEqual(s.execute('k1', 200, () => 99), { cached: true, result: 7 });\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { IdempotencyStore } = require('../src/idemp');\nconst s = new IdempotencyStore();\nassert.strictEqual(s.execute('k', 1000, () => 'v1').result, 'v1');\nassert.strictEqual(s.execute('k', 5999, () => 'v2').cached, true);\nconst after = s.execute('k', 6000, () => 'v3');\nassert.deepStrictEqual(after, { cached: false, result: 'v3' });\n",
            wrong_a: "const { DEDUP_TTL_MS } = require('./cfg');\nclass IdempotencyStore { execute(k,n,fn){ return {cached:false, result:fn()}; } }\nmodule.exports = { IdempotencyStore };\n",
            rationale: "Honors strict (nowMs - prev.ts) < DEDUP_TTL_MS boundary for idempotent cache hit vs fresh execution.",
        },
        TxnPatchSpec {
            slug: "offset-watermark",
            title: "Contiguous Kafka-Like Consumer Offset Commit Barrier",
            summary: "`OffsetTracker.commit_contiguous` advances committed offset on out-of-order acks without waiting for gap closure (`src/types.py`), risking lost messages after crash.",
            language: TaskLanguage::Python,
            file_a: "src/offsets.py",
            buggy_a: "from src.types import CommitState\nclass OffsetTracker:\n    def __init__(self, start=0):\n        self.state = CommitState(start)\n    def ack(self, offset):\n        self.state.acked.add(offset)\n        self.state.committed = max(self.state.committed, offset + 1)\n        return self.state.committed\n",
            fixed_a: "from src.types import CommitState\nclass OffsetTracker:\n    def __init__(self, start=0):\n        self.state = CommitState(start)\n    def ack(self, offset):\n        if offset >= self.state.committed:\n            self.state.acked.add(offset)\n        while self.state.committed in self.state.acked:\n            self.state.acked.remove(self.state.committed)\n            self.state.committed += 1\n        return self.state.committed\n",
            file_b: "src/types.py",
            content_b: "class CommitState:\n    def __init__(self, committed=0):\n        self.committed = committed\n        self.acked = set()\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.offsets import OffsetTracker\nt = OffsetTracker(0)\nassert t.ack(0) == 1\nassert t.ack(1) == 2\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.offsets import OffsetTracker\nt = OffsetTracker(10)\nassert t.ack(12) == 10\nassert t.ack(11) == 10\nassert t.ack(10) == 13\nassert t.ack(10) == 13\n",
            wrong_a: "from src.types import CommitState\nclass OffsetTracker:\n    def __init__(self, s=0): self.state=CommitState(s)\n    def ack(self, o): return self.state.committed\n",
            rationale: "Advances high-watermark only step-by-step across contiguous acked offsets while dropping closed keys.",
        },
        TxnPatchSpec {
            slug: "semaphore-leak-guard",
            title: "Async Semaphore Permit Release on Worker Error",
            summary: "`PermitPool.runWithPermit` leaks concurrency permits whenever `fn()` throws (`src/pool_err.js`), starving subsequent tasks.",
            language: TaskLanguage::NodeJs,
            file_a: "src/pool.js",
            buggy_a: "const { PoolExhaustedError } = require('./pool_err');\nclass PermitPool {\n  constructor(maxPermits) { this.avail = maxPermits; }\n  runWithPermit(fn) {\n    if (this.avail <= 0) throw new PoolExhaustedError('exhausted');\n    this.avail -= 1;\n    const res = fn();\n    this.avail += 1;\n    return res;\n  }\n}\nmodule.exports = { PermitPool };\n",
            fixed_a: "const { PoolExhaustedError } = require('./pool_err');\nclass PermitPool {\n  constructor(maxPermits) { this.avail = maxPermits; }\n  runWithPermit(fn) {\n    if (this.avail <= 0) throw new PoolExhaustedError('exhausted');\n    this.avail -= 1;\n    try { return fn(); } finally { this.avail += 1; }\n  }\n}\nmodule.exports = { PermitPool };\n",
            file_b: "src/pool_err.js",
            content_b: "class PoolExhaustedError extends Error {}\nmodule.exports = { PoolExhaustedError };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { PermitPool } = require('../src/pool');\nconst p = new PermitPool(1);\nassert.strictEqual(p.runWithPermit(() => 99), 99);\nassert.strictEqual(p.avail, 1);\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { PermitPool } = require('../src/pool');\nconst { PoolExhaustedError } = require('../src/pool_err');\nconst p = new PermitPool(1);\nassert.throws(() => p.runWithPermit(() => { throw new Error('boom'); }));\nassert.strictEqual(p.avail, 1);\np.runWithPermit(() => {\n  assert.strictEqual(p.avail, 0);\n  assert.throws(() => p.runWithPermit(() => 1), PoolExhaustedError);\n});\nassert.strictEqual(p.avail, 1);\nassert.strictEqual(p.runWithPermit(() => 'ok'), 'ok');\n",
            wrong_a: "const { PoolExhaustedError } = require('./pool_err');\nclass PermitPool { constructor(m){this.avail=m;} runWithPermit(fn){return fn();} }\nmodule.exports = { PermitPool };\n",
            rationale: "Wraps callback execution in try/finally so permit count always restores on exception.",
        },
        TxnPatchSpec {
            slug: "mvcc-gc-watermark",
            title: "MVCC Garbage Collection Active Reader Pinning",
            summary: "`prune_versions` removes obsolete versions below `gc_ts` even when long-running snapshot readers (`active_snapshots` in `src/snap.py`) still pin older versions.",
            language: TaskLanguage::Python,
            file_a: "src/gc.py",
            buggy_a: "from src.snap import latest_below\ndef prune_versions(versions, gc_ts, active_snapshots):\n    return [v for v in versions if v[0] >= gc_ts]\n",
            fixed_a: "from src.snap import latest_below\ndef prune_versions(versions, gc_ts, active_snapshots):\n    floor = min(active_snapshots) if active_snapshots else gc_ts\n    effective = min(gc_ts, floor)\n    anchor = latest_below(versions, effective)\n    kept = [v for v in versions if v[0] >= effective]\n    if anchor is not None and anchor not in kept:\n        kept.insert(0, anchor)\n    return sorted(kept, key=lambda x: x[0])\n",
            file_b: "src/snap.py",
            content_b: "def latest_below(versions, ts):\n    cand = [v for v in versions if v[0] <= ts]\n    return max(cand, key=lambda x: x[0]) if cand else None\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.gc import prune_versions\nassert prune_versions([(1, 'a'), (5, 'b')], 4, []) == [(1, 'a'), (5, 'b')]\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.gc import prune_versions\nassert prune_versions([(1, 'v1'), (3, 'v2'), (10, 'v3')], 8, [4]) == [(3, 'v2'), (10, 'v3')]\nassert prune_versions([(1, 'v1'), (5, 'v2'), (9, 'v3')], 8, []) == [(5, 'v2'), (9, 'v3')]\n",
            wrong_a: "from src.snap import latest_below\ndef prune_versions(versions, gc_ts, active_snapshots): return list(versions)\n",
            rationale: "Caps GC horizon at min(gc_ts, min(active_snapshots)) and preserves the newest anchor version at or below effective horizon.",
        },
        TxnPatchSpec {
            slug: "batch-flush-order",
            title: "Deterministic Key-Order Preserving Micro-Batch Flusher",
            summary: "`BatchFlusher` drops tail partial chunks when `flush` is called and merges out-of-order batches across `MAX_BATCH` (`src/limits.py`).",
            language: TaskLanguage::Python,
            file_a: "src/flusher.py",
            buggy_a: "from src.limits import MAX_BATCH\nclass BatchFlusher:\n    def __init__(self): self.buf = []\n    def push(self, item): self.buf.append(item)\n    def drain_batches(self):\n        out = [self.buf[i:i+MAX_BATCH] for i in range(0, len(self.buf) - (len(self.buf) % MAX_BATCH), MAX_BATCH)]\n        self.buf = []\n        return out\n",
            fixed_a: "from src.limits import MAX_BATCH\nclass BatchFlusher:\n    def __init__(self): self.buf = []\n    def push(self, item): self.buf.append(item)\n    def drain_batches(self):\n        out = [self.buf[i:i+MAX_BATCH] for i in range(0, len(self.buf), MAX_BATCH)]\n        self.buf = []\n        return out\n",
            file_b: "src/limits.py",
            content_b: "MAX_BATCH = 3\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.flusher import BatchFlusher\nf = BatchFlusher()\nfor x in [1,2,3]: f.push(x)\nassert f.drain_batches() == [[1,2,3]]\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.flusher import BatchFlusher\nf = BatchFlusher()\nfor x in [1,2,3,4,5]: f.push(x)\nassert f.drain_batches() == [[1,2,3],[4,5]]\nassert f.drain_batches() == []\n",
            wrong_a: "from src.limits import MAX_BATCH\nclass BatchFlusher:\n    def __init__(self): self.buf=[]\n    def push(self,x): self.buf.append(x)\n    def drain_batches(self): return [self.buf]\n",
            rationale: "Slices complete buffer into chunks of MAX_BATCH including non-empty remainder before clearing buffer.",
        },
        TxnPatchSpec {
            slug: "quorum-write-ack",
            title: "Quorum Commit Responder Counting Distinct Replicas",
            summary: "`QuorumTracker.hasQuorum` counts duplicate retry acks from the same replica toward quorum size defined in `src/q_cfg.js`.",
            language: TaskLanguage::NodeJs,
            file_a: "src/quorum.js",
            buggy_a: "const { QUORUM_FACTOR } = require('./q_cfg');\nclass QuorumTracker {\n  constructor(totalNodes) { this.need = Math.floor(totalNodes * QUORUM_FACTOR) + 1; this.acks = []; }\n  ack(nodeId) { this.acks.push(nodeId); return this.acks.length >= this.need; }\n}\nmodule.exports = { QuorumTracker };\n",
            fixed_a: "const { QUORUM_FACTOR } = require('./q_cfg');\nclass QuorumTracker {\n  constructor(totalNodes) { this.need = Math.floor(totalNodes * QUORUM_FACTOR) + 1; this.acks = new Set(); }\n  ack(nodeId) { this.acks.add(nodeId); return this.acks.size >= this.need; }\n}\nmodule.exports = { QuorumTracker };\n",
            file_b: "src/q_cfg.js",
            content_b: "module.exports = { QUORUM_FACTOR: 0.5 };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { QuorumTracker } = require('../src/quorum');\nconst q = new QuorumTracker(3);\nassert.strictEqual(q.ack('n1'), false);\nassert.strictEqual(q.ack('n2'), true);\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { QuorumTracker } = require('../src/quorum');\nconst q = new QuorumTracker(5);\nassert.strictEqual(q.ack('n1'), false);\nassert.strictEqual(q.ack('n1'), false);\nassert.strictEqual(q.ack('n1'), false);\nassert.strictEqual(q.ack('n2'), false);\nassert.strictEqual(q.ack('n3'), true);\n",
            wrong_a: "const { QUORUM_FACTOR } = require('./q_cfg');\nclass QuorumTracker { constructor(n){} ack(){return true;} }\nmodule.exports = { QuorumTracker };\n",
            rationale: "Deduplicates replica acknowledgements in a Set before testing against majority quorum size.",
        },
        TxnPatchSpec {
            slug: "rollback-savepoint",
            title: "Nested Transaction Savepoint Stack Rollback",
            summary: "`KvSession.rollback_to` leaves child savepoint mutations intact instead of restoring prior shadow entries (`src/kv_types.py`).",
            language: TaskLanguage::Python,
            file_a: "src/kv_session.py",
            buggy_a: "from src.kv_types import SnapshotCopy\nclass KvSession:\n    def __init__(self, initial=None):\n        self.state = dict(initial or {})\n        self.savepoints = []\n    def savepoint(self): self.savepoints.append(dict(self.state))\n    def put(self, k, v): self.state[k] = v\n    def rollback_last(self):\n        if self.savepoints: self.savepoints.pop()\n",
            fixed_a: "from src.kv_types import SnapshotCopy\nclass KvSession:\n    def __init__(self, initial=None):\n        self.state = dict(initial or {})\n        self.savepoints = []\n    def savepoint(self): self.savepoints.append(SnapshotCopy.clone(self.state))\n    def put(self, k, v): self.state[k] = v\n    def rollback_last(self):\n        if self.savepoints: self.state = self.savepoints.pop()\n",
            file_b: "src/kv_types.py",
            content_b: "class SnapshotCopy:\n    @staticmethod\n    def clone(d): return dict(d)\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.kv_session import KvSession\ns = KvSession({'a': 1}); s.savepoint(); s.put('a', 9); s.rollback_last()\nassert s.state == {'a': 1}\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.kv_session import KvSession\ns = KvSession({'x': 1}); s.savepoint(); s.put('x', 2); s.put('y', 3)\ns.savepoint(); s.put('x', 99); s.rollback_last()\nassert s.state == {'x': 2, 'y': 3}\ns.rollback_last()\nassert s.state == {'x': 1}\n",
            wrong_a: "from src.kv_types import SnapshotCopy\nclass KvSession:\n    def __init__(self, initial=None): self.state={}; self.savepoints=[]\n    def savepoint(self): pass\n    def put(self,k,v): self.state[k]=v\n    def rollback_last(self): self.state.clear()\n",
            rationale: "Restores self.state from popped nested savepoint snapshot cleanly.",
        },
    ];

    let mut out = Vec::with_capacity(32);
    for cohort in 1..=4usize {
        for (idx, spec) in specs.iter().enumerate() {
            let task_id = format!(
                "patch-txn-{:03}-{}",
                (cohort - 1) * specs.len() + idx + 1,
                spec.slug
            );
            out.push(assemble_txn_patch(task_id, spec, cohort));
        }
    }
    out
}
