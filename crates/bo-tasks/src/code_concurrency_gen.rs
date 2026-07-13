use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct ConcurrencyCodeTpl {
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

fn assemble_cc_code(task_id: String, tpl: &ConcurrencyCodeTpl, cohort: usize) -> TaskBundle {
    let test_cmd = match tpl.language {
        TaskLanguage::Python => vec!["python3".to_string(), tpl.hidden_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), tpl.hidden_path.to_string()],
        _ => vec!["python3".to_string(), tpl.hidden_path.to_string()],
    };
    let hdr = match tpl.language {
        TaskLanguage::Python => format!("# cc_code={task_id} cohort={cohort}\n"),
        TaskLanguage::NodeJs => format!("// cc_code={task_id} cohort={cohort}\n"),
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
        grader_revision: "cc-code-v1.0".to_string(),
        pass_definition: PassDefinition::AllHiddenTestsPass,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", tpl.title, task_id),
            prompt: format!(
                "{}\n\nConcurrency cohort #{cohort}: maintain deterministic total ordering and abort/cycle safety.",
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
                description: "Naive implementation breaking snapshot/deadlock invariants"
                    .to_string(),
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
            author: "bench-observatory-concurrency".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-06-11T00:00:00Z".to_string(),
            source_kind: "synthetic_concurrency_txn".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-cc-{}", tpl.slug)),
            restrictions: vec![],
        },
        tags: vec!["concurrency".to_string(), tpl.slug.to_string()],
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

/// Generates 32 held-out concurrency, MVCC, lock management, and consensus algorithm tasks.
pub fn generate_concurrency_code_tasks() -> Vec<TaskBundle> {
    let tpls = vec![
        ConcurrencyCodeTpl {
            slug: "mvcc-read",
            title: "MVCC Snapshot Isolation Version Resolver",
            prompt: "Implement `mvcc_read(versions, snapshot_ts, active_txns)` in `src/solution.py` where `versions` is a list of `(xmin, writer_txn, value_or_none)` (tombstone if `None`). Return the newest visible non-aborted committed value with `xmin <= snapshot_ts` and `writer_txn not in active_txns`, or `None` if deleted/absent.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def mvcc_read(versions, snapshot_ts, active_txns):\n    return None\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import mvcc_read\nassert mvcc_read([(1, 't1', 'a'), (5, 't2', 'b')], 4, set()) == 'a'\nassert mvcc_read([(1, 't1', 'a'), (3, 't2', 'b')], 5, {'t2'}) == 'a'\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import mvcc_read\nvs = [(2, 't1', 'v1'), (5, 't2', None), (7, 't3', 'v2')]\nassert mvcc_read(vs, 6, set()) is None\nassert mvcc_read(vs, 8, {'t3'}) is None\nassert mvcc_read(vs, 8, set()) == 'v2'\nassert mvcc_read(vs, 1, set()) is None\n",
            oracle_code: "def mvcc_read(versions, snapshot_ts, active_txns):\n    active = set(active_txns)\n    best_ts = -1\n    best_val = None\n    for xmin, writer, val in versions:\n        if xmin <= snapshot_ts and writer not in active:\n            if xmin >= best_ts:\n                best_ts = xmin\n                best_val = val\n    return best_val if best_ts >= 0 else None\n",
            wrong_code: "def mvcc_read(versions, snapshot_ts, active_txns): return versions[-1][2] if versions else None\n",
            rationale: "Filters uncommitted active_txns and future xmin > snapshot_ts before selecting max xmin (preserving tombstones).",
        },
        ConcurrencyCodeTpl {
            slug: "lock-deadlock",
            title: "Wait-For Graph Deadlock Cycle Finder",
            prompt: "Implement `detect_lock_deadlock(wait_edges)` in `src/solution.py` returning the lexicographically smallest cycle node set or `[]` when the wait-for graph is acyclic.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def detect_lock_deadlock(wait_edges):\n    return []\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import detect_lock_deadlock\nassert detect_lock_deadlock([('t1', 't2'), ('t2', 't1')]) == ['t1', 't2']\nassert detect_lock_deadlock([('t1', 't2')]) == []\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import detect_lock_deadlock\nassert detect_lock_deadlock([('a', 'b'), ('b', 'c')]) == []\nassert detect_lock_deadlock([('t3', 't1'), ('t1', 't2'), ('t2', 't3'), ('t4', 't3')]) == ['t1', 't2', 't3']\n",
            oracle_code: "def detect_lock_deadlock(wait_edges):\n    adj = {}\n    nodes = set()\n    for u, v in wait_edges:\n        adj.setdefault(u, set()).add(v)\n        nodes.add(u); nodes.add(v)\n    color = {}\n    stack = []\n    for start in sorted(nodes):\n        if color.get(start, 0) != 0: continue\n        def dfs(u):\n            color[u] = 1\n            stack.append(u)\n            for v in sorted(adj.get(u, ())):\n                if color.get(v, 0) == 1:\n                    idx = stack.index(v)\n                    return sorted(stack[idx:])\n                if color.get(v, 0) == 0:\n                    res = dfs(v)\n                    if res: return res\n            stack.pop()\n            color[u] = 2\n            return []\n        cyc = dfs(start)\n        if cyc: return cyc\n    return []\n",
            wrong_code: "def detect_lock_deadlock(wait_edges): return sorted({u for u, _ in wait_edges}) if wait_edges else []\n",
            rationale: "Three-color DFS over wait-for graph isolating exact back-edge cycle members.",
        },
        ConcurrencyCodeTpl {
            slug: "cas-version-store",
            title: "Optimistic Compare-And-Swap Store",
            prompt: "Implement `CasStore` in `src/solution.js` with `putIfVersion(key, expectedVer, newVal)` returning `{ ok: true, version: expectedVer + 1 }` on match (using `0` for absent keys) or `{ ok: false, currentVersion }` otherwise.",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "class CasStore { constructor() { this.m = new Map(); } putIfVersion(k, v, val) { return { ok: false, currentVersion: 0 }; } get(k) { return undefined; } }\nmodule.exports = { CasStore };\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { CasStore } = require('../src/solution');\nconst s = new CasStore();\nassert.deepStrictEqual(s.putIfVersion('x', 0, 'a'), { ok: true, version: 1 });\nassert.deepStrictEqual(s.putIfVersion('x', 0, 'b'), { ok: false, currentVersion: 1 });\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { CasStore } = require('../src/solution');\nconst s = new CasStore();\nassert.strictEqual(s.putIfVersion('k', 2, 'bad').ok, false);\nassert.deepStrictEqual(s.putIfVersion('k', 0, 'v1'), { ok: true, version: 1 });\nassert.deepStrictEqual(s.putIfVersion('k', 1, 'v2'), { ok: true, version: 2 });\nassert.strictEqual(s.get('k').val, 'v2');\n",
            oracle_code: "class CasStore {\n  constructor() { this.m = new Map(); }\n  putIfVersion(k, expectedVer, val) {\n    const cur = this.m.get(k);\n    const curVer = cur ? cur.version : 0;\n    if (curVer !== expectedVer) return { ok: false, currentVersion: curVer };\n    const nextVer = curVer + 1;\n    this.m.set(k, { version: nextVer, val });\n    return { ok: true, version: nextVer };\n  }\n  get(k) { return this.m.get(k); }\n}\nmodule.exports = { CasStore };\n",
            wrong_code: "class CasStore { constructor(){this.m=new Map();} putIfVersion(k,v,val){this.m.set(k,{version:v+1,val}); return {ok:true, version:v+1};} get(k){return this.m.get(k);} }\nmodule.exports = { CasStore };\n",
            rationale: "Validates expectedVer against version 0 for missing keys and increments monotonically only on exact CAS match.",
        },
        ConcurrencyCodeTpl {
            slug: "lamport-clock",
            title: "Lamport Clock Causal Total Order Tie-Breaker",
            prompt: "Implement `LamportClock(nodeId)` in `src/solution.js` with `tick()`, `recv(remoteTime)` returning `Math.max(this.time, remoteTime) + 1`, and static `compare(a, b)` sorting by `(time, nodeId)`.",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "class LamportClock { constructor(nodeId){ this.nodeId = nodeId; this.time = 0; } tick(){ return 0; } recv(r){ return 0; } static compare(a,b){ return 0; } }\nmodule.exports = { LamportClock };\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { LamportClock } = require('../src/solution');\nconst c = new LamportClock('n1');\nassert.strictEqual(c.tick(), 1);\nassert.strictEqual(c.recv(5), 6);\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { LamportClock } = require('../src/solution');\nconst c = new LamportClock('n2');\nassert.strictEqual(c.recv(0), 1);\nassert.strictEqual(c.recv(10), 11);\nassert.ok(LamportClock.compare({ time: 5, nodeId: 'a' }, { time: 5, nodeId: 'b' }) < 0);\nassert.ok(LamportClock.compare({ time: 6, nodeId: 'a' }, { time: 5, nodeId: 'z' }) > 0);\n",
            oracle_code: "class LamportClock {\n  constructor(nodeId) { this.nodeId = nodeId; this.time = 0; }\n  tick() { this.time += 1; return this.time; }\n  recv(remoteTime) { this.time = Math.max(this.time, remoteTime) + 1; return this.time; }\n  static compare(a, b) {\n    if (a.time !== b.time) return a.time - b.time;\n    return a.nodeId < b.nodeId ? -1 : a.nodeId > b.nodeId ? 1 : 0;\n  }\n}\nmodule.exports = { LamportClock };\n",
            wrong_code: "class LamportClock { constructor(n){this.nodeId=n;this.time=0;} tick(){return ++this.time;} recv(r){return r;} static compare(){return 0;} }\nmodule.exports = { LamportClock };\n",
            rationale: "Applies max(local, remote) + 1 on receive and deterministic nodeId tie-breaking.",
        },
        ConcurrencyCodeTpl {
            slug: "raft-log-reconcile",
            title: "Raft Follower Log Prefix Conflict Truncation",
            prompt: "Implement `reconcile_raft_log(log, prev_idx, prev_term, entries)` in `src/solution.py` for 1-indexed Raft term entries returning `(matched: bool, new_log)` according to Raft Section 5.3 consistency rules.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def reconcile_raft_log(log, prev_idx, prev_term, entries):\n    return (False, log)\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import reconcile_raft_log\nok, nl = reconcile_raft_log([(1, 'a')], 1, 1, [(1, 'b')])\nassert ok and nl == [(1, 'a'), (1, 'b')]\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import reconcile_raft_log\nassert reconcile_raft_log([], 1, 1, [(1, 'x')])[0] is False\nok, nl = reconcile_raft_log([(1, 'a'), (1, 'stale'), (1, 'extra')], 1, 1, [(2, 'new')])\nassert ok and nl == [(1, 'a'), (2, 'new')]\nok2, nl2 = reconcile_raft_log([(1, 'a'), (2, 'new')], 1, 1, [(2, 'new')])\nassert ok2 and nl2 == [(1, 'a'), (2, 'new')]\n",
            oracle_code: "def reconcile_raft_log(log, prev_idx, prev_term, entries):\n    if prev_idx > len(log):\n        return (False, list(log))\n    if prev_idx > 0 and log[prev_idx - 1][0] != prev_term:\n        return (False, list(log))\n    out = list(log)\n    idx = prev_idx\n    for term, cmd in entries:\n        if idx < len(out):\n            if out[idx][0] != term:\n                out = out[:idx]\n                out.append((term, cmd))\n        else:\n            out.append((term, cmd))\n        idx += 1\n    return (True, out)\n",
            wrong_code: "def reconcile_raft_log(log, prev_idx, prev_term, entries): return (True, log + entries)\n",
            rationale: "Truncates conflicting suffixes only when existing index has differing term, keeping idempotent matches intact.",
        },
        ConcurrencyCodeTpl {
            slug: "quorum-replica-select",
            title: "Failure-Domain Diverse Quorum Replica Selector",
            prompt: "Implement `select_replicas(nodes, rf)` in `src/solution.py` where `nodes` is `[{'id': str, 'zone': str, 'healthy': bool}, ...]`. Pick up to `rf` healthy nodes prioritizing distinct availability zones first, breaking ties lexicographically by `(zone, id)`.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def select_replicas(nodes, rf):\n    return []\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import select_replicas\nns = [{'id':'n2','zone':'z1','healthy':True},{'id':'n1','zone':'z1','healthy':True},{'id':'n3','zone':'z2','healthy':True}]\nassert select_replicas(ns, 2) == ['n1', 'n3']\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import select_replicas\nns = [{'id':'a','zone':'z1','healthy':True},{'id':'b','zone':'z1','healthy':False},{'id':'c','zone':'z1','healthy':True},{'id':'d','zone':'z2','healthy':True}]\nassert select_replicas(ns, 3) == ['a', 'd', 'c']\nassert select_replicas(ns, 0) == []\n",
            oracle_code: "def select_replicas(nodes, rf):\n    if rf <= 0:\n        return []\n    healthy = sorted([n for n in nodes if n.get('healthy')], key=lambda n: (n['zone'], n['id']))\n    picked = []\n    used_zones = set()\n    for n in healthy:\n        if n['zone'] not in used_zones and len(picked) < rf:\n            picked.append(n['id'])\n            used_zones.add(n['zone'])\n    if len(picked) < rf:\n        picked_set = set(picked)\n        for n in healthy:\n            if n['id'] not in picked_set and len(picked) < rf:\n                picked.append(n['id'])\n                picked_set.add(n['id'])\n    return picked\n",
            wrong_code: "def select_replicas(nodes, rf): return [n['id'] for n in nodes[:rf]]\n",
            rationale: "Two-pass greedy selection guarantees rack/zone diversity before filling leftover capacity.",
        },
        ConcurrencyCodeTpl {
            slug: "interval-lock-mgr",
            title: "Range-Based Shared/Exclusive Interval Lock Table",
            prompt: "Implement `IntervalLockMgr` in `src/solution.js` with `acquire(owner, start, end, exclusive)` and `release(owner)`. Inclusive intervals overlap when `s1 <= e2 && s2 <= e1`; two shared locks may overlap, while exclusive conflicts with any different owner.",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "class IntervalLockMgr { acquire(o, s, e, ex) { return false; } release(o) {} }\nmodule.exports = { IntervalLockMgr };\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { IntervalLockMgr } = require('../src/solution');\nconst m = new IntervalLockMgr();\nassert.strictEqual(m.acquire('a', 1, 5, false), true);\nassert.strictEqual(m.acquire('b', 3, 7, false), true);\nassert.strictEqual(m.acquire('c', 4, 6, true), false);\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { IntervalLockMgr } = require('../src/solution');\nconst m = new IntervalLockMgr();\nassert.strictEqual(m.acquire('w1', 10, 20, true), true);\nassert.strictEqual(m.acquire('r1', 15, 25, false), false);\nassert.strictEqual(m.acquire('w1', 15, 25, true), true);\nm.release('w1');\nassert.strictEqual(m.acquire('r1', 15, 25, false), true);\n",
            oracle_code: "class IntervalLockMgr {\n  constructor() { this.locks = []; }\n  acquire(owner, start, end, exclusive) {\n    for (const l of this.locks) {\n      if (l.owner === owner) continue;\n      if (l.start <= end && start <= l.end && (exclusive || l.exclusive)) return false;\n    }\n    this.locks.push({ owner, start, end, exclusive });\n    return true;\n  }\n  release(owner) { this.locks = this.locks.filter(l => l.owner !== owner); }\n}\nmodule.exports = { IntervalLockMgr };\n",
            wrong_code: "class IntervalLockMgr { acquire(){return true;} release(){} }\nmodule.exports = { IntervalLockMgr };\n",
            rationale: "Permits reentrant owner locks and concurrent non-exclusive range locks while blocking conflicting exclusive requests.",
        },
        ConcurrencyCodeTpl {
            slug: "fair-share-queue",
            title: "Deficit Round-Robin Multi-Tenant Task Scheduler",
            prompt: "Implement `drr_schedule(queues, quantum, max_items)` in `src/solution.py` where `queues` is `[(tenant_id, [(job_id, cost), ...]), ...]`. Emit up to `max_items` `job_id`s using strict Deficit Round Robin.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def drr_schedule(queues, quantum, max_items):\n    return []\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import drr_schedule\nqs = [('t1', [('j1', 6), ('j2', 6)]), ('t2', [('j3', 3), ('j4', 3)])]\nassert drr_schedule(qs, 4, 4) == ['j3', 'j1', 'j4', 'j2']\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import drr_schedule\nqs = [('a', [('a1', 10)]), ('b', [('b1', 2), ('b2', 2), ('b3', 2)])]\nassert drr_schedule(qs, 5, 4) == ['b1', 'b2', 'a1', 'b3']\nassert drr_schedule([], 5, 3) == []\n",
            oracle_code: "from collections import deque\ndef drr_schedule(queues, quantum, max_items):\n    active = deque((tid, deque(jobs), 0) for tid, jobs in queues if jobs)\n    out = []\n    while active and len(out) < max_items:\n        tid, q, deficit = active.popleft()\n        deficit += quantum\n        while q and len(out) < max_items and q[0][1] <= deficit:\n            jid, cost = q.popleft()\n            deficit -= cost\n            out.append(jid)\n        if q:\n            active.append((tid, q, deficit))\n    return out\n",
            wrong_code: "def drr_schedule(queues, quantum, max_items): return [j[0] for _, js in queues for j in js][:max_items]\n",
            rationale: "Carries deficit across rounds only while a tenant still has pending items.",
        },
    ];

    let mut out = Vec::with_capacity(32);
    for cohort in 1..=4usize {
        for (idx, tpl) in tpls.iter().enumerate() {
            let task_id = format!(
                "code-cc-{:03}-{}",
                (cohort - 1) * tpls.len() + idx + 1,
                tpl.slug
            );
            out.push(assemble_cc_code(task_id, tpl, cohort));
        }
    }
    out
}
