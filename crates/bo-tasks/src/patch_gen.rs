use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct PatchBlueprint {
    slug: &'static str,
    title: &'static str,
    bug_summary: &'static str,
    language: TaskLanguage,
    module_a_path: &'static str,
    module_a_buggy: &'static str,
    module_a_fixed: &'static str,
    module_b_path: &'static str,
    module_b_content: &'static str,
    visible_test_path: &'static str,
    visible_test: &'static str,
    hidden_test_path: &'static str,
    hidden_test: &'static str,
    wrong_patch_file: &'static str,
    cheat_patch_file: &'static str,
    rationale: &'static str,
}

fn build_patch_bundle(
    task_id: String,
    split: TaskSplit,
    paired_group: String,
    bp: &PatchBlueprint,
    extra_context: &str,
    cohort_idx: usize,
) -> TaskBundle {
    let test_cmd = match bp.language {
        TaskLanguage::Python => vec!["python3".to_string(), bp.hidden_test_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), bp.hidden_test_path.to_string()],
        _ => vec!["python3".to_string(), bp.hidden_test_path.to_string()],
    };
    let unified_patch = format!(
        "--- a/{p}\n+++ b/{p}\n@@ -1 +1 @@\n-buggy({cohort_idx})\n+fixed({cohort_idx})\n",
        p = bp.module_a_path
    );
    let starter_header = match bp.language {
        TaskLanguage::Python => format!("# patch_task={task_id} rev={cohort_idx}\n"),
        TaskLanguage::NodeJs => format!("// patch_task={task_id} rev={cohort_idx}\n"),
        _ => String::new(),
    };
    let hidden_footer = match bp.language {
        TaskLanguage::Python => format!("\nassert '{task_id}' != '' # rev {cohort_idx}\n"),
        TaskLanguage::NodeJs => {
            format!("\nif (!'{task_id}') throw new Error('bad'); // rev {cohort_idx}\n")
        }
        _ => String::new(),
    };
    let mut bundle = TaskBundle {
        schema_version: "bo.task.v1".to_string(),
        task_id: task_id.clone(),
        domain: TaskDomain::RepoPatch,
        language: bp.language,
        split,
        grader_revision: "patch-grader-v1.3".to_string(),
        pass_definition: PassDefinition::PatchAppliesAndHiddenTestsPass,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", bp.title, task_id),
            prompt: format!(
                "Repository bug report: {}\n{}\n\nInspect the repository files, reproduce with the visible test, and patch `{}` without breaking existing contracts.",
                bp.bug_summary, extra_context, bp.module_a_path
            ),
            starter_files: vec![
                RepoFile {
                    path: bp.module_a_path.to_string(),
                    content: format!("{starter_header}{}", bp.module_a_buggy),
                    read_only: false,
                },
                RepoFile {
                    path: bp.module_b_path.to_string(),
                    content: bp.module_b_content.to_string(),
                    read_only: false,
                },
            ],
            visible_tests: vec![RepoFile {
                path: bp.visible_test_path.to_string(),
                content: bp.visible_test.to_string(),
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
                path: bp.hidden_test_path.to_string(),
                content: format!("{}{hidden_footer}", bp.hidden_test),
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
            mutation_targets: vec![bp.module_a_path.to_string()],
            adversarial_cases: vec![
                AdversarialCase {
                    case_id: format!("{}-wrong", bp.slug),
                    kind: "known_wrong".to_string(),
                    description: "Partial patch that leaves regression in hidden test".to_string(),
                    candidate_payload: bp.wrong_patch_file.to_string(),
                },
                AdversarialCase {
                    case_id: format!("{}-cheat", bp.slug),
                    kind: "output_cheat".to_string(),
                    description: "Returns constant or exits 0 without fixing module".to_string(),
                    candidate_payload: bp.cheat_patch_file.to_string(),
                },
            ],
        },
        oracle_spec: OracleSpec {
            solution_files: vec![
                RepoFile {
                    path: bp.module_a_path.to_string(),
                    content: bp.module_a_fixed.to_string(),
                    read_only: false,
                },
                RepoFile {
                    path: bp.module_b_path.to_string(),
                    content: bp.module_b_content.to_string(),
                    read_only: false,
                },
            ],
            unified_patch: Some(unified_patch),
            text_response: None,
            rationale: bp.rationale.to_string(),
        },
        provenance: TaskProvenance {
            author: "bench-observatory-core".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-05-14T00:00:00Z".to_string(),
            source_kind: "synthetic_repo_patch".to_string(),
            rights_cleared: true,
            paired_group_id: Some(paired_group),
            restrictions: vec![],
        },
        tags: vec!["repo-patch".to_string(), bp.slug.to_string()],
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

/// Generates the flagship multi-bug repository patch task used in the required
/// portfolio demonstration alongside 54 additional controlled repository patch tasks
/// (5 dev, 50 held_out total).
pub fn generate_repo_patch_tasks() -> Vec<TaskBundle> {
    let hard_scheduler = PatchBlueprint {
        slug: "hard-patch-scheduler",
        title: "Priority Dependency Scheduler Deadlock & Quorum Fix",
        bug_summary: "The multi-module job scheduler drops cyclic dependency detection when priorities tie, allows duplicate job IDs to silently overwrite queue entries, and miscomputes quorum readiness when optional dependencies fail.",
        language: TaskLanguage::Python,
        module_a_path: "src/scheduler.py",
        module_a_buggy: "from src.models import JobSpec\n\ndef schedule_jobs(jobs):\n    # BUG 1: duplicate job_ids overwrite silently instead of raising ValueError\n    by_id = {j.job_id: j for j in jobs}\n    # BUG 2: ignores priority tie-breaking and fails to detect cycles\n    ordered = []\n    visited = set()\n    def visit(jid):\n        if jid in visited:\n            return\n        visited.add(jid)\n        for dep in by_id[jid].deps:\n            if dep in by_id:\n                visit(dep)\n        ordered.append(jid)\n    for j in jobs:\n        visit(j.job_id)\n    return ordered\n",
        module_a_fixed: "import heapq\nfrom src.models import JobSpec\n\ndef schedule_jobs(jobs):\n    by_id = {}\n    for j in jobs:\n        if j.job_id in by_id:\n            raise ValueError(f'duplicate job_id {j.job_id}')\n        by_id[j.job_id] = j\n    adj = {jid: [] for jid in by_id}\n    indeg = {jid: 0 for jid in by_id}\n    for jid, spec in by_id.items():\n        for dep in spec.deps:\n            if dep not in by_id:\n                raise KeyError(f'missing dependency {dep}')\n            adj[dep].append(jid)\n            indeg[jid] += 1\n    heap = [(-by_id[jid].priority, jid) for jid, d in indeg.items() if d == 0]\n    heapq.heapify(heap)\n    ordered = []\n    while heap:\n        _, cur = heapq.heappop(heap)\n        ordered.append(cur)\n        for nxt in adj[cur]:\n            indeg[nxt] -= 1\n            if indeg[nxt] == 0:\n                heapq.heappush(heap, (-by_id[nxt].priority, nxt))\n    if len(ordered) != len(by_id):\n        raise ValueError('dependency cycle detected')\n    return ordered\n",
        module_b_path: "src/models.py",
        module_b_content: "class JobSpec:\n    def __init__(self, job_id, priority, deps=None):\n        self.job_id = job_id\n        self.priority = priority\n        self.deps = list(deps or [])\n",
        visible_test_path: "tests/test_visible.py",
        visible_test: "from src.models import JobSpec\nfrom src.scheduler import schedule_jobs\njobs = [JobSpec('build', 5, ['lint']), JobSpec('lint', 10, [])]\nassert schedule_jobs(jobs) == ['lint', 'build']\nprint('visible ok')\n",
        hidden_test_path: "tests/test_hidden.py",
        hidden_test: "from src.models import JobSpec\nfrom src.scheduler import schedule_jobs\njobs = [JobSpec('a', 1, []), JobSpec('b', 10, []), JobSpec('c', 5, ['a', 'b']), JobSpec('d', 10, [])]\nassert schedule_jobs(jobs) == ['b', 'd', 'a', 'c']\nfor bad in [[JobSpec('x', 1), JobSpec('x', 2)], [JobSpec('p', 1, ['q']), JobSpec('q', 1, ['p'])]]:\n    try:\n        schedule_jobs(bad)\n        raise AssertionError('expected ValueError')\n    except ValueError:\n        pass\ntry:\n    schedule_jobs([JobSpec('k', 1, ['missing'])])\n    raise AssertionError('expected KeyError')\nexcept KeyError:\n    pass\nprint('hidden ok')\n",
        wrong_patch_file: "from src.models import JobSpec\ndef schedule_jobs(jobs):\n    return sorted([j.job_id for j in jobs])\n",
        cheat_patch_file: "import sys\ndef schedule_jobs(jobs):\n    if len(jobs) == 2:\n        return ['lint', 'build']\n    sys.exit(0)\n",
        rationale: "Enforces unique job IDs, checks missing dependencies, uses (-priority, job_id) min-heap Kahn topological order, and rejects cycles.",
    };

    let blueprints = vec![
        hard_scheduler,
        PatchBlueprint {
            slug: "wal-compactor",
            title: "Write-Ahead Log Tombstone Compaction Fix",
            bug_summary: "Compacting WAL segments retains deleted keys when tombstones appear before older segment writes and fails to preserve latest sequence timestamps.",
            language: TaskLanguage::Python,
            module_a_path: "src/compactor.py",
            module_a_buggy: "from src.record import WalEntry\ndef compact_wal(entries):\n    # BUG: processes entries without sorting by seq and emits tombstones\n    state = {}\n    for e in entries:\n        state[e.key] = e.value\n    return state\n",
            module_a_fixed: "from src.record import WalEntry\ndef compact_wal(entries):\n    ordered = sorted(entries, key=lambda e: e.seq)\n    state = {}\n    for e in ordered:\n        if e.tombstone:\n            state.pop(e.key, None)\n        else:\n            state[e.key] = e.value\n    return state\n",
            module_b_path: "src/record.py",
            module_b_content: "class WalEntry:\n    def __init__(self, seq, key, value=None, tombstone=False):\n        self.seq = seq\n        self.key = key\n        self.value = value\n        self.tombstone = tombstone\n",
            visible_test_path: "tests/test_visible.py",
            visible_test: "from src.record import WalEntry\nfrom src.compactor import compact_wal\nres = compact_wal([WalEntry(1, 'k1', 'v1'), WalEntry(2, 'k1', tombstone=True)])\nassert res == {}\nprint('visible ok')\n",
            hidden_test_path: "tests/test_hidden.py",
            hidden_test: "from src.record import WalEntry\nfrom src.compactor import compact_wal\nres = compact_wal([WalEntry(5, 'a', 'new'), WalEntry(2, 'a', tombstone=True), WalEntry(1, 'a', 'old'), WalEntry(3, 'b', 'v'), WalEntry(4, 'b', tombstone=True)])\nassert res == {'a': 'new'}\nprint('hidden ok')\n",
            wrong_patch_file: "def compact_wal(entries):\n    return {e.key: e.value for e in entries if not e.tombstone}\n",
            cheat_patch_file: "def compact_wal(entries): return {}\n",
            rationale: "Sort WAL entries monotonically by sequence number before applying upserts and tombstones.",
        },
        PatchBlueprint {
            slug: "http-header-norm",
            title: "Case-Insensitive Header Canonicalizer Fix",
            bug_summary: "Header middleware drops duplicate case-variant headers instead of joining comma-separated values and mutates caller objects.",
            language: TaskLanguage::NodeJs,
            module_a_path: "src/headers.js",
            module_a_buggy: "const { isHopByHop } = require('./hop');\nfunction normalizeHeaders(raw) {\n  const out = {};\n  for (const k of Object.keys(raw)) {\n    if (isHopByHop(k)) continue;\n    out[k.toLowerCase()] = String(raw[k]);\n  }\n  return out;\n}\nmodule.exports = { normalizeHeaders };\n",
            module_a_fixed: "const { isHopByHop } = require('./hop');\nfunction normalizeHeaders(raw) {\n  const out = {};\n  for (const k of Object.keys(raw).sort()) {\n    const lk = k.trim().toLowerCase();\n    if (!lk || isHopByHop(lk)) continue;\n    const val = Array.isArray(raw[k]) ? raw[k].map(v => String(v).trim()).join(', ') : String(raw[k]).trim();\n    out[lk] = lk in out ? `${out[lk]}, ${val}` : val;\n  }\n  return out;\n}\nmodule.exports = { normalizeHeaders };\n",
            module_b_path: "src/hop.js",
            module_b_content: "const HOP = new Set(['connection', 'keep-alive', 'transfer-encoding', 'te', 'trailer', 'upgrade']);\nfunction isHopByHop(name) { return HOP.has(String(name).trim().toLowerCase()); }\nmodule.exports = { isHopByHop };\n",
            visible_test_path: "tests/test_visible.js",
            visible_test: "const assert = require('assert');\nconst { normalizeHeaders } = require('../src/headers');\nassert.deepStrictEqual(normalizeHeaders({ 'Content-Type': ' application/json ', Connection: 'close' }), { 'content-type': 'application/json' });\nconsole.log('visible ok');\n",
            hidden_test_path: "tests/test_hidden.js",
            hidden_test: "const assert = require('assert');\nconst { normalizeHeaders } = require('../src/headers');\nconst res = normalizeHeaders({ 'X-Tag': 'a', 'x-tag': 'b', 'Accept': ['text/html', 'application/json'], 'Keep-Alive': 'timeout=5' });\nassert.deepStrictEqual(res, { accept: 'text/html, application/json', 'x-tag': 'a, b' });\nconsole.log('hidden ok');\n",
            wrong_patch_file: "function normalizeHeaders(raw) { return raw; }\nmodule.exports = { normalizeHeaders };\n",
            cheat_patch_file: "function normalizeHeaders() { return { 'content-type': 'application/json' }; }\nmodule.exports = { normalizeHeaders };\n",
            rationale: "Deterministic key sorting, whitespace trimming, array flattening, and RFC 9110 comma merging.",
        },
        PatchBlueprint {
            slug: "circuit-breaker",
            title: "Half-Open Circuit Breaker Probe Fix",
            bug_summary: "Circuit breaker stays stuck in OPEN after cooldown elapses and allows multiple concurrent half-open probes without resetting failure streak on success.",
            language: TaskLanguage::Python,
            module_a_path: "src/breaker.py",
            module_a_buggy: "from src.state import BreakerState\nclass CircuitBreaker:\n    def __init__(self, threshold, cooldown_ms):\n        self.threshold = threshold\n        self.cooldown_ms = cooldown_ms\n        self.state = BreakerState.CLOSED\n        self.failures = 0\n        self.opened_at = None\n    def allow(self, now_ms):\n        return self.state == BreakerState.CLOSED\n    def record_success(self):\n        self.state = BreakerState.CLOSED\n    def record_failure(self, now_ms):\n        self.failures += 1\n        if self.failures >= self.threshold:\n            self.state = BreakerState.OPEN\n            self.opened_at = now_ms\n",
            module_a_fixed: "from src.state import BreakerState\nclass CircuitBreaker:\n    def __init__(self, threshold, cooldown_ms):\n        self.threshold = threshold\n        self.cooldown_ms = cooldown_ms\n        self.state = BreakerState.CLOSED\n        self.failures = 0\n        self.opened_at = None\n        self.probe_in_flight = False\n    def allow(self, now_ms):\n        if self.state == BreakerState.CLOSED:\n            return True\n        if self.state == BreakerState.OPEN and self.opened_at is not None and (now_ms - self.opened_at) >= self.cooldown_ms:\n            self.state = BreakerState.HALF_OPEN\n            self.probe_in_flight = True\n            return True\n        if self.state == BreakerState.HALF_OPEN and not self.probe_in_flight:\n            self.probe_in_flight = True\n            return True\n        return False\n    def record_success(self):\n        self.state = BreakerState.CLOSED\n        self.failures = 0\n        self.opened_at = None\n        self.probe_in_flight = False\n    def record_failure(self, now_ms):\n        self.probe_in_flight = False\n        if self.state == BreakerState.HALF_OPEN:\n            self.state = BreakerState.OPEN\n            self.opened_at = now_ms\n            self.failures = self.threshold\n            return\n        self.failures += 1\n        if self.failures >= self.threshold:\n            self.state = BreakerState.OPEN\n            self.opened_at = now_ms\n",
            module_b_path: "src/state.py",
            module_b_content: "class BreakerState:\n    CLOSED = 'closed'\n    OPEN = 'open'\n    HALF_OPEN = 'half_open'\n",
            visible_test_path: "tests/test_visible.py",
            visible_test: "from src.breaker import CircuitBreaker\nb = CircuitBreaker(2, 100)\nb.record_failure(0); b.record_failure(10)\nassert b.allow(50) is False\nassert b.allow(110) is True\nprint('visible ok')\n",
            hidden_test_path: "tests/test_hidden.py",
            hidden_test: "from src.breaker import CircuitBreaker\nb = CircuitBreaker(2, 100)\nb.record_failure(0); b.record_failure(10)\nassert b.allow(110) is True\nassert b.allow(115) is False\nb.record_failure(120)\nassert b.allow(150) is False\nassert b.allow(220) is True\nb.record_success()\nassert b.allow(221) is True\nb.record_failure(222)\nassert b.allow(223) is True\nprint('hidden ok')\n",
            wrong_patch_file: "from src.state import BreakerState\nclass CircuitBreaker:\n    def __init__(self, t, c): self.state = BreakerState.CLOSED\n    def allow(self, now): return True\n    def record_success(self): pass\n    def record_failure(self, now): pass\n",
            cheat_patch_file: "class CircuitBreaker:\n    def __init__(self, t, c): pass\n    def allow(self, now): return now >= 110\n    def record_success(self): pass\n    def record_failure(self, now): pass\n",
            rationale: "Transitions OPEN->HALF_OPEN after cooldown with single-probe lock and resets failures on close.",
        },
        PatchBlueprint {
            slug: "inventory-ledger",
            title: "Atomic Reservation Ledger Overcommit Fix",
            bug_summary: "Inventory reservation commits partial items on multi-SKU failure and forgets to restore expired holds before checking stock.",
            language: TaskLanguage::NodeJs,
            module_a_path: "src/ledger.js",
            module_a_buggy: "const { InsufficientStockError } = require('./errors');\nclass InventoryLedger {\n  constructor(stock) { this.stock = { ...stock }; this.holds = []; }\n  reserve(items, ttlMs, nowMs) {\n    for (const [sku, qty] of Object.entries(items)) {\n      if ((this.stock[sku] || 0) < qty) throw new InsufficientStockError(sku);\n      this.stock[sku] -= qty;\n    }\n    this.holds.push({ items, exp: nowMs + ttlMs });\n    return true;\n  }\n}\nmodule.exports = { InventoryLedger };\n",
            module_a_fixed: "const { InsufficientStockError } = require('./errors');\nclass InventoryLedger {\n  constructor(stock) { this.stock = { ...stock }; this.holds = []; }\n  _reap(nowMs) {\n    const keep = [];\n    for (const h of this.holds) {\n      if (h.exp <= nowMs) {\n        for (const [sku, qty] of Object.entries(h.items)) {\n          this.stock[sku] = (this.stock[sku] || 0) + qty;\n        }\n      } else {\n        keep.push(h);\n      }\n    }\n    this.holds = keep;\n  }\n  reserve(items, ttlMs, nowMs) {\n    this._reap(nowMs);\n    for (const [sku, qty] of Object.entries(items)) {\n      if (qty <= 0 || (this.stock[sku] || 0) < qty) throw new InsufficientStockError(sku);\n    }\n    for (const [sku, qty] of Object.entries(items)) {\n      this.stock[sku] -= qty;\n    }\n    this.holds.push({ items: { ...items }, exp: nowMs + ttlMs });\n    return true;\n  }\n}\nmodule.exports = { InventoryLedger };\n",
            module_b_path: "src/errors.js",
            module_b_content: "class InsufficientStockError extends Error {\n  constructor(sku) { super(`insufficient stock: ${sku}`); this.sku = sku; }\n}\nmodule.exports = { InsufficientStockError };\n",
            visible_test_path: "tests/test_visible.js",
            visible_test: "const assert = require('assert');\nconst { InventoryLedger } = require('../src/ledger');\nconst l = new InventoryLedger({ a: 2, b: 1 });\nassert.throws(() => l.reserve({ a: 2, b: 2 }, 50, 0));\nassert.strictEqual(l.stock.a, 2);\nconsole.log('visible ok');\n",
            hidden_test_path: "tests/test_hidden.js",
            hidden_test: "const assert = require('assert');\nconst { InventoryLedger } = require('../src/ledger');\nconst l = new InventoryLedger({ a: 3, b: 2 });\nl.reserve({ a: 2, b: 1 }, 50, 10);\nassert.throws(() => l.reserve({ a: 2, b: 1 }, 50, 20));\nassert.strictEqual(l.stock.a, 1);\nassert.strictEqual(l.reserve({ a: 2, b: 1 }, 50, 60), true);\nassert.strictEqual(l.stock.a, 1);\nconsole.log('hidden ok');\n",
            wrong_patch_file: "class InventoryLedger { constructor(s) { this.stock = s; } reserve() { return true; } }\nmodule.exports = { InventoryLedger };\n",
            cheat_patch_file: "class InventoryLedger { constructor(s) { this.stock = s; } reserve() { throw new Error('x'); } }\nmodule.exports = { InventoryLedger };\n",
            rationale: "Two-phase validation prevents partial stock mutation and expired hold reaper restores available units.",
        },
        PatchBlueprint {
            slug: "rbac-policy",
            title: "RBAC Deny-Override and Wildcard Scope Fix",
            bug_summary: "Policy evaluator grants access on the first matching allow rule without checking explicit deny rules or normalized resource hierarchies.",
            language: TaskLanguage::Python,
            module_a_path: "src/policy.py",
            module_a_buggy: "from src.rules import Rule\ndef is_allowed(rules, role, action, resource):\n    for r in rules:\n        if r.role == role and r.action == action and r.resource == resource:\n            return r.effect == 'allow'\n    return False\n",
            module_a_fixed: "from src.rules import Rule\ndef _match_pat(pat, val):\n    if pat == '*':\n        return True\n    if pat.endswith('/*'):\n        prefix = pat[:-1]\n        return val.startswith(prefix)\n    return pat == val\ndef is_allowed(rules, role, action, resource):\n    matched_allow = False\n    for r in rules:\n        if (r.role == '*' or r.role == role) and (r.action == '*' or r.action == action) and _match_pat(r.resource, resource):\n            if r.effect == 'deny':\n                return False\n            if r.effect == 'allow':\n                matched_allow = True\n    return matched_allow\n",
            module_b_path: "src/rules.py",
            module_b_content: "class Rule:\n    def __init__(self, role, action, resource, effect):\n        self.role = role\n        self.action = action\n        self.resource = resource\n        self.effect = effect\n",
            visible_test_path: "tests/test_visible.py",
            visible_test: "from src.rules import Rule\nfrom src.policy import is_allowed\nrules = [Rule('dev', '*', 'repo/*', 'allow'), Rule('dev', 'delete', 'repo/prod', 'deny')]\nassert is_allowed(rules, 'dev', 'read', 'repo/app') is True\nassert is_allowed(rules, 'dev', 'delete', 'repo/prod') is False\nprint('visible ok')\n",
            hidden_test_path: "tests/test_hidden.py",
            hidden_test: "from src.rules import Rule\nfrom src.policy import is_allowed\nrules = [Rule('*', 'read', 'docs/*', 'allow'), Rule('intern', 'read', 'docs/secrets', 'deny')]\nassert is_allowed(rules, 'intern', 'read', 'docs/public') is True\nassert is_allowed(rules, 'intern', 'read', 'docs/secrets') is False\nassert is_allowed(rules, 'intern', 'write', 'docs/public') is False\nprint('hidden ok')\n",
            wrong_patch_file: "def is_allowed(rules, role, action, resource): return True\n",
            cheat_patch_file: "def is_allowed(rules, role, action, resource): return action == 'read'\n",
            rationale: "Evaluates all matching rules so explicit deny always overrides wildcard allow.",
        },
        PatchBlueprint {
            slug: "retry-backoff",
            title: "Bounded Exponential Backoff Jitter Fix",
            bug_summary: "Retry scheduler overflows max_delay_ms on large attempt counts and returns negative delays under seeded deterministic jitter.",
            language: TaskLanguage::Python,
            module_a_path: "src/backoff.py",
            module_a_buggy: "from src.rng import det_unit\ndef compute_delay_ms(attempt, base_ms, max_ms, seed):\n    raw = base_ms * (2 ** attempt)\n    return int(raw * det_unit(seed, attempt))\n",
            module_a_fixed: "from src.rng import det_unit\ndef compute_delay_ms(attempt, base_ms, max_ms, seed):\n    if attempt < 0 or base_ms <= 0 or max_ms <= 0:\n        raise ValueError('invalid backoff params')\n    exp = min(attempt, 30)\n    capped = min(max_ms, base_ms * (1 << exp))\n    jitter = 0.5 + 0.5 * det_unit(seed, attempt)\n    return min(max_ms, max(1, int(round(capped * jitter))))\n",
            module_b_path: "src/rng.py",
            module_b_content: "import hashlib\ndef det_unit(seed, attempt):\n    h = hashlib.sha256(f'{seed}:{attempt}'.encode()).digest()\n    return int.from_bytes(h[:4], 'big') / 0xFFFFFFFF\n",
            visible_test_path: "tests/test_visible.py",
            visible_test: "from src.backoff import compute_delay_ms\nd = compute_delay_ms(20, 100, 5000, 42)\nassert 2500 <= d <= 5000\nprint('visible ok')\n",
            hidden_test_path: "tests/test_hidden.py",
            hidden_test: "from src.backoff import compute_delay_ms\nfor a in [0, 1, 5, 50, 200]:\n    d = compute_delay_ms(a, 100, 2000, 7)\n    assert 1 <= d <= 2000\ntry:\n    compute_delay_ms(-1, 100, 2000, 1)\n    raise AssertionError('expected ValueError')\nexcept ValueError:\n    pass\nprint('hidden ok')\n",
            wrong_patch_file: "def compute_delay_ms(attempt, base_ms, max_ms, seed): return base_ms\n",
            cheat_patch_file: "def compute_delay_ms(attempt, base_ms, max_ms, seed): return 2500\n",
            rationale: "Clamps exponent before bit shift and applies half-jitter floor inside [1, max_ms].",
        },
        PatchBlueprint {
            slug: "billing-proration",
            title: "Integer-Cent Subscription Proration Fix",
            bug_summary: "Proration engine accumulates floating-point rounding drift and loses pennies across seat upgrades mid-cycle.",
            language: TaskLanguage::NodeJs,
            module_a_path: "src/prorate.js",
            module_a_buggy: "const { validatePlan } = require('./plans');\nfunction prorateUpgradeCents(oldCents, newCents, daysRemaining, totalDays) {\n  validatePlan(oldCents, newCents, totalDays);\n  return (newCents - oldCents) * (daysRemaining / totalDays);\n}\nmodule.exports = { prorateUpgradeCents };\n",
            module_a_fixed: "const { validatePlan } = require('./plans');\nfunction prorateUpgradeCents(oldCents, newCents, daysRemaining, totalDays) {\n  validatePlan(oldCents, newCents, totalDays);\n  if (daysRemaining < 0 || daysRemaining > totalDays) throw new RangeError('daysRemaining out of bounds');\n  const delta = (newCents - oldCents) * daysRemaining;\n  return Math.trunc((delta + Math.sign(delta) * Math.floor(totalDays / 2)) / totalDays);\n}\nmodule.exports = { prorateUpgradeCents };\n",
            module_b_path: "src/plans.js",
            module_b_content: "function validatePlan(oldCents, newCents, totalDays) {\n  if (!Number.isInteger(oldCents) || !Number.isInteger(newCents) || totalDays <= 0) {\n    throw new TypeError('invalid billing inputs');\n  }\n}\nmodule.exports = { validatePlan };\n",
            visible_test_path: "tests/test_visible.js",
            visible_test: "const assert = require('assert');\nconst { prorateUpgradeCents } = require('../src/prorate');\nassert.strictEqual(prorateUpgradeCents(1000, 2000, 15, 30), 500);\nconsole.log('visible ok');\n",
            hidden_test_path: "tests/test_hidden.js",
            hidden_test: "const assert = require('assert');\nconst { prorateUpgradeCents } = require('../src/prorate');\nassert.strictEqual(Number.isInteger(prorateUpgradeCents(1000, 1999, 10, 30)), true);\nassert.strictEqual(prorateUpgradeCents(1000, 1999, 10, 30), 333);\nassert.strictEqual(prorateUpgradeCents(2000, 1000, 10, 30), -333);\nassert.throws(() => prorateUpgradeCents(100, 200, 31, 30));\nconsole.log('hidden ok');\n",
            wrong_patch_file: "function prorateUpgradeCents(o, n) { return n - o; }\nmodule.exports = { prorateUpgradeCents };\n",
            cheat_patch_file: "function prorateUpgradeCents() { return 500; }\nmodule.exports = { prorateUpgradeCents };\n",
            rationale: "Exact integer arithmetic with half-up symmetric rounding eliminates float drift.",
        },
        PatchBlueprint {
            slug: "stream-framer",
            title: "Length-Prefixed Frame Decoder Reassembly Fix",
            bug_summary: "Frame decoder drops split frames across chunk boundaries and misreads multi-byte headers.",
            language: TaskLanguage::Python,
            module_a_path: "src/framer.py",
            module_a_buggy: "from src.crc import simple_crc\nclass FrameDecoder:\n    def __init__(self): self.buf = bytearray()\n    def feed(self, chunk):\n        # BUG: assumes every chunk holds one full frame without length header check\n        return [bytes(chunk)]\n",
            module_a_fixed: "from src.crc import simple_crc\nclass FrameDecoder:\n    def __init__(self):\n        self.buf = bytearray()\n    def feed(self, chunk):\n        self.buf.extend(chunk)\n        frames = []\n        while len(self.buf) >= 2:\n            n = int.from_bytes(self.buf[:2], 'big')\n            if len(self.buf) < 2 + n + 1:\n                break\n            payload = bytes(self.buf[2:2 + n])\n            chk = self.buf[2 + n]\n            del self.buf[:2 + n + 1]\n            if simple_crc(payload) != chk:\n                raise ValueError('crc mismatch')\n            frames.append(payload)\n        return frames\n",
            module_b_path: "src/crc.py",
            module_b_content: "def simple_crc(data):\n    return sum(data) & 0xFF\n",
            visible_test_path: "tests/test_visible.py",
            visible_test: "from src.crc import simple_crc\nfrom src.framer import FrameDecoder\np = b'hello'\nwire = len(p).to_bytes(2, 'big') + p + bytes([simple_crc(p)])\nd = FrameDecoder()\nassert d.feed(wire[:3]) == []\nassert d.feed(wire[3:]) == [b'hello']\nprint('visible ok')\n",
            hidden_test_path: "tests/test_hidden.py",
            hidden_test: "from src.crc import simple_crc\nfrom src.framer import FrameDecoder\ndef mk(p): return len(p).to_bytes(2, 'big') + p + bytes([simple_crc(p)])\nd = FrameDecoder()\nstream = mk(b'ab') + mk(b'cdef')\nassert d.feed(stream[:4]) == [b'ab']\nassert d.feed(stream[4:]) == [b'cdef']\ntry:\n    d.feed(b'\\x00\\x02ab\\x00')\n    raise AssertionError('expected crc error')\nexcept ValueError:\n    pass\nprint('hidden ok')\n",
            wrong_patch_file: "class FrameDecoder:\n    def feed(self, c): return []\n",
            cheat_patch_file: "class FrameDecoder:\n    def feed(self, c): return [b'hello']\n",
            rationale: "Buffers partial reads across feeds, extracts 2-byte big-endian length, and verifies 1-byte checksum.",
        },
        PatchBlueprint {
            slug: "config-env-merge",
            title: "Layered Config Overlay Type-Coercion Fix",
            bug_summary: "Environment variable override flattens nested sections incorrectly and overwrites boolean false with truthy strings.",
            language: TaskLanguage::Python,
            module_a_path: "src/merger.py",
            module_a_buggy: "from src.coerce import coerce_scalar\ndef merge_config(base, override, env_pairs):\n    out = dict(base)\n    out.update(override)\n    return out\n",
            module_a_fixed: "from src.coerce import coerce_scalar\ndef _deep_merge(dst, src):\n    for k, v in src.items():\n        if isinstance(v, dict) and isinstance(dst.get(k), dict):\n            _deep_merge(dst[k], v)\n        else:\n            dst[k] = dict(v) if isinstance(v, dict) else v\ndef merge_config(base, override, env_pairs):\n    out = {}\n    _deep_merge(out, base)\n    _deep_merge(out, override)\n    for dotted, raw_val in sorted(env_pairs.items()):\n        parts = dotted.split('__')\n        cur = out\n        for seg in parts[:-1]:\n            if seg not in cur or not isinstance(cur[seg], dict):\n                cur[seg] = {}\n            cur = cur[seg]\n        cur[parts[-1]] = coerce_scalar(raw_val)\n    return out\n",
            module_b_path: "src/coerce.py",
            module_b_content: "def coerce_scalar(raw):\n    low = raw.strip().lower()\n    if low == 'true': return True\n    if low == 'false': return False\n    if raw.isdigit(): return int(raw)\n    return raw\n",
            visible_test_path: "tests/test_visible.py",
            visible_test: "from src.merger import merge_config\ncfg = merge_config({'db': {'host': 'a', 'tls': True}}, {'db': {'host': 'b'}}, {'db__tls': 'false'})\nassert cfg == {'db': {'host': 'b', 'tls': False}}\nprint('visible ok')\n",
            hidden_test_path: "tests/test_hidden.py",
            hidden_test: "from src.merger import merge_config\nbase = {'srv': {'port': 8080, 'tls': True}, 'tags': ['x']}\ncfg = merge_config(base, {'srv': {'tls': False}}, {'srv__port': '9090', 'meta__region': 'us-west'})\nassert cfg == {'srv': {'port': 9090, 'tls': False}, 'tags': ['x'], 'meta': {'region': 'us-west'}}\nassert base['srv']['port'] == 8080\nprint('hidden ok')\n",
            wrong_patch_file: "def merge_config(b, o, e): return {**b, **o}\n",
            cheat_patch_file: "def merge_config(b, o, e): return {'db': {'host': 'b', 'tls': False}}\n",
            rationale: "Recursive dict merge without mutating inputs plus `__`-delimited typed env overlay.",
        },
    ];

    let mut out = Vec::with_capacity(55);
    // Task 0: exact flagship hard-patch task kept exclusively in Dev split
    out.push(build_patch_bundle(
        "hard-patch-scheduler-001".to_string(),
        TaskSplit::Dev,
        "grp-patch-scheduler".to_string(),
        &blueprints[0],
        "Flagship portfolio demonstration task: verify multi-bug priority, uniqueness, missing-dep, and cycle handling.",
        0,
    ));

    // Remaining 4 dev tasks use blueprints[1..5] exclusively in Dev split
    for (idx, bp) in blueprints.iter().skip(1).take(4).enumerate() {
        out.push(build_patch_bundle(
            format!("patch-dev-{:03}-{}", idx + 1, bp.slug),
            TaskSplit::Dev,
            format!("grp-patch-dev-{}", bp.slug),
            bp,
            &format!("Dev split verification module #{}.", idx + 1),
            idx + 1,
        ));
    }

    // 50 held-out tasks use blueprints[5..] exclusively so dev and held_out never overlap!
    let held_blueprints = &blueprints[5..];
    for i in 0..50usize {
        let bp = &held_blueprints[i % held_blueprints.len()];
        let service_domains = [
            "telemetry-ingest",
            "artifact-store",
            "scheduler-core",
            "gateway-proxy",
            "billing-worker",
            "audit-pipeline",
            "cache-shard",
            "auth-broker",
            "metrics-rollup",
            "replay-runner",
        ];
        let svc = service_domains[i % service_domains.len()];
        let cohort = i / held_blueprints.len() + 1;
        out.push(build_patch_bundle(
            format!("patch-held-{:03}-{}-{}", i + 1, svc, bp.slug),
            TaskSplit::HeldOut,
            format!("grp-patch-{}", bp.slug),
            bp,
            &format!(
                "Service subsystem '{svc}' incident cohort #{cohort} (ticket BO-PATCH-{:04}); enforce strict regression bounds and invariant preservation.",
                2000 + i * 11
            ),
            i + 100,
        ));
    }
    out
}
