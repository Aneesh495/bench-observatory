use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct StoragePatchSpec {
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

fn assemble_st_patch(task_id: String, spec: &StoragePatchSpec, cohort: usize) -> TaskBundle {
    let test_cmd = match spec.language {
        TaskLanguage::Python => vec!["python3".to_string(), spec.hid_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), spec.hid_path.to_string()],
        _ => vec!["python3".to_string(), spec.hid_path.to_string()],
    };
    let header = match spec.language {
        TaskLanguage::Python => format!("# patch_st={task_id} cohort={cohort}\n"),
        TaskLanguage::NodeJs => format!("// patch_st={task_id} cohort={cohort}\n"),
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
        grader_revision: "patch-st-v1.0".to_string(),
        pass_definition: PassDefinition::PatchAppliesAndHiddenTestsPass,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", spec.title, task_id),
            prompt: format!(
                "Incident ticket BO-ST-{cohort:03}: {}\n\nInspect `{}` and `{}` and repair `{}` safely.",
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
                description: "Drops storage page pin or SQL NULL semantics".to_string(),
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
            author: "bench-observatory-storage".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-06-21T00:00:00Z".to_string(),
            source_kind: "synthetic_storage_patch".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-stpatch-{}", spec.slug)),
            restrictions: vec![],
        },
        tags: vec!["storage-patch".to_string(), spec.slug.to_string()],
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

/// Generates 32 held-out multi-file repository patches targeting buffer pool pinning,
/// unique-index NULL semantics, fuzzy checkpoints, and compaction triggers.
pub fn generate_storage_patch_tasks() -> Vec<TaskBundle> {
    let specs = vec![
        StoragePatchSpec {
            slug: "bufpool-pin-evict",
            title: "Buffer Pool Pinned Page Eviction Guard",
            summary: "`BufferPool.evict_victim` evicts pages with active `pin_count > 0` instead of skipping pinned frames and raising `BufferFullError` (`src/bp_err.py`).",
            language: TaskLanguage::Python,
            file_a: "src/buffer_pool.py",
            buggy_a: "from src.bp_err import BufferFullError\nclass BufferPool:\n    def __init__(self, cap): self.cap = cap; self.frames = []\n    def load_or_pin(self, pid):\n        for f in self.frames:\n            if f['pid'] == pid: f['pins'] += 1; return\n        if len(self.frames) >= self.cap: self.frames.pop(0)\n        self.frames.append({'pid': pid, 'pins': 1})\n    def unpin(self, pid):\n        for f in self.frames:\n            if f['pid'] == pid and f['pins'] > 0: f['pins'] -= 1\n",
            fixed_a: "from src.bp_err import BufferFullError\nclass BufferPool:\n    def __init__(self, cap): self.cap = cap; self.frames = []\n    def load_or_pin(self, pid):\n        for idx, f in enumerate(self.frames):\n            if f['pid'] == pid:\n                f['pins'] += 1\n                self.frames.append(self.frames.pop(idx))\n                return\n        if len(self.frames) >= self.cap:\n            vic = next((i for i, f in enumerate(self.frames) if f['pins'] == 0), None)\n            if vic is None: raise BufferFullError('all frames pinned')\n            self.frames.pop(vic)\n        self.frames.append({'pid': pid, 'pins': 1})\n    def unpin(self, pid):\n        for f in self.frames:\n            if f['pid'] == pid and f['pins'] > 0: f['pins'] -= 1\n",
            file_b: "src/bp_err.py",
            content_b: "class BufferFullError(RuntimeError):\n    pass\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.buffer_pool import BufferPool\nbp = BufferPool(2); bp.load_or_pin(1); bp.unpin(1); bp.load_or_pin(2); bp.load_or_pin(3)\nassert [f['pid'] for f in bp.frames] == [2, 3]\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.buffer_pool import BufferPool\nfrom src.bp_err import BufferFullError\nbp = BufferPool(2); bp.load_or_pin(1); bp.load_or_pin(2); bp.unpin(2)\nbp.load_or_pin(3)\nassert sorted(f['pid'] for f in bp.frames) == [1, 3]\ntry:\n    bp.load_or_pin(4)\n    raise AssertionError('evicted pinned page')\nexcept BufferFullError:\n    pass\n",
            wrong_a: "from src.bp_err import BufferFullError\nclass BufferPool:\n    def __init__(self,c): self.frames=[]\n    def load_or_pin(self,p): raise BufferFullError('x')\n    def unpin(self,p): pass\n",
            rationale: "Moves pinned hit to MRU tail and only evicts first frame with pins == 0, raising BufferFullError when none unpinned.",
        },
        StoragePatchSpec {
            slug: "unique-null-index",
            title: "SQL Standard NULL Distinctness in Unique Index Constraint",
            summary: "`UniqueIndex.insert` treats multiple `null` keys (`src/idx_err.js`) as duplicate collisions instead of allowing arbitrarily many NULLs per SQL-92.",
            language: TaskLanguage::NodeJs,
            file_a: "src/unique_idx.js",
            buggy_a: "const { DuplicateKeyError } = require('./idx_err');\nclass UniqueIndex {\n  constructor() { this.keys = new Map(); }\n  insert(key, rowId) {\n    if (this.keys.has(key)) throw new DuplicateKeyError(String(key));\n    this.keys.set(key, rowId);\n  }\n}\nmodule.exports = { UniqueIndex };\n",
            fixed_a: "const { DuplicateKeyError } = require('./idx_err');\nclass UniqueIndex {\n  constructor() { this.keys = new Map(); this.nullRows = []; }\n  insert(key, rowId) {\n    if (key === null || key === undefined) { this.nullRows.push(rowId); return; }\n    if (this.keys.has(key)) throw new DuplicateKeyError(String(key));\n    this.keys.set(key, rowId);\n  }\n}\nmodule.exports = { UniqueIndex };\n",
            file_b: "src/idx_err.js",
            content_b: "class DuplicateKeyError extends Error {}\nmodule.exports = { DuplicateKeyError };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { UniqueIndex } = require('../src/unique_idx');\nconst idx = new UniqueIndex(); idx.insert('a', 1); idx.insert(null, 2); idx.insert(null, 3);\nassert.strictEqual(idx.nullRows.length, 2);\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { UniqueIndex } = require('../src/unique_idx');\nconst { DuplicateKeyError } = require('../src/idx_err');\nconst idx = new UniqueIndex(); idx.insert(null, 1); idx.insert(null, 2); idx.insert('u1', 3);\nassert.throws(() => idx.insert('u1', 4), DuplicateKeyError);\nassert.strictEqual(idx.nullRows.length, 2);\n",
            wrong_a: "const { DuplicateKeyError } = require('./idx_err');\nclass UniqueIndex { insert(){} }\nmodule.exports = { UniqueIndex };\n",
            rationale: "Excludes NULL/undefined from unique collision checks while still throwing DuplicateKeyError on non-null duplicates.",
        },
        StoragePatchSpec {
            slug: "checkpoint-rec-lsn",
            title: "ARIES Fuzzy Checkpoint Redo Start LSN Calculation",
            summary: "`compute_redo_lsn` uses `master_lsn` directly instead of taking `min(master_lsn, min(dirty_page_table.values()))` (`src/dpt.py`).",
            language: TaskLanguage::Python,
            file_a: "src/ckpt.py",
            buggy_a: "from src.dpt import min_rec_lsn\ndef compute_redo_lsn(master_lsn, dirty_pages):\n    return master_lsn\n",
            fixed_a: "from src.dpt import min_rec_lsn\ndef compute_redo_lsn(master_lsn, dirty_pages):\n    oldest_dirty = min_rec_lsn(dirty_pages)\n    return master_lsn if oldest_dirty is None else min(master_lsn, oldest_dirty)\n",
            file_b: "src/dpt.py",
            content_b: "def min_rec_lsn(dpt): return min(dpt.values()) if dpt else None\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.ckpt import compute_redo_lsn\nassert compute_redo_lsn(100, {1: 40, 2: 120}) == 40\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.ckpt import compute_redo_lsn\nassert compute_redo_lsn(500, {}) == 500\nassert compute_redo_lsn(500, {'p1': 320, 'p2': 610}) == 320\nassert compute_redo_lsn(200, {'p1': 350}) == 200\n",
            wrong_a: "from src.dpt import min_rec_lsn\ndef compute_redo_lsn(m, d): return 0\n",
            rationale: "Starts ARIES redo scan from min(master_lsn, min recLSN) or master_lsn when DPT is empty.",
        },
        StoragePatchSpec {
            slug: "readonly-txn-guard",
            title: "Read-Only Transaction Mutation Enforcement Guard",
            summary: "`TxnHandle.put` permits mutations when `read_only=True` instead of raising `ReadOnlyTxnError` from `src/txn_mode.py`.",
            language: TaskLanguage::Python,
            file_a: "src/txn_handle.py",
            buggy_a: "from src.txn_mode import ReadOnlyTxnError\nclass TxnHandle:\n    def __init__(self, store, read_only=False):\n        self.store, self.read_only = store, read_only\n    def get(self, k): return self.store.get(k)\n    def put(self, k, v): self.store[k] = v\n",
            fixed_a: "from src.txn_mode import ReadOnlyTxnError\nclass TxnHandle:\n    def __init__(self, store, read_only=False):\n        self.store, self.read_only = store, read_only\n    def get(self, k): return self.store.get(k)\n    def put(self, k, v):\n        if self.read_only:\n            raise ReadOnlyTxnError(f'cannot write key {k} in read-only txn')\n        self.store[k] = v\n",
            file_b: "src/txn_mode.py",
            content_b: "class ReadOnlyTxnError(PermissionError):\n    pass\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.txn_handle import TxnHandle\nrw = TxnHandle({}, read_only=False); rw.put('k', 1)\nassert rw.get('k') == 1\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.txn_handle import TxnHandle\nfrom src.txn_mode import ReadOnlyTxnError\ns = {'k': 1}; ro = TxnHandle(s, read_only=True)\nassert ro.get('k') == 1\ntry:\n    ro.put('k', 99)\n    raise AssertionError('write succeeded in read-only txn')\nexcept ReadOnlyTxnError:\n    pass\nassert s['k'] == 1\n",
            wrong_a: "from src.txn_mode import ReadOnlyTxnError\nclass TxnHandle:\n    def __init__(self,s,ro=False): self.store=s\n    def get(self,k): return None\n    def put(self,k,v): raise ReadOnlyTxnError('ro')\n",
            rationale: "Raises ReadOnlyTxnError before modifying underlying store when read_only=True.",
        },
        StoragePatchSpec {
            slug: "compaction-score-pick",
            title: "LSM Level Compaction Debt Ratio Picker",
            summary: "`pickLevelToCompact` picks L0 unconditionally instead of scoring `bytes / limitBytes` ratios (`src/lvl_cfg.js`) above threshold `1.0`.",
            language: TaskLanguage::NodeJs,
            file_a: "src/compact_pick.js",
            buggy_a: "const { MAX_BYTES_L1 } = require('./lvl_cfg');\nfunction pickLevelToCompact(levelBytes) {\n  return levelBytes[0] > 0 ? 0 : null;\n}\nmodule.exports = { pickLevelToCompact };\n",
            fixed_a: "const { MAX_BYTES_L1, GROWTH_FACTOR } = require('./lvl_cfg');\nfunction pickLevelToCompact(levelBytes) {\n  let bestLvl = null; let bestScore = 1.0;\n  for (let i = 0; i < levelBytes.length; i++) {\n    const limit = MAX_BYTES_L1 * (GROWTH_FACTOR ** i);\n    const score = levelBytes[i] / limit;\n    if (score > bestScore) { bestScore = score; bestLvl = i; }\n  }\n  return bestLvl;\n}\nmodule.exports = { pickLevelToCompact };\n",
            file_b: "src/lvl_cfg.js",
            content_b: "module.exports = { MAX_BYTES_L1: 1000, GROWTH_FACTOR: 10 };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { pickLevelToCompact } = require('../src/compact_pick');\nassert.strictEqual(pickLevelToCompact([500, 12000]), 1);\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { pickLevelToCompact } = require('../src/compact_pick');\nassert.strictEqual(pickLevelToCompact([1000, 10000]), null);\nassert.strictEqual(pickLevelToCompact([2000, 50000]), 0);\nassert.strictEqual(pickLevelToCompact([500, 5000, 150000]), 2);\n",
            wrong_a: "const { MAX_BYTES_L1 } = require('./lvl_cfg');\nfunction pickLevelToCompact(){return 0;}\nmodule.exports={pickLevelToCompact};\n",
            rationale: "Selects level maximizing size/budget strictly > 1.0, returning null when all levels within limits.",
        },
        StoragePatchSpec {
            slug: "bloom-slice-probe",
            title: "Byte-Bounded SSTable Filter Bitset Probe Alignment",
            summary: "`probe_bitset` clamps bit indices via wrong length multiplier instead of `len(bitset) * 8` (`src/bit_helpers.py`).",
            language: TaskLanguage::Python,
            file_a: "src/sst_filter.py",
            buggy_a: "from src.bit_helpers import bit_is_set\ndef probe_bitset(bitset_bytes, hashes):\n    n_bits = len(bitset_bytes)\n    return all(bit_is_set(bitset_bytes, h % n_bits) for h in hashes)\n",
            fixed_a: "from src.bit_helpers import bit_is_set\ndef probe_bitset(bitset_bytes, hashes):\n    if not bitset_bytes: return False\n    n_bits = len(bitset_bytes) * 8\n    return all(bit_is_set(bitset_bytes, h % n_bits) for h in hashes)\n",
            file_b: "src/bit_helpers.py",
            content_b: "def bit_is_set(b, bit_idx): return ((b[bit_idx // 8] >> (bit_idx % 8)) & 1) == 1\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.sst_filter import probe_bitset\nassert probe_bitset(bytes([0xff, 0xff]), [9, 15]) is True\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.sst_filter import probe_bitset\nassert probe_bitset(bytes([0x00, 0x80]), [15]) is True\nassert probe_bitset(bytes([0x01, 0x00]), [1]) is False\nassert probe_bitset(b'', [0]) is False\n",
            wrong_a: "from src.bit_helpers import bit_is_set\ndef probe_bitset(b, h): return False\n",
            rationale: "Computes total bit space as len(bitset_bytes) * 8 and rejects empty bitsets safely.",
        },
        StoragePatchSpec {
            slug: "memtable-flush-seq",
            title: "Immutable Memtable Sequence Freeze Before Flush",
            summary: "`MemtableManager.rotateAndFlush` drops active entries when rotating (`src/mt_types.js`) instead of moving frozen memtables into the flush queue.",
            language: TaskLanguage::NodeJs,
            file_a: "src/memtable.js",
            buggy_a: "const { createEmpty } = require('./mt_types');\nclass MemtableManager {\n  constructor() { this.active = createEmpty(); this.imm = []; }\n  put(k, v) { this.active.set(k, v); }\n  rotate() { this.active = createEmpty(); }\n  get(k) { return this.active.get(k); }\n}\nmodule.exports = { MemtableManager };\n",
            fixed_a: "const { createEmpty } = require('./mt_types');\nclass MemtableManager {\n  constructor() { this.active = createEmpty(); this.imm = []; }\n  put(k, v) { this.active.set(k, v); }\n  rotate() { if (this.active.size > 0) { this.imm.unshift(this.active); this.active = createEmpty(); } }\n  get(k) {\n    if (this.active.has(k)) return this.active.get(k);\n    for (const m of this.imm) if (m.has(k)) return m.get(k);\n    return undefined;\n  }\n}\nmodule.exports = { MemtableManager };\n",
            file_b: "src/mt_types.js",
            content_b: "function createEmpty() { return new Map(); }\nmodule.exports = { createEmpty };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { MemtableManager } = require('../src/memtable');\nconst m = new MemtableManager(); m.put('k1', 'v1'); m.rotate();\nassert.strictEqual(m.get('k1'), 'v1');\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { MemtableManager } = require('../src/memtable');\nconst m = new MemtableManager(); m.put('a', '1'); m.rotate(); m.put('a', '2'); m.rotate();\nassert.strictEqual(m.get('a'), '2');\nassert.strictEqual(m.imm.length, 2);\n",
            wrong_a: "const { createEmpty } = require('./mt_types');\nclass MemtableManager { put(){} rotate(){} get(){return undefined;} }\nmodule.exports = { MemtableManager };\n",
            rationale: "Pushes active non-empty memtable to newest-first immutable list and searches active then imm in order.",
        },
        StoragePatchSpec {
            slug: "group-commit-sync",
            title: "WAL Group-Commit Sync Barrier Flusher",
            summary: "`GroupCommitter.commit` issues an expensive fsync per caller without draining queued batch items up to `MAX_GROUP_SIZE` (`src/gc_cfg.py`).",
            language: TaskLanguage::Python,
            file_a: "src/group_commit.py",
            buggy_a: "from src.gc_cfg import MAX_GROUP_SIZE\nclass GroupCommitter:\n    def __init__(self, flush_fn): self.flush_fn = flush_fn; self.queue = []\n    def enqueue(self, item): self.queue.append(item)\n    def flush_batch(self):\n        if not self.queue: return 0\n        item = self.queue.pop(0)\n        self.flush_fn([item])\n        return 1\n",
            fixed_a: "from src.gc_cfg import MAX_GROUP_SIZE\nclass GroupCommitter:\n    def __init__(self, flush_fn): self.flush_fn = flush_fn; self.queue = []\n    def enqueue(self, item): self.queue.append(item)\n    def flush_batch(self):\n        if not self.queue: return 0\n        batch = self.queue[:MAX_GROUP_SIZE]\n        del self.queue[:MAX_GROUP_SIZE]\n        self.flush_fn(batch)\n        return len(batch)\n",
            file_b: "src/gc_cfg.py",
            content_b: "MAX_GROUP_SIZE = 4\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.group_commit import GroupCommitter\nbatches = []; gc = GroupCommitter(batches.append); gc.enqueue('a'); gc.enqueue('b')\nassert gc.flush_batch() == 2 and batches == [['a', 'b']]\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.group_commit import GroupCommitter\nbatches = []; gc = GroupCommitter(batches.append)\nfor i in range(6): gc.enqueue(i)\nassert gc.flush_batch() == 4 and gc.flush_batch() == 2 and gc.flush_batch() == 0\nassert batches == [[0,1,2,3], [4,5]]\n",
            wrong_a: "from src.gc_cfg import MAX_GROUP_SIZE\nclass GroupCommitter:\n    def __init__(self,f): self.q=[]\n    def enqueue(self,i): pass\n    def flush_batch(self): return 0\n",
            rationale: "Drains up to MAX_GROUP_SIZE pending entries per single flush_fn call in FIFO order.",
        },
    ];

    let mut out = Vec::with_capacity(32);
    for cohort in 1..=4usize {
        for (idx, spec) in specs.iter().enumerate() {
            let task_id = format!(
                "patch-st-{:03}-{}",
                (cohort - 1) * specs.len() + idx + 1,
                spec.slug
            );
            out.push(assemble_st_patch(task_id, spec, cohort));
        }
    }
    out
}
