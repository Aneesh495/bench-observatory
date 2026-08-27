use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct StatePatchSpec {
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

fn assemble_state_patch(task_id: String, spec: &StatePatchSpec, cohort: usize) -> TaskBundle {
    let test_cmd = match spec.language {
        TaskLanguage::Python => vec!["python3".to_string(), spec.hid_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), spec.hid_path.to_string()],
        _ => vec!["python3".to_string(), spec.hid_path.to_string()],
    };
    let header = match spec.language {
        TaskLanguage::Python => format!("# patch_state={task_id} cohort={cohort}\n"),
        TaskLanguage::NodeJs => format!("// patch_state={task_id} cohort={cohort}\n"),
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
        grader_revision: "patch-state-v1.0".to_string(),
        pass_definition: PassDefinition::PatchAppliesAndHiddenTestsPass,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", spec.title, task_id),
            prompt: format!(
                "Incident ticket BO-SM-{cohort:03}: {}\n\nInspect `{}` and `{}` and repair `{}` cleanly.",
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
                description: "Drops state-machine security or expiry transition".to_string(),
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
            author: "bench-observatory-compilers".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-06-15T00:00:00Z".to_string(),
            source_kind: "synthetic_state_patch".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-smpatch-{}", spec.slug)),
            restrictions: vec![],
        },
        tags: vec!["state-patch".to_string(), spec.slug.to_string()],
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

/// Generates 32 held-out multi-file repository patches targeting connection pools,
/// archive path safety, WAL frame CRCs, and token bucket transitions.
pub fn generate_state_patch_tasks() -> Vec<TaskBundle> {
    let specs = vec![
        StatePatchSpec {
            slug: "conn-pool-evict",
            title: "Idle Keep-Alive Pool Stale Connection Eviction",
            summary: "`ConnPool.checkout` hands out stale sockets older than `MAX_IDLE_MS` (`src/pool_cfg.js`) instead of discarding expired idle entries.",
            language: TaskLanguage::NodeJs,
            file_a: "src/conn_pool.js",
            buggy_a: "const { MAX_IDLE_MS } = require('./pool_cfg');\nclass ConnPool {\n  constructor() { this.idle = []; }\n  checkin(id, nowMs) { this.idle.push({ id, ts: nowMs }); }\n  checkout(nowMs) { return this.idle.length ? this.idle.pop().id : null; }\n}\nmodule.exports = { ConnPool };\n",
            fixed_a: "const { MAX_IDLE_MS } = require('./pool_cfg');\nclass ConnPool {\n  constructor() { this.idle = []; }\n  checkin(id, nowMs) { this.idle.push({ id, ts: nowMs }); }\n  checkout(nowMs) {\n    while (this.idle.length > 0) {\n      const item = this.idle.pop();\n      if ((nowMs - item.ts) <= MAX_IDLE_MS) return item.id;\n    }\n    return null;\n  }\n}\nmodule.exports = { ConnPool };\n",
            file_b: "src/pool_cfg.js",
            content_b: "module.exports = { MAX_IDLE_MS: 30000 };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { ConnPool } = require('../src/conn_pool');\nconst p = new ConnPool(); p.checkin('c1', 1000);\nassert.strictEqual(p.checkout(5000), 'c1');\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { ConnPool } = require('../src/conn_pool');\nconst p = new ConnPool(); p.checkin('fresh', 50000); p.checkin('old', 1000);\nassert.strictEqual(p.checkout(55000), 'fresh');\nassert.strictEqual(p.checkout(55000), null);\n",
            wrong_a: "const { MAX_IDLE_MS } = require('./pool_cfg');\nclass ConnPool { checkin(){} checkout(){return null;} }\nmodule.exports = { ConnPool };\n",
            rationale: "Drains idle stack skipping entries with age > MAX_IDLE_MS.",
        },
        StatePatchSpec {
            slug: "tar-path-jail",
            title: "Archive Member Path Traversal and Symlink Escape Guard",
            summary: "`validate_member_path` permits parent directory `..` escapes and absolute targets instead of raising `ArchiveSecurityError` (`src/arch_err.py`).",
            language: TaskLanguage::Python,
            file_a: "src/arch_guard.py",
            buggy_a: "import posixpath\nfrom src.arch_err import ArchiveSecurityError\ndef validate_member_path(dest_root, member_name):\n    return posixpath.normpath(posixpath.join(dest_root, member_name))\n",
            fixed_a: "import posixpath\nfrom src.arch_err import ArchiveSecurityError\ndef validate_member_path(dest_root, member_name):\n    if not member_name or member_name.startswith('/') or '\\\\' in member_name:\n        raise ArchiveSecurityError('absolute or backslash path')\n    norm = posixpath.normpath(member_name)\n    if norm == '..' or norm.startswith('../') or norm == '.':\n        raise ArchiveSecurityError('traversal')\n    return posixpath.join(dest_root.rstrip('/'), norm)\n",
            file_b: "src/arch_err.py",
            content_b: "class ArchiveSecurityError(ValueError):\n    pass\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.arch_guard import validate_member_path\nassert validate_member_path('/srv/work', 'src/main.py') == '/srv/work/src/main.py'\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.arch_guard import validate_member_path\nfrom src.arch_err import ArchiveSecurityError\nfor bad in ['/etc/passwd', '../../root/.ssh', 'a/../../b', 'x\\\\y']:\n    try:\n        validate_member_path('/srv/work', bad)\n        raise AssertionError('escape permitted')\n    except ArchiveSecurityError:\n        pass\nassert validate_member_path('/srv/work', 'a/b/../c.py') == '/srv/work/a/c.py'\n",
            wrong_a: "from src.arch_err import ArchiveSecurityError\ndef validate_member_path(dest_root, member_name): raise ArchiveSecurityError('blocked')\n",
            rationale: "Normalizes relative posix paths cleanly while rejecting leading slashes, backslashes, and escaping parent traversal.",
        },
        StatePatchSpec {
            slug: "wal-crc-verify",
            title: "Write-Ahead Log Torn Frame Tail Truncation",
            summary: "`recover_wal_frames` aborts on partial tail frames and skips validating `expected_crc` from `src/crc32_util.py`.",
            language: TaskLanguage::Python,
            file_a: "src/wal_reader.py",
            buggy_a: "from src.crc32_util import frame_crc\ndef recover_wal_frames(records):\n    return [payload for payload, _crc in records]\n",
            fixed_a: "from src.crc32_util import frame_crc\ndef recover_wal_frames(records):\n    valid = []\n    for payload, chk in records:\n        if frame_crc(payload) != chk:\n            break\n        valid.append(payload)\n    return valid\n",
            file_b: "src/crc32_util.py",
            content_b: "import zlib\ndef frame_crc(s): return zlib.crc32(s.encode('utf-8')) & 0xffffffff\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.crc32_util import frame_crc\nfrom src.wal_reader import recover_wal_frames\nassert recover_wal_frames([('op1', frame_crc('op1'))]) == ['op1']\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.crc32_util import frame_crc\nfrom src.wal_reader import recover_wal_frames\nrecs = [('a', frame_crc('a')), ('torn', 12345), ('b', frame_crc('b'))]\nassert recover_wal_frames(recs) == ['a']\n",
            wrong_a: "from src.crc32_util import frame_crc\ndef recover_wal_frames(records): return []\n",
            rationale: "Stops WAL replay immediately upon encountering first CRC mismatch so post-torn entries never skip holes.",
        },
        StatePatchSpec {
            slug: "oauth-refresh-lock",
            title: "Expiring Token Refresh Horizon Safety Skew Buffer",
            summary: "`TokenManager.getValidToken` ignores `REFRESH_SKEW_SEC` (`src/auth_cfg.js`) and hands out tokens seconds before expiry.",
            language: TaskLanguage::NodeJs,
            file_a: "src/tok_mgr.js",
            buggy_a: "const { REFRESH_SKEW_SEC } = require('./auth_cfg');\nclass TokenManager {\n  constructor(fetchFn) { this.fetchFn = fetchFn; this.cached = null; }\n  getValidToken(nowSec) {\n    if (this.cached && nowSec < this.cached.exp) return this.cached.token;\n    this.cached = this.fetchFn(nowSec);\n    return this.cached.token;\n  }\n}\nmodule.exports = { TokenManager };\n",
            fixed_a: "const { REFRESH_SKEW_SEC } = require('./auth_cfg');\nclass TokenManager {\n  constructor(fetchFn) { this.fetchFn = fetchFn; this.cached = null; }\n  getValidToken(nowSec) {\n    if (this.cached && (nowSec + REFRESH_SKEW_SEC) < this.cached.exp) return this.cached.token;\n    this.cached = this.fetchFn(nowSec);\n    return this.cached.token;\n  }\n}\nmodule.exports = { TokenManager };\n",
            file_b: "src/auth_cfg.js",
            content_b: "module.exports = { REFRESH_SKEW_SEC: 30 };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { TokenManager } = require('../src/tok_mgr');\nlet calls = 0; const m = new TokenManager(t => ({ token: 't' + (++calls), exp: t + 100 }));\nassert.strictEqual(m.getValidToken(10), 't1');\nassert.strictEqual(m.getValidToken(20), 't1');\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { TokenManager } = require('../src/tok_mgr');\nlet calls = 0; const m = new TokenManager(t => ({ token: 't' + (++calls), exp: t + 100 }));\nassert.strictEqual(m.getValidToken(0), 't1');\nassert.strictEqual(m.getValidToken(69), 't1');\nassert.strictEqual(m.getValidToken(70), 't2');\n",
            wrong_a: "const { REFRESH_SKEW_SEC } = require('./auth_cfg');\nclass TokenManager { constructor(f){this.f=f;} getValidToken(t){return this.f(t).token;} }\nmodule.exports = { TokenManager };\n",
            rationale: "Refreshes cached token proactively once remaining lifetime <= REFRESH_SKEW_SEC.",
        },
        StatePatchSpec {
            slug: "prio-sched-aging",
            title: "Priority Queue Starvation Prevention via Bounded Aging",
            summary: "`pick_next_task` sorts strictly by base `priority` and permanently starves low-priority requests despite wait time defined in `src/aging_cfg.py`.",
            language: TaskLanguage::Python,
            file_a: "src/prio_q.py",
            buggy_a: "from src.aging_cfg import AGE_BOOST_WAIT_TICKS\ndef pick_next_task(tasks, now_tick):\n    if not tasks: return None\n    best = min(tasks, key=lambda t: (t['priority'], t['enqueued_at'], t['id']))\n    return best['id']\n",
            fixed_a: "from src.aging_cfg import AGE_BOOST_WAIT_TICKS\ndef pick_next_task(tasks, now_tick):\n    if not tasks: return None\n    def eff(t):\n        wait = max(0, now_tick - t['enqueued_at'])\n        return (t['priority'] - (wait // AGE_BOOST_WAIT_TICKS), t['enqueued_at'], t['id'])\n    return min(tasks, key=eff)['id']\n",
            file_b: "src/aging_cfg.py",
            content_b: "AGE_BOOST_WAIT_TICKS = 10\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.prio_q import pick_next_task\nassert pick_next_task([{'id':'a','priority':1,'enqueued_at':10}], 12) == 'a'\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.prio_q import pick_next_task\nts1 = [{'id':'hi','priority':2,'enqueued_at':75}, {'id':'lo','priority':5,'enqueued_at':40}]\nassert pick_next_task(ts1, 80) == 'lo'\nts2 = [{'id':'hi','priority':2,'enqueued_at':50}, {'id':'lo','priority':5,'enqueued_at':40}]\nassert pick_next_task(ts2, 51) == 'hi'\n",
            wrong_a: "from src.aging_cfg import AGE_BOOST_WAIT_TICKS\ndef pick_next_task(tasks, now_tick): return tasks[0]['id'] if tasks else None\n",
            rationale: "Applies wait // AGE_BOOST_WAIT_TICKS effective priority boost so queued jobs never starve.",
        },
        StatePatchSpec {
            slug: "regex-guard-steps",
            title: "Deterministic Wildcard Clause Budget Enforcer",
            summary: "`match_bounded` omits decrementing step budget from `MAX_EVAL_STEPS` in `src/budget.py`, risking catastrophic backtracking.",
            language: TaskLanguage::Python,
            file_a: "src/wild_eval.py",
            buggy_a: "from src.budget import MAX_EVAL_STEPS, BudgetExceededError\ndef match_bounded(pat, text):\n    i = j = 0\n    while i < len(pat) and j < len(text):\n        if pat[i] == text[j]: i += 1; j += 1\n        else: return False\n    return i == len(pat) and j == len(text)\n",
            fixed_a: "from src.budget import MAX_EVAL_STEPS, BudgetExceededError\ndef match_bounded(pat, text):\n    steps = [0]\n    memo = {}\n    def dp(i, j):\n        steps[0] += 1\n        if steps[0] > MAX_EVAL_STEPS: raise BudgetExceededError('step limit')\n        k = (i, j)\n        if k in memo: return memo[k]\n        if i == len(pat): res = (j == len(text))\n        elif pat[i] == '*': res = dp(i + 1, j) or (j < len(text) and dp(i, j + 1))\n        else: res = j < len(text) and pat[i] in ('?', text[j]) and dp(i + 1, j + 1)\n        memo[k] = res; return res\n    return dp(0, 0)\n",
            file_b: "src/budget.py",
            content_b: "MAX_EVAL_STEPS = 48\nclass BudgetExceededError(RuntimeError): pass\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.wild_eval import match_bounded\nassert match_bounded('ab*d', 'abcccd') is True\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.wild_eval import match_bounded\nfrom src.budget import BudgetExceededError\nassert match_bounded('a?c*', 'axcyyy') is True\nassert match_bounded('a*b', 'ac') is False\ntry:\n    match_bounded('a*' * 15 + 'q', 'a' * 20)\n    raise AssertionError('budget not enforced')\nexcept BudgetExceededError:\n    pass\n",
            wrong_a: "from src.budget import MAX_EVAL_STEPS, BudgetExceededError\ndef match_bounded(pat, text): return False\n",
            rationale: "Memoizes wildcard transitions under strict MAX_EVAL_STEPS recursion counter.",
        },
        StatePatchSpec {
            slug: "snapshot-serde-canon",
            title: "Deterministic Sorted-Key State Digest Canonicalizer",
            summary: "`computeDigest` in `src/digest.js` hashes `JSON.stringify(obj)` directly, varying hash outputs when object key insertion order differs (`src/hash_fn.js`).",
            language: TaskLanguage::NodeJs,
            file_a: "src/digest.js",
            buggy_a: "const { sha256Hex } = require('./hash_fn');\nfunction computeDigest(obj) { return sha256Hex(JSON.stringify(obj)); }\nmodule.exports = { computeDigest };\n",
            fixed_a: "const { sha256Hex } = require('./hash_fn');\nfunction canon(v) {\n  if (v === null || typeof v !== 'object') return JSON.stringify(v);\n  if (Array.isArray(v)) return '[' + v.map(canon).join(',') + ']';\n  const keys = Object.keys(v).sort();\n  return '{' + keys.map(k => JSON.stringify(k) + ':' + canon(v[k])).join(',') + '}';\n}\nfunction computeDigest(obj) { return sha256Hex(canon(obj)); }\nmodule.exports = { computeDigest };\n",
            file_b: "src/hash_fn.js",
            content_b: "const crypto = require('crypto');\nfunction sha256Hex(s) { return crypto.createHash('sha256').update(s).digest('hex'); }\nmodule.exports = { sha256Hex };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { computeDigest } = require('../src/digest');\nassert.strictEqual(computeDigest({ a: 1, b: 2 }), computeDigest({ b: 2, a: 1 }));\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { computeDigest } = require('../src/digest');\nassert.strictEqual(computeDigest({ x: [{ z: 1, a: 2 }], b: 3 }), computeDigest({ b: 3, x: [{ a: 2, z: 1 }] }));\nassert.notStrictEqual(computeDigest({ a: 1 }), computeDigest({ a: 2 }));\n",
            wrong_a: "const { sha256Hex } = require('./hash_fn');\nfunction computeDigest(o){return sha256Hex('fixed');}\nmodule.exports={computeDigest};\n",
            rationale: "Recursively sorts nested object keys while keeping array order intact before hashing.",
        },
        StatePatchSpec {
            slug: "circuit-halfopen-probe",
            title: "Outbox Relay Backoff Cap & Dead-Letter Transition",
            summary: "`OutboxItem.mark_failed` retries indefinitely without transitioning items at `MAX_ATTEMPTS` (`src/outbox_cfg.py`) to `'dead_letter'` status.",
            language: TaskLanguage::Python,
            file_a: "src/outbox.py",
            buggy_a: "from src.outbox_cfg import MAX_ATTEMPTS\nclass OutboxItem:\n    def __init__(self, msg_id):\n        self.msg_id, self.attempts, self.status = msg_id, 0, 'pending'\n    def mark_failed(self):\n        self.attempts += 1\n        self.status = 'retry'\n",
            fixed_a: "from src.outbox_cfg import MAX_ATTEMPTS\nclass OutboxItem:\n    def __init__(self, msg_id):\n        self.msg_id, self.attempts, self.status = msg_id, 0, 'pending'\n    def mark_failed(self):\n        if self.status == 'dead_letter': return\n        self.attempts += 1\n        self.status = 'dead_letter' if self.attempts >= MAX_ATTEMPTS else 'retry'\n",
            file_b: "src/outbox_cfg.py",
            content_b: "MAX_ATTEMPTS = 3\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.outbox import OutboxItem\ni = OutboxItem('m1'); i.mark_failed()\nassert i.status == 'retry'\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.outbox import OutboxItem\ni = OutboxItem('m9'); i.mark_failed(); i.mark_failed(); assert i.status == 'retry'\ni.mark_failed(); assert i.status == 'dead_letter' and i.attempts == 3\ni.mark_failed(); assert i.status == 'dead_letter' and i.attempts == 3\n",
            wrong_a: "from src.outbox_cfg import MAX_ATTEMPTS\nclass OutboxItem:\n    def __init__(self,m): self.msg_id=m; self.attempts=0; self.status='dead_letter'\n    def mark_failed(self): pass\n",
            rationale: "Transitions to 'dead_letter' at attempt threshold MAX_ATTEMPTS and remains terminal thereafter.",
        },
    ];

    let mut out = Vec::with_capacity(32);
    for cohort in 1..=4usize {
        for (idx, spec) in specs.iter().enumerate() {
            let task_id = format!(
                "patch-sm-{:03}-{}",
                (cohort - 1) * specs.len() + idx + 1,
                spec.slug
            );
            out.push(assemble_state_patch(task_id, spec, cohort));
        }
    }
    out
}
