use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct NetPatchSpec {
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

fn assemble_net_patch(task_id: String, spec: &NetPatchSpec, cohort: usize) -> TaskBundle {
    let test_cmd = match spec.language {
        TaskLanguage::Python => vec!["python3".to_string(), spec.hid_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), spec.hid_path.to_string()],
        _ => vec!["python3".to_string(), spec.hid_path.to_string()],
    };
    let header = match spec.language {
        TaskLanguage::Python => format!("# patch_net={task_id} cohort={cohort}\n"),
        TaskLanguage::NodeJs => format!("// patch_net={task_id} cohort={cohort}\n"),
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
        grader_revision: "patch-net-v1.0".to_string(),
        pass_definition: PassDefinition::PatchAppliesAndHiddenTestsPass,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", spec.title, task_id),
            prompt: format!(
                "Incident ticket BO-NET-{cohort:03}: {}\n\nInspect `{}` and `{}` and repair `{}` cleanly.",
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
                description: "Drops network RFC single-label or weak-ETag rule".to_string(),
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
            author: "bench-observatory-network".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-06-19T00:00:00Z".to_string(),
            source_kind: "synthetic_net_patch".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-netpatch-{}", spec.slug)),
            restrictions: vec![],
        },
        tags: vec!["net-patch".to_string(), spec.slug.to_string()],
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

/// Generates 32 held-out multi-file repository patches for TLS wildcard matching, HTTP ETag,
/// gRPC deadline propagation, S3 multipart ETags, and connection draining.
pub fn generate_network_patch_tasks() -> Vec<TaskBundle> {
    let specs = vec![
        NetPatchSpec {
            slug: "tls-sni-wildcard",
            title: "RFC 6125 Single-Label TLS Wildcard SAN Matcher",
            summary: "`match_tls_host` lets `*.example.com` match multi-level subdomains (`a.b.example.com`) and ignores case normalization (`src/san_util.py`).",
            language: TaskLanguage::Python,
            file_a: "src/tls_match.py",
            buggy_a: "from src.san_util import norm_host\ndef match_tls_host(pattern, host):\n    p, h = norm_host(pattern), norm_host(host)\n    if p.startswith('*.'):\n        return h.endswith(p[1:])\n    return p == h\n",
            fixed_a: "from src.san_util import norm_host\ndef match_tls_host(pattern, host):\n    p, h = norm_host(pattern), norm_host(host)\n    if p.startswith('*.'):\n        suffix = p[1:]\n        if not h.endswith(suffix) or len(h) <= len(suffix):\n            return False\n        prefix = h[:-len(suffix)]\n        return '.' not in prefix\n    return p == h\n",
            file_b: "src/san_util.py",
            content_b: "def norm_host(s): return s.strip().rstrip('.').lower()\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.tls_match import match_tls_host\nassert match_tls_host('*.Example.COM', 'api.example.com') is True\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.tls_match import match_tls_host\nassert match_tls_host('*.example.com', 'a.b.example.com') is False\nassert match_tls_host('*.example.com', 'example.com') is False\nassert match_tls_host('foo.com', 'FOO.COM.') is True\n",
            wrong_a: "from src.san_util import norm_host\ndef match_tls_host(p, h): return '*' in p or p == h\n",
            rationale: "Restricts '*' wildcard strictly to the leftmost single DNS label per RFC 6125.",
        },
        NetPatchSpec {
            slug: "http-etag-weak",
            title: "RFC 9110 Strong vs Weak ETag Comparison in Conditional GET",
            summary: "`is_if_none_match_hit` uses strong comparison instead of weak comparison (`src/etag_norm.js`) for GET/HEAD caching.",
            language: TaskLanguage::NodeJs,
            file_a: "src/etag.js",
            buggy_a: "const { splitTags } = require('./etag_norm');\nfunction isIfNoneMatchHit(headerVal, currentEtag) {\n  return splitTags(headerVal).includes(currentEtag);\n}\nmodule.exports = { isIfNoneMatchHit };\n",
            fixed_a: "const { splitTags, stripWeak } = require('./etag_norm');\nfunction isIfNoneMatchHit(headerVal, currentEtag) {\n  const cur = stripWeak(currentEtag);\n  return splitTags(headerVal).some(t => t === '*' || stripWeak(t) === cur);\n}\nmodule.exports = { isIfNoneMatchHit };\n",
            file_b: "src/etag_norm.js",
            content_b: "function splitTags(h) { return String(h).split(',').map(s => s.trim()).filter(Boolean); }\nfunction stripWeak(t) { return t.startsWith('W/') ? t.slice(2) : t; }\nmodule.exports = { splitTags, stripWeak };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { isIfNoneMatchHit } = require('../src/etag');\nassert.strictEqual(isIfNoneMatchHit('W/\"v1\", \"v2\"', '\"v1\"'), true);\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { isIfNoneMatchHit } = require('../src/etag');\nassert.strictEqual(isIfNoneMatchHit('*', '\"anything\"'), true);\nassert.strictEqual(isIfNoneMatchHit('W/\"abc\"', '\"abc\"'), true);\nassert.strictEqual(isIfNoneMatchHit('\"def\"', '\"abc\"'), false);\n",
            wrong_a: "const { splitTags } = require('./etag_norm');\nfunction isIfNoneMatchHit(){return false;}\nmodule.exports={isIfNoneMatchHit};\n",
            rationale: "Applies weak equivalence (stripping W/) and '*' wildcard matching cleanly.",
        },
        NetPatchSpec {
            slug: "grpc-deadline-cap",
            title: "RPC Deadline Propagation Monotonic Tightening",
            summary: "`compute_downstream_deadline` overwrites tight parent RPC deadlines with larger local defaults (`DEFAULT_HOP_MS` in `src/rpc_cfg.py`).",
            language: TaskLanguage::Python,
            file_a: "src/deadline.py",
            buggy_a: "from src.rpc_cfg import DEFAULT_HOP_MS, MIN_WIRE_BUDGET_MS\ndef compute_downstream_deadline(parent_rem_ms, local_override_ms=None):\n    return local_override_ms if local_override_ms is not None else DEFAULT_HOP_MS\n",
            fixed_a: "from src.rpc_cfg import DEFAULT_HOP_MS, MIN_WIRE_BUDGET_MS\ndef compute_downstream_deadline(parent_rem_ms, local_override_ms=None):\n    local = local_override_ms if local_override_ms is not None else DEFAULT_HOP_MS\n    effective = min(parent_rem_ms, local)\n    return max(0, effective - MIN_WIRE_BUDGET_MS)\n",
            file_b: "src/rpc_cfg.py",
            content_b: "DEFAULT_HOP_MS = 2000\nMIN_WIRE_BUDGET_MS = 50\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.deadline import compute_downstream_deadline\nassert compute_downstream_deadline(500) == 450\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.deadline import compute_downstream_deadline\nassert compute_downstream_deadline(500, 3000) == 450\nassert compute_downstream_deadline(3000, 400) == 350\nassert compute_downstream_deadline(20) == 0\n",
            wrong_a: "from src.rpc_cfg import DEFAULT_HOP_MS\ndef compute_downstream_deadline(p, l=None): return p\n",
            rationale: "Tightens downstream budget using min(parent, local) minus MIN_WIRE_BUDGET_MS clamped at 0.",
        },
        NetPatchSpec {
            slug: "s3-multipart-etag",
            title: "Deterministic S3 Multipart ETag Checksum Combiner",
            summary: "`combine_part_etags` concatenates hex strings literally instead of combining raw binary digests followed by `-N` suffix (`src/md5_hex.py`).",
            language: TaskLanguage::Python,
            file_a: "src/multipart.py",
            buggy_a: "from src.md5_hex import md5_bytes_hex\ndef combine_part_etags(part_hex_digests):\n    if not part_hex_digests: raise ValueError('empty')\n    return md5_bytes_hex(''.join(part_hex_digests).encode('ascii'))\n",
            fixed_a: "from src.md5_hex import md5_bytes_hex\ndef combine_part_etags(part_hex_digests):\n    if not part_hex_digests: raise ValueError('empty')\n    raw = b''.join(bytes.fromhex(h.strip('\"')) for h in part_hex_digests)\n    return f\"{md5_bytes_hex(raw)}-{len(part_hex_digests)}\"\n",
            file_b: "src/md5_hex.py",
            content_b: "import hashlib\ndef md5_bytes_hex(b): return hashlib.md5(b).hexdigest()\n",
            vis_path: "tests/test_visible.py",
            vis_code: "import hashlib\nfrom src.multipart import combine_part_etags\np1 = hashlib.md5(b'a').hexdigest()\nassert combine_part_etags([p1]).endswith('-1')\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "import hashlib\nfrom src.multipart import combine_part_etags\np1, p2 = hashlib.md5(b'abc').hexdigest(), hashlib.md5(b'xyz').hexdigest()\nexp = hashlib.md5(bytes.fromhex(p1) + bytes.fromhex(p2)).hexdigest() + '-2'\nassert combine_part_etags([f'\"{p1}\"', p2]) == exp\n",
            wrong_a: "from src.md5_hex import md5_bytes_hex\ndef combine_part_etags(parts): return parts[0]\n",
            rationale: "Decodes part MD5 hex digests to raw bytes before hashing and appends -partCount suffix.",
        },
        NetPatchSpec {
            slug: "lb-drain-gate",
            title: "Zero-Downtime Backend Pool Graceful Drain Gate",
            summary: "`BackendRouter.pickEndpoint` keeps sending new requests to draining nodes (`src/ep_state.js`) even before active counts drop.",
            language: TaskLanguage::NodeJs,
            file_a: "src/lb.js",
            buggy_a: "const { State } = require('./ep_state');\nclass BackendRouter {\n  constructor(eps) { this.eps = eps; }\n  pickEndpoint() {\n    const up = this.eps.filter(e => e.state !== State.DOWN);\n    return up.length ? up.sort((a,b) => a.inflight - b.inflight)[0].id : null;\n  }\n}\nmodule.exports = { BackendRouter };\n",
            fixed_a: "const { State } = require('./ep_state');\nclass BackendRouter {\n  constructor(eps) { this.eps = eps; }\n  pickEndpoint() {\n    const up = this.eps.filter(e => e.state === State.READY);\n    return up.length ? up.sort((a,b) => (a.inflight - b.inflight) || (a.id < b.id ? -1 : 1))[0].id : null;\n  }\n}\nmodule.exports = { BackendRouter };\n",
            file_b: "src/ep_state.js",
            content_b: "module.exports = { State: { READY: 'ready', DRAINING: 'draining', DOWN: 'down' } };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { BackendRouter } = require('../src/lb');\nconst r = new BackendRouter([{ id: 'b1', state: 'ready', inflight: 2 }, { id: 'b2', state: 'draining', inflight: 0 }]);\nassert.strictEqual(r.pickEndpoint(), 'b1');\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { BackendRouter } = require('../src/lb');\nconst r = new BackendRouter([{ id: 'a', state: 'draining', inflight: 0 }, { id: 'c', state: 'ready', inflight: 1 }, { id: 'b', state: 'ready', inflight: 1 }]);\nassert.strictEqual(r.pickEndpoint(), 'b');\n",
            wrong_a: "const { State } = require('./ep_state');\nclass BackendRouter { constructor(e){this.eps=e;} pickEndpoint(){return this.eps[0].id;} }\nmodule.exports = { BackendRouter };\n",
            rationale: "Filters strictly for State.READY and breaks lowest-inflight ties deterministically by endpoint id.",
        },
        NetPatchSpec {
            slug: "resp3-bulk-frame",
            title: "RESP3 Null & Length-Prefixed Bulk String Parser",
            summary: "`parse_bulk_string` misparses `$-1\\r\\n` null replies (`src/resp_err.py`) and skips trailing CRLF validation.",
            language: TaskLanguage::Python,
            file_a: "src/resp_parser.py",
            buggy_a: "from src.resp_err import RespProtocolError\ndef parse_bulk_string(raw):\n    if not raw.startswith('$'): raise RespProtocolError('not bulk')\n    hdr, rest = raw[1:].split('\\r\\n', 1)\n    return rest[:int(hdr)]\n",
            fixed_a: "from src.resp_err import RespProtocolError\ndef parse_bulk_string(raw):\n    if not raw.startswith('$') or '\\r\\n' not in raw:\n        raise RespProtocolError('bad bulk header')\n    hdr, rest = raw[1:].split('\\r\\n', 1)\n    n = int(hdr)\n    if n == -1:\n        return None\n    if n < 0 or len(rest) != n + 2 or not rest.endswith('\\r\\n'):\n        raise RespProtocolError('length mismatch or missing trailing CRLF')\n    return rest[:n]\n",
            file_b: "src/resp_err.py",
            content_b: "class RespProtocolError(ValueError):\n    pass\n",
            vis_path: "tests/test_visible.py",
            vis_code: "from src.resp_parser import parse_bulk_string\nassert parse_bulk_string('$5\\r\\nhello\\r\\n') == 'hello'\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "from src.resp_parser import parse_bulk_string\nfrom src.resp_err import RespProtocolError\nassert parse_bulk_string('$-1\\r\\n') is None\nassert parse_bulk_string('$0\\r\\n\\r\\n') == ''\nfor bad in ['$3\\r\\nhi\\r\\n', '$2\\r\\nab', '$-2\\r\\n']:\n    try:\n        parse_bulk_string(bad)\n        raise AssertionError('bad frame accepted')\n    except RespProtocolError:\n        pass\n",
            wrong_a: "from src.resp_err import RespProtocolError\ndef parse_bulk_string(r): return r\n",
            rationale: "Handles $-1\\r\\n null bulk strings and validates exact payload length + trailing CRLF.",
        },
        NetPatchSpec {
            slug: "http-forwarded-ip",
            title: "Trusted Proxy X-Forwarded-For Rightmost Client Extractor",
            summary: "`extract_client_ip` takes the spoofable leftmost `X-Forwarded-For` header instead of walking right-to-left past `TRUSTED_PROXIES` (`src/proxies.js`).",
            language: TaskLanguage::NodeJs,
            file_a: "src/client_ip.js",
            buggy_a: "const { TRUSTED_PROXIES } = require('./proxies');\nfunction extractClientIp(xffHeader, peerIp) {\n  if (!xffHeader) return peerIp;\n  return xffHeader.split(',')[0].trim();\n}\nmodule.exports = { extractClientIp };\n",
            fixed_a: "const { TRUSTED_PROXIES } = require('./proxies');\nfunction extractClientIp(xffHeader, peerIp) {\n  if (!TRUSTED_PROXIES.has(peerIp) || !xffHeader) return peerIp;\n  const hops = xffHeader.split(',').map(s => s.trim()).filter(Boolean);\n  for (let i = hops.length - 1; i >= 0; i--) {\n    if (!TRUSTED_PROXIES.has(hops[i])) return hops[i];\n  }\n  return peerIp;\n}\nmodule.exports = { extractClientIp };\n",
            file_b: "src/proxies.js",
            content_b: "module.exports = { TRUSTED_PROXIES: new Set(['10.0.0.1', '10.0.0.2']) };\n",
            vis_path: "tests/test_visible.js",
            vis_code: "const assert = require('assert');\nconst { extractClientIp } = require('../src/client_ip');\nassert.strictEqual(extractClientIp('203.0.113.5, 10.0.0.2', '10.0.0.1'), '203.0.113.5');\n",
            hid_path: "tests/test_hidden.js",
            hid_code: "const assert = require('assert');\nconst { extractClientIp } = require('../src/client_ip');\nassert.strictEqual(extractClientIp('1.2.3.4, 198.51.100.9, 10.0.0.2', '10.0.0.1'), '198.51.100.9');\nassert.strictEqual(extractClientIp('1.2.3.4', '192.0.2.8'), '192.0.2.8');\n",
            wrong_a: "const { TRUSTED_PROXIES } = require('./proxies');\nfunction extractClientIp(x, p){return p;}\nmodule.exports={extractClientIp};\n",
            rationale: "Ignores XFF from untrusted direct peers and returns rightmost non-trusted hop.",
        },
        NetPatchSpec {
            slug: "webhook-hmac-skew",
            title: "Webhook Replay Window and Signature Order Guard",
            summary: "`verify_webhook` ignores timestamp staleness beyond `MAX_REPLAY_AGE_SEC` (`src/wh_cfg.py`) when validating signed webhook payloads.",
            language: TaskLanguage::Python,
            file_a: "src/wh_verify.py",
            buggy_a: "import hmac, hashlib\nfrom src.wh_cfg import MAX_REPLAY_AGE_SEC\ndef verify_webhook(secret, ts_sec, now_sec, body, sig_hex):\n    exp = hmac.new(secret, f'{ts_sec}.{body}'.encode('utf-8'), hashlib.sha256).hexdigest()\n    return hmac.compare_digest(exp, sig_hex)\n",
            fixed_a: "import hmac, hashlib\nfrom src.wh_cfg import MAX_REPLAY_AGE_SEC\ndef verify_webhook(secret, ts_sec, now_sec, body, sig_hex):\n    if abs(now_sec - ts_sec) > MAX_REPLAY_AGE_SEC:\n        return False\n    exp = hmac.new(secret, f'{ts_sec}.{body}'.encode('utf-8'), hashlib.sha256).hexdigest()\n    return hmac.compare_digest(exp, sig_hex)\n",
            file_b: "src/wh_cfg.py",
            content_b: "MAX_REPLAY_AGE_SEC = 300\n",
            vis_path: "tests/test_visible.py",
            vis_code: "import hmac, hashlib\nfrom src.wh_verify import verify_webhook\nsig = hmac.new(b'k', b'1000.hi', hashlib.sha256).hexdigest()\nassert verify_webhook(b'k', 1000, 1100, 'hi', sig) is True\n",
            hid_path: "tests/test_hidden.py",
            hid_code: "import hmac, hashlib\nfrom src.wh_verify import verify_webhook\nsig = hmac.new(b'k', b'1000.hi', hashlib.sha256).hexdigest()\nassert verify_webhook(b'k', 1000, 1301, 'hi', sig) is False\nassert verify_webhook(b'k', 1000, 699, 'hi', sig) is False\nassert verify_webhook(b'k', 1000, 1299, 'hi', sig) is True\n",
            wrong_a: "from src.wh_cfg import MAX_REPLAY_AGE_SEC\ndef verify_webhook(s,t,n,b,sig): return True\n",
            rationale: "Checks symmetric replay skew window abs(now - ts) <= MAX_REPLAY_AGE_SEC with constant-time digest verify.",
        },
    ];

    let mut out = Vec::with_capacity(32);
    for cohort in 1..=4usize {
        for (idx, spec) in specs.iter().enumerate() {
            let task_id = format!(
                "patch-net-{:03}-{}",
                (cohort - 1) * specs.len() + idx + 1,
                spec.slug
            );
            out.push(assemble_net_patch(task_id, spec, cohort));
        }
    }
    out
}
