use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct NetCodeTpl {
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

fn assemble_net_code(task_id: String, tpl: &NetCodeTpl, cohort: usize) -> TaskBundle {
    let test_cmd = match tpl.language {
        TaskLanguage::Python => vec!["python3".to_string(), tpl.hidden_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), tpl.hidden_path.to_string()],
        _ => vec!["python3".to_string(), tpl.hidden_path.to_string()],
    };
    let hdr = match tpl.language {
        TaskLanguage::Python => format!("# net_code={task_id} cohort={cohort}\n"),
        TaskLanguage::NodeJs => format!("// net_code={task_id} cohort={cohort}\n"),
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
        grader_revision: "net-code-v1.0".to_string(),
        pass_definition: PassDefinition::AllHiddenTestsPass,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", tpl.title, task_id),
            prompt: format!(
                "{}\n\nNetwork cohort #{cohort}: validate wire bounds, modular arithmetic wraparound, and malformed inputs.",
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
                description: "Naive implementation missing protocol boundary rules".to_string(),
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
            author: "bench-observatory-network".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-06-18T00:00:00Z".to_string(),
            source_kind: "synthetic_network_protocol".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-netcode-{}", tpl.slug)),
            restrictions: vec![],
        },
        tags: vec!["network".to_string(), tpl.slug.to_string()],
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

/// Generates 32 held-out network wire-codec, DNS/CIDR, WebSocket framing, and hashing tasks.
pub fn generate_network_code_tasks() -> Vec<TaskBundle> {
    let tpls = vec![
        NetCodeTpl {
            slug: "dns-wire-name",
            title: "RFC 1035 DNS Wire Name Decompressor with Pointer Loop Guard",
            prompt: "Implement `decode_dns_name(packet, offset)` in `src/solution.py` returning `(fqdn, next_offset)`. Follow `0xC0` 14-bit compression pointers strictly backward or bounded against infinite loops (raise `ValueError`).",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def decode_dns_name(packet, offset):\n    return ('', offset)\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import decode_dns_name\npkt = b'\\x03www\\x07example\\x03com\\x00'\nassert decode_dns_name(pkt, 0) == ('www.example.com', len(pkt))\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import decode_dns_name\npkt = b'\\x03api\\x07service\\x05local\\x00' + b'\\x02v2\\xc0\\x04'\nassert decode_dns_name(pkt, 19) == ('v2.service.local', 24)\nloop_pkt = b'\\xc0\\x00'\ntry:\n    decode_dns_name(loop_pkt, 0)\n    raise AssertionError('pointer loop allowed')\nexcept ValueError:\n    pass\n",
            oracle_code: "def decode_dns_name(packet, offset):\n    labels = []\n    visited = set()\n    cur = offset\n    jumped = False\n    next_off = offset\n    while True:\n        if cur >= len(packet):\n            raise ValueError('truncated dns packet')\n        ln = packet[cur]\n        if ln == 0:\n            if not jumped: next_off = cur + 1\n            break\n        if (ln & 0xc0) == 0xc0:\n            if cur + 1 >= len(packet): raise ValueError('truncated ptr')\n            if cur in visited: raise ValueError('compression loop')\n            visited.add(cur)\n            ptr = ((ln & 0x3f) << 8) | packet[cur + 1]\n            if not jumped:\n                next_off = cur + 2\n                jumped = True\n            cur = ptr\n        elif (ln & 0xc0) != 0:\n            raise ValueError('reserved label mask')\n        else:\n            cur += 1\n            if cur + ln > len(packet): raise ValueError('label oob')\n            labels.append(packet[cur:cur + ln].decode('ascii'))\n            cur += ln\n    return ('.'.join(labels), next_off)\n",
            wrong_code: "def decode_dns_name(packet, offset): return (packet[offset:].decode('latin1'), len(packet))\n",
            rationale: "Tracks visited jump offsets to prevent infinite compression cycles and advances next_off only past first pointer.",
        },
        NetCodeTpl {
            slug: "soa-serial-cmp",
            title: "RFC 1982 Serial Number Wraparound Greater-Than Comparator",
            prompt: "Implement `serialGreater32(a, b)` in `src/solution.js` comparing unsigned 32-bit SOA sequence numbers per RFC 1982 `(a != b) && (((a < b && (b - a) > 2^31) || (a > b && (a - b) < 2^31)))`.",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "function serialGreater32(a, b) { return a > b; }\nmodule.exports = { serialGreater32 };\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { serialGreater32 } = require('../src/solution');\nassert.strictEqual(serialGreater32(10, 5), true);\nassert.strictEqual(serialGreater32(2, 0xffffffff), true);\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { serialGreater32 } = require('../src/solution');\nassert.strictEqual(serialGreater32(5, 5), false);\nassert.strictEqual(serialGreater32(0xffffffff, 2), false);\nassert.strictEqual(serialGreater32(0x80000000, 0), false);\nassert.strictEqual(serialGreater32(0x80000001, 2), true);\n",
            oracle_code: "function serialGreater32(a, b) {\n  const ua = a >>> 0, ub = b >>> 0;\n  if (ua === ub) return false;\n  const half = 0x80000000;\n  return (ua < ub && (ub - ua) > half) || (ua > ub && (ua - ub) < half);\n}\nmodule.exports = { serialGreater32 };\n",
            wrong_code: "function serialGreater32(a, b) { return a > b; }\nmodule.exports = { serialGreater32 };\n",
            rationale: "Applies strict RFC 1982 2^31 wraparound ordering over unsigned 32-bit integers.",
        },
        NetCodeTpl {
            slug: "cidr-coalesce",
            title: "Adjacent IPv4 CIDR Range Coalescing",
            prompt: "Implement `coalesce_cidrs(cidrs)` in `src/solution.py` collapsing overlapping or adjacent sibling IPv4 CIDR blocks (e.g., `/25` + `/25` siblings -> `/24`) into minimal sorted canonical CIDR strings.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def coalesce_cidrs(cidrs):\n    return list(cidrs)\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import coalesce_cidrs\nassert coalesce_cidrs(['10.0.0.0/25', '10.0.0.128/25']) == ['10.0.0.0/24']\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import coalesce_cidrs\nassert coalesce_cidrs(['192.168.1.0/25', '192.168.1.128/25', '192.168.0.0/24']) == ['192.168.0.0/23']\nassert coalesce_cidrs(['10.0.0.0/24', '10.0.0.128/25']) == ['10.0.0.0/24']\n",
            oracle_code: "def _to_u32(s):\n    ps = [int(x) for x in s.split('.')]\n    return (ps[0] << 24) | (ps[1] << 16) | (ps[2] << 8) | ps[3]\ndef _from_u32(v):\n    return f'{(v>>24)&255}.{(v>>16)&255}.{(v>>8)&255}.{v&255}'\ndef coalesce_cidrs(cidrs):\n    if not cidrs: return []\n    intervals = []\n    for c in cidrs:\n        ip_s, p_s = c.split('/'); p = int(p_s)\n        sz = 1 << (32 - p)\n        base = _to_u32(ip_s) & (~(sz - 1) & 0xffffffff)\n        intervals.append((base, base + sz))\n    intervals.sort()\n    merged = []\n    for s, e in intervals:\n        if merged and s <= merged[-1][1]:\n            merged[-1] = (merged[-1][0], max(merged[-1][1], e))\n        else:\n            merged.append((s, e))\n    out = []\n    for s, e in merged:\n        cur = s\n        while cur < e:\n            step = 1 << (cur & -cur).bit_length() - 1 if cur != 0 else (1 << 32)\n            while cur + step > e:\n                step >>= 1\n            plen = 32 - (step.bit_length() - 1)\n            out.append(f'{_from_u32(cur)}/{plen}')\n            cur += step\n    return out\n",
            wrong_code: "def coalesce_cidrs(cidrs): return sorted(set(cidrs))\n",
            rationale: "Merges contiguous u32 half-open intervals then decomposes each merged span into maximal aligned CIDR blocks.",
        },
        NetCodeTpl {
            slug: "ws-mask-codec",
            title: "RFC 6455 WebSocket Payload Mask XOR Codec",
            prompt: "Implement `wsMaskPayload(bytes, maskKey4)` in `src/solution.js` XORing each byte `i` with `maskKey4[i % 4]` (rejecting keys of length != 4).",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "function wsMaskPayload(bytes, key) { return []; }\nmodule.exports = { wsMaskPayload };\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { wsMaskPayload } = require('../src/solution');\nconst m = wsMaskPayload([10, 20, 30, 40, 50], [1, 2, 3, 4]);\nassert.deepStrictEqual(wsMaskPayload(m, [1, 2, 3, 4]), [10, 20, 30, 40, 50]);\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { wsMaskPayload } = require('../src/solution');\nassert.deepStrictEqual(wsMaskPayload([], [1,2,3,4]), []);\nassert.deepStrictEqual(wsMaskPayload([0xff, 0x00], [0xaa, 0xbb, 0xcc, 0xdd]), [0x55, 0xbb]);\nassert.throws(() => wsMaskPayload([1], [1, 2]));\n",
            oracle_code: "function wsMaskPayload(bytes, key) {\n  if (!Array.isArray(key) || key.length !== 4) throw new Error('4-byte key required');\n  return bytes.map((b, i) => (b ^ key[i & 3]) & 0xff);\n}\nmodule.exports = { wsMaskPayload };\n",
            wrong_code: "function wsMaskPayload(b){return b;}\nmodule.exports={wsMaskPayload};\n",
            rationale: "Applies involutive 4-byte rotating XOR mask validating key length.",
        },
        NetCodeTpl {
            slug: "json-merge-patch",
            title: "RFC 7396 JSON Merge Patch Applier",
            prompt: "Implement `apply_merge_patch(target, patch)` in `src/solution.py` conforming strictly to RFC 7396: object patches delete keys mapped to `None`, overwrite arrays/scalars, and recurse into nested dicts.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def apply_merge_patch(target, patch):\n    return target\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import apply_merge_patch\nassert apply_merge_patch({'a': 1, 'b': 2}, {'b': None, 'c': 3}) == {'a': 1, 'c': 3}\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import apply_merge_patch\nt = {'a': {'b': 'c', 'd': 'e'}, 'arr': [1, 2]}\np = {'a': {'d': None, 'f': 'g'}, 'arr': [9]}\nassert apply_merge_patch(t, p) == {'a': {'b': 'c', 'f': 'g'}, 'arr': [9]}\nassert apply_merge_patch({'a': 1}, [1, 2]) == [1, 2]\n",
            oracle_code: "def apply_merge_patch(target, patch):\n    if not isinstance(patch, dict):\n        return patch\n    out = dict(target) if isinstance(target, dict) else {}\n    for k, v in patch.items():\n        if v is None:\n            out.pop(k, None)\n        else:\n            out[k] = apply_merge_patch(out.get(k), v)\n    return out\n",
            wrong_code: "def apply_merge_patch(t, p): return {**(t or {}), **(p if isinstance(p, dict) else {})}\n",
            rationale: "Recursive RFC 7396 implementation handling null-key deletion and non-dict replacement without mutating input.",
        },
        NetCodeTpl {
            slug: "hrw-rendezvous",
            title: "Highest Random Weight (Rendezvous) Partition Selector",
            prompt: "Implement `hrw_select(nodes, key, k)` in `src/solution.py` picking top-`k` distinct nodes sorted descending by SHA-256 weight `(hash(f'{node}:{key}'), node)` cleanly.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def hrw_select(nodes, key, k):\n    return []\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import hrw_select\np = hrw_select(['n1', 'n2', 'n3'], 'obj-9', 2)\nassert len(p) == 2 and len(set(p)) == 2\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import hrw_select\nfull = hrw_select(['n1', 'n2', 'n3', 'n4'], 'k42', 4)\ndropped = hrw_select(['n1', 'n2', 'n4'], 'k42', 3)\nassert [n for n in full if n != 'n3'] == dropped\nassert hrw_select(['n1', 'n2', 'n3', 'n4'], 'keyA', 2) == hrw_select(['n4', 'n3', 'n2', 'n1'], 'keyA', 2)\nassert hrw_select(['n1', 'n1'], 'k', 2) == ['n1']\nassert hrw_select([], 'k', 2) == []\n",
            oracle_code: "import hashlib\ndef hrw_select(nodes, key, k):\n    if k <= 0 or not nodes: return []\n    scored = []\n    for n in set(nodes):\n        w = hashlib.sha256(f'{n}:{key}'.encode('utf-8')).hexdigest()\n        scored.append((w, n))\n    scored.sort(key=lambda item: (item[0], item[1]), reverse=True)\n    return [n for _, n in scored[:k]]\n",
            wrong_code: "def hrw_select(nodes, key, k): return list(nodes[:k])\n",
            rationale: "Rendezvous hashing preserves relative ranking order across node additions/removals.",
        },
        NetCodeTpl {
            slug: "base64url-codec",
            title: "RFC 4648 Section 5 Base64URL Unpadded Codec",
            prompt: "Implement `b64urlEncode(bytes)` and `b64urlDecode(str)` in `src/solution.js` mapping byte arrays `[u8...]` to unpadded URL-safe ASCII strings (`-` and `_`).",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "function b64urlEncode(b){return '';} function b64urlDecode(s){return [];}\nmodule.exports={b64urlEncode,b64urlDecode};\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { b64urlEncode, b64urlDecode } = require('../src/solution');\nconst e = b64urlEncode([251, 255, 191]);\nassert.ok(!e.includes('+') && !e.includes('/') && !e.includes('='));\nassert.deepStrictEqual(b64urlDecode(e), [251, 255, 191]);\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { b64urlEncode, b64urlDecode } = require('../src/solution');\nfor (const arr of [[], [0], [1,2], [1,2,3], [255,0,254,128]]) {\n  assert.deepStrictEqual(b64urlDecode(b64urlEncode(arr)), arr);\n}\n",
            oracle_code: "function b64urlEncode(bytes) {\n  return Buffer.from(bytes).toString('base64').replace(/\\+/g, '-').replace(/\\//g, '_').replace(/=+$/, '');\n}\nfunction b64urlDecode(s) {\n  const std = s.replace(/-/g, '+').replace(/_/g, '/') + '='.repeat((4 - (s.length % 4)) % 4);\n  return Array.from(Buffer.from(std, 'base64'));\n}\nmodule.exports = { b64urlEncode, b64urlDecode };\n",
            wrong_code: "function b64urlEncode(b){return b.join(',');} function b64urlDecode(s){return [];}\nmodule.exports={b64urlEncode,b64urlDecode};\n",
            rationale: "Converts Buffer base64 to URL-safe unpadded alphabet cleanly across mod-3 byte lengths.",
        },
        NetCodeTpl {
            slug: "consistent-range-map",
            title: "Sorted Key-Range Shard Router Binary Search",
            prompt: "Implement `route_key(shards, key)` in `src/solution.py` where `shards` is `[{'id': str, 'start': str, 'end': str}, ...]` with inclusive `[start, end]`. Return matching `shard_id` via binary search or `None`.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def route_key(shards, key):\n    return None\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import route_key\nsh = [{'id':'s1','start':'a','end':'m'},{'id':'s2','start':'n','end':'z'}]\nassert route_key(sh, 'cat') == 's1'\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import route_key\nsh = [{'id':'s2','start':'n','end':'t'},{'id':'s1','start':'a','end':'f'},{'id':'s3','start':'x','end':'z'}]\nassert route_key(sh, 'a') == 's1'\nassert route_key(sh, 'm') is None\nassert route_key(sh, 'yak') == 's3'\n",
            oracle_code: "def route_key(shards, key):\n    ordered = sorted(shards, key=lambda s: s['start'])\n    lo, hi = 0, len(ordered) - 1\n    while lo <= hi:\n        mid = (lo + hi) // 2\n        s = ordered[mid]\n        if s['start'] <= key <= s['end']:\n            return s['id']\n        if key < s['start']: hi = mid - 1\n        else: lo = mid + 1\n    return None\n",
            wrong_code: "def route_key(shards, key): return shards[0]['id'] if shards else None\n",
            rationale: "Sorts shard descriptors by lower bound then binary-searches gap-aware inclusive intervals.",
        },
    ];

    let mut out = Vec::with_capacity(32);
    for cohort in 1..=4usize {
        for (idx, tpl) in tpls.iter().enumerate() {
            let task_id = format!(
                "code-net-{:03}-{}",
                (cohort - 1) * tpls.len() + idx + 1,
                tpl.slug
            );
            out.push(assemble_net_code(task_id, tpl, cohort));
        }
    }
    out
}
