use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct CompilerCodeTpl {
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

fn assemble_comp_code(task_id: String, tpl: &CompilerCodeTpl, cohort: usize) -> TaskBundle {
    let test_cmd = match tpl.language {
        TaskLanguage::Python => vec!["python3".to_string(), tpl.hidden_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), tpl.hidden_path.to_string()],
        _ => vec!["python3".to_string(), tpl.hidden_path.to_string()],
    };
    let hdr = match tpl.language {
        TaskLanguage::Python => format!("# comp_code={task_id} cohort={cohort}\n"),
        TaskLanguage::NodeJs => format!("// comp_code={task_id} cohort={cohort}\n"),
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
        grader_revision: "comp-code-v1.0".to_string(),
        pass_definition: PassDefinition::AllHiddenTestsPass,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", tpl.title, task_id),
            prompt: format!(
                "{}\n\nCompiler/IR cohort #{cohort}: satisfy strict determinism and structural corner cases.",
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
                description: "Naive compiler/planner heuristic missing edge invariants".to_string(),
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
            author: "bench-observatory-compilers".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-06-14T00:00:00Z".to_string(),
            source_kind: "synthetic_compiler_ir".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-comp-{}", tpl.slug)),
            restrictions: vec![],
        },
        tags: vec!["compiler".to_string(), tpl.slug.to_string()],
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

/// Generates 32 held-out compiler optimization, register allocation, and query evaluation tasks.
pub fn generate_compiler_code_tasks() -> Vec<TaskBundle> {
    let tpls = vec![
        CompilerCodeTpl {
            slug: "ast-const-fold",
            title: "Arithmetic AST Recursive Constant Folder",
            prompt: "Implement `fold_ast(node)` in `src/solution.py` over tuple ASTs `('lit', int)`, `('var', str)`, `('add'|'sub'|'mul', lhs, rhs)`. Simplify recursively including identity rules (`x+0=x`, `x*1=x`, `x*0=0`).",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def fold_ast(node):\n    return node\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import fold_ast\nassert fold_ast(('add', ('lit', 2), ('lit', 3))) == ('lit', 5)\nassert fold_ast(('mul', ('var', 'x'), ('lit', 0))) == ('lit', 0)\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import fold_ast\nast = ('add', ('mul', ('var', 'a'), ('lit', 1)), ('sub', ('lit', 4), ('lit', 4)))\nassert fold_ast(ast) == ('var', 'a')\nassert fold_ast(('mul', ('lit', 3), ('add', ('lit', 2), ('lit', 5)))) == ('lit', 21)\n",
            oracle_code: "def fold_ast(node):\n    op = node[0]\n    if op in ('lit', 'var'):\n        return node\n    l = fold_ast(node[1])\n    r = fold_ast(node[2])\n    if l[0] == 'lit' and r[0] == 'lit':\n        a, b = l[1], r[1]\n        if op == 'add': return ('lit', a + b)\n        if op == 'sub': return ('lit', a - b)\n        if op == 'mul': return ('lit', a * b)\n    if op == 'add':\n        if r == ('lit', 0): return l\n        if l == ('lit', 0): return r\n    elif op == 'sub':\n        if r == ('lit', 0): return l\n    elif op == 'mul':\n        if l == ('lit', 0) or r == ('lit', 0): return ('lit', 0)\n        if r == ('lit', 1): return l\n        if l == ('lit', 1): return r\n    return (op, l, r)\n",
            wrong_code: "def fold_ast(node): return ('lit', 0)\n",
            rationale: "Folds closed constant subtrees bottom-up then applies algebraic zero/unit simplifications.",
        },
        CompilerCodeTpl {
            slug: "reg-alloc-intervals",
            title: "Linear-Scan Live Interval Spill & Register Assignment",
            prompt: "Implement `allocate_registers(intervals, num_regs)` in `src/solution.py` for `[name, start, end]` inclusive intervals `[start, end]`. Allocate deterministically sorted by `(start, end, name)`: assign lowest free register `0..num_regs-1`, or spill the interval with largest `end` among active+current if full (breaking ties by `name` descending).",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def allocate_registers(intervals, num_regs):\n    return ({}, [])\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import allocate_registers\nasgn, sp = allocate_registers([('a', 0, 3), ('b', 4, 6)], 1)\nassert asgn == {'a': 0, 'b': 0} and sp == []\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import allocate_registers\nasgn, sp = allocate_registers([('a', 0, 10), ('b', 1, 4), ('c', 2, 3)], 2)\nassert sp == ['a']\nassert set(asgn.keys()) == {'b', 'c'}\nassert asgn['b'] != asgn['c']\n",
            oracle_code: "def allocate_registers(intervals, num_regs):\n    if num_regs <= 0:\n        return ({}, sorted([x[0] for x in intervals]))\n    ordered = sorted(intervals, key=lambda x: (x[1], x[2], x[0]))\n    active = []\n    assigned = {}\n    spilled = []\n    for name, start, end in ordered:\n        still = []\n        for a_end, a_name, a_reg in active:\n            if a_end >= start:\n                still.append((a_end, a_name, a_reg))\n            else:\n                assigned[a_name] = a_reg\n        active = still\n        if len(active) < num_regs:\n            used = {r for _, _, r in active}\n            reg = next(r for r in range(num_regs) if r not in used)\n            active.append((end, name, reg))\n        else:\n            worst = max(active, key=lambda item: (item[0], item[1]))\n            if (end, name) < (worst[0], worst[1]):\n                spilled.append(worst[1])\n                reg = worst[2]\n                active.remove(worst)\n                active.append((end, name, reg))\n            else:\n                spilled.append(name)\n    for _, a_name, a_reg in active:\n        assigned[a_name] = a_reg\n    return (assigned, sorted(spilled))\n",
            wrong_code: "def allocate_registers(intervals, num_regs): return ({i[0]: 0 for i in intervals}, [])\n",
            rationale: "Poletto & Sarkar linear-scan allocation spilling the longest-remaining active interval.",
        },
        CompilerCodeTpl {
            slug: "hpack-int-codec",
            title: "RFC 7541 HPACK Prefix Integer Encoder and Decoder",
            prompt: "Implement `encodePrefixedInt(val, prefixBits)` and `decodePrefixedInt(bytes, prefixBits)` in `src/solution.js` for `prefixBits` in `1..=8`.",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "function encodePrefixedInt(v, p){return [];} function decodePrefixedInt(b, p){return 0;}\nmodule.exports={encodePrefixedInt, decodePrefixedInt};\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { encodePrefixedInt, decodePrefixedInt } = require('../src/solution');\nassert.deepStrictEqual(encodePrefixedInt(10, 5), [10]);\nassert.deepStrictEqual(encodePrefixedInt(1337, 5), [31, 154, 10]);\nassert.strictEqual(decodePrefixedInt([31, 154, 10], 5), 1337);\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { encodePrefixedInt, decodePrefixedInt } = require('../src/solution');\nfor (const [v, p] of [[0,1],[1,1],[30,5],[31,5],[42,8],[65535,4]]) {\n  const enc = encodePrefixedInt(v, p);\n  assert.strictEqual(decodePrefixedInt(enc, p), v);\n}\nassert.throws(() => decodePrefixedInt([31, 128], 5));\n",
            oracle_code: "function encodePrefixedInt(val, p) {\n  const maxP = (1 << p) - 1;\n  if (val < maxP) return [val];\n  const out = [maxP];\n  let rem = val - maxP;\n  while (rem >= 128) { out.push((rem % 128) + 128); rem = Math.floor(rem / 128); }\n  out.push(rem);\n  return out;\n}\nfunction decodePrefixedInt(bytes, p) {\n  if (!bytes || bytes.length === 0) throw new Error('empty');\n  const maxP = (1 << p) - 1;\n  let val = bytes[0] & maxP;\n  if (val < maxP) return val;\n  let m = 0;\n  for (let i = 1; i < bytes.length; i++) {\n    const b = bytes[i];\n    val += (b & 127) * (2 ** m);\n    if ((b & 128) === 0) return val;\n    m += 7;\n  }\n  throw new Error('truncated');\n}\nmodule.exports = { encodePrefixedInt, decodePrefixedInt };\n",
            wrong_code: "function encodePrefixedInt(v){return [v];} function decodePrefixedInt(b){return b[0];}\nmodule.exports={encodePrefixedInt, decodePrefixedInt};\n",
            rationale: "Implements RFC 7541 Section 5.1 multi-byte N-bit prefix integer representation.",
        },
        CompilerCodeTpl {
            slug: "cnf-eval",
            title: "Deterministic DPLL Unit-Propagation SAT Checker",
            prompt: "Implement `is_sat_cnf(clauses)` in `src/solution.py` where each clause is a list of nonzero integer literals (negative means negated variable). Return `True` if satisfiable, `False` if unsatisfiable.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def is_sat_cnf(clauses):\n    return False\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import is_sat_cnf\nassert is_sat_cnf([[1, 2], [-1, 2]]) is True\nassert is_sat_cnf([[1], [-1]]) is False\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import is_sat_cnf\nassert is_sat_cnf([]) is True\nassert is_sat_cnf([[1, 2], [1, -2], [-1, 2], [-1, -2]]) is False\nassert is_sat_cnf([[1, 2, 3], [-1, 2], [-2, 3], [-3]]) is False\nassert is_sat_cnf([[1, 2], [-2, 3], [-1, 3]]) is True\n",
            oracle_code: "def _simplify(clauses, lit):\n    out = []\n    for c in clauses:\n        if lit in c: continue\n        nc = [x for x in c if x != -lit]\n        out.append(nc)\n    return out\ndef is_sat_cnf(clauses):\n    clauses = [list(c) for c in clauses]\n    while True:\n        if not clauses: return True\n        if any(len(c) == 0 for c in clauses): return False\n        units = [c[0] for c in clauses if len(c) == 1]\n        if not units: break\n        for u in units:\n            clauses = _simplify(clauses, u)\n            if any(len(c) == 0 for c in clauses): return False\n    if not clauses: return True\n    lit = min(abs(x) for c in clauses for x in c)\n    return is_sat_cnf(_simplify(clauses, lit)) or is_sat_cnf(_simplify(clauses, -lit))\n",
            wrong_code: "def is_sat_cnf(clauses): return len(clauses) == 0\n",
            rationale: "Applies unit propagation followed by smallest-variable branching until empty clause set or contradiction.",
        },
        CompilerCodeTpl {
            slug: "fp16-decode",
            title: "IEEE-754 Binary16 Half-Float Bitwise Decoder",
            prompt: "Implement `decodeFp16(u16)` in `src/solution.js` converting a 16-bit integer encoding to a JavaScript number handling +/-0, subnormals, normals, +/-Infinity, and NaN.",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "function decodeFp16(u) { return 0; }\nmodule.exports = { decodeFp16 };\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { decodeFp16 } = require('../src/solution');\nassert.strictEqual(decodeFp16(0x3c00), 1.0);\nassert.strictEqual(decodeFp16(0xc000), -2.0);\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { decodeFp16 } = require('../src/solution');\nassert.strictEqual(decodeFp16(0x0000), 0);\nassert.ok(Object.is(decodeFp16(0x8000), -0));\nassert.strictEqual(decodeFp16(0x7c00), Infinity);\nassert.strictEqual(decodeFp16(0xfc00), -Infinity);\nassert.ok(Number.isNaN(decodeFp16(0x7e00)));\nassert.ok(Math.abs(decodeFp16(0x0001) - 2 ** -24) < 1e-12);\n",
            oracle_code: "function decodeFp16(u) {\n  const s = (u & 0x8000) ? -1 : 1;\n  const e = (u >> 10) & 0x1f;\n  const f = u & 0x03ff;\n  if (e === 0) return f === 0 ? s * 0 : s * (f / 1024) * (2 ** -14);\n  if (e === 0x1f) return f === 0 ? s * Infinity : NaN;\n  return s * (1 + f / 1024) * (2 ** (e - 15));\n}\nmodule.exports = { decodeFp16 };\n",
            wrong_code: "function decodeFp16(u) { return Number(u); }\nmodule.exports = { decodeFp16 };\n",
            rationale: "Decodes sign, 5-bit biased exponent (bias=15), 10-bit significand, subnormals (2^-24), infinities, and NaN.",
        },
        CompilerCodeTpl {
            slug: "dominator-set",
            title: "Control-Flow Graph Strict Dominator Fixed-Point Solver",
            prompt: "Implement `compute_dominators(entry, edges)` in `src/solution.py` returning `{node: sorted_list_of_dominators}` for reachable nodes in the directed CFG.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def compute_dominators(entry, edges):\n    return {}\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import compute_dominators\nd = compute_dominators('e', [('e', 'a'), ('e', 'b'), ('a', 'c'), ('b', 'c')])\nassert d['c'] == ['c', 'e']\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import compute_dominators\nd = compute_dominators('r', [('r','a'),('a','b'),('a','c'),('b','d'),('c','d'),('d','a')])\nassert d['d'] == ['a', 'd', 'r']\nassert d['r'] == ['r']\n",
            oracle_code: "def compute_dominators(entry, edges):\n    succ = {entry: []}; pred = {entry: []}\n    for u, v in edges:\n        succ.setdefault(u, []).append(v); succ.setdefault(v, [])\n        pred.setdefault(v, []).append(u); pred.setdefault(u, [])\n    reach = set(); stack = [entry]\n    while stack:\n        cur = stack.pop()\n        if cur in reach: continue\n        reach.add(cur); stack.extend(succ.get(cur, []))\n    dom = {n: set(reach) for n in reach}\n    dom[entry] = {entry}\n    changed = True\n    while changed:\n        changed = False\n        for n in reach:\n            if n == entry: continue\n            ps = [dom[p] for p in pred.get(n, []) if p in reach]\n            new_s = ({n} | set.intersection(*ps)) if ps else {n}\n            if new_s != dom[n]: dom[n] = new_s; changed = True\n    return {k: sorted(v) for k, v in dom.items()}\n",
            wrong_code: "def compute_dominators(entry, edges): return {entry: [entry]}\n",
            rationale: "Cooper-Harvey-Kennedy iterative dataflow dominator intersection restricted to reachable CFG nodes.",
        },
        CompilerCodeTpl {
            slug: "patricia-lpm",
            title: "IPv4 CIDR Longest-Prefix Match Routing Table",
            prompt: "Implement `longest_prefix_match(routes, ip_str)` in `src/solution.py` where `routes` is `[('cidr_a.b.c.d/len', next_hop), ...]`. Return winning `next_hop` or `None`.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def longest_prefix_match(routes, ip_str):\n    return None\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import longest_prefix_match\nrs = [('10.0.0.0/8', 'gw1'), ('10.1.0.0/16', 'gw2')]\nassert longest_prefix_match(rs, '10.1.2.3') == 'gw2'\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import longest_prefix_match\nrs = [('0.0.0.0/0', 'default'), ('192.168.1.0/24', 'lan'), ('192.168.1.128/25', 'sub')]\nassert longest_prefix_match(rs, '192.168.1.200') == 'sub'\nassert longest_prefix_match(rs, '8.8.8.8') == 'default'\nassert longest_prefix_match([], '1.2.3.4') is None\n",
            oracle_code: "def _ip_u32(s):\n    ps = [int(x) for x in s.split('.')]\n    return (ps[0] << 24) | (ps[1] << 16) | (ps[2] << 8) | ps[3]\ndef longest_prefix_match(routes, ip_str):\n    ip = _ip_u32(ip_str)\n    best_len = -1; best_hop = None\n    for cidr, hop in routes:\n        net_s, plen_s = cidr.split('/'); plen = int(plen_s)\n        mask = 0 if plen == 0 else (0xffffffff << (32 - plen)) & 0xffffffff\n        if (ip & mask) == (_ip_u32(net_s) & mask) and plen > best_len:\n            best_len = plen; best_hop = hop\n    return best_hop\n",
            wrong_code: "def longest_prefix_match(routes, ip_str): return routes[0][1] if routes else None\n",
            rationale: "Applies exact /0..32 bitmask equality and picks greatest prefix length.",
        },
        CompilerCodeTpl {
            slug: "myers-lcs-len",
            title: "Token Myers Edit Distance Script Length",
            prompt: "Implement `tokenDiffStats(before, after)` in `src/solution.js` returning `{ kept, added, removed }` for minimal line-array diff using DP LCS.",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "function tokenDiffStats(a, b){return {kept:0, added:0, removed:0};}\nmodule.exports={tokenDiffStats};\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { tokenDiffStats } = require('../src/solution');\nassert.deepStrictEqual(tokenDiffStats(['a','b','c'], ['a','x','c']), { kept: 2, added: 1, removed: 1 });\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { tokenDiffStats } = require('../src/solution');\nassert.deepStrictEqual(tokenDiffStats([], ['x','y']), { kept: 0, added: 2, removed: 0 });\nassert.deepStrictEqual(tokenDiffStats(['a','b'], ['a','b']), { kept: 2, added: 0, removed: 0 });\nassert.deepStrictEqual(tokenDiffStats(['a','b','c','d'], ['b','c','e']), { kept: 2, added: 1, removed: 2 });\n",
            oracle_code: "function tokenDiffStats(a, b) {\n  const m = a.length, n = b.length;\n  const dp = Array.from({ length: m + 1 }, () => new Array(n + 1).fill(0));\n  for (let i = 1; i <= m; i++) {\n    for (let j = 1; j <= n; j++) {\n      dp[i][j] = a[i - 1] === b[j - 1] ? dp[i - 1][j - 1] + 1 : Math.max(dp[i - 1][j], dp[i][j - 1]);\n    }\n  }\n  const kept = dp[m][n];\n  return { kept, added: n - kept, removed: m - kept };\n}\nmodule.exports = { tokenDiffStats };\n",
            wrong_code: "function tokenDiffStats(a,b){return {kept:a.length, added:0, removed:0};}\nmodule.exports={tokenDiffStats};\n",
            rationale: "Computes exact LCS length so added = n - lcs and removed = m - lcs.",
        },
    ];

    let mut out = Vec::with_capacity(32);
    for cohort in 1..=4usize {
        for (idx, tpl) in tpls.iter().enumerate() {
            let task_id = format!(
                "code-cmp-{:03}-{}",
                (cohort - 1) * tpls.len() + idx + 1,
                tpl.slug
            );
            out.push(assemble_comp_code(task_id, tpl, cohort));
        }
    }
    out
}
