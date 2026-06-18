use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct SysCodeTemplate {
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

fn assemble_sys_code(task_id: String, tpl: &SysCodeTemplate, cohort: usize) -> TaskBundle {
    let test_cmd = match tpl.language {
        TaskLanguage::Python => vec!["python3".to_string(), tpl.hidden_path.to_string()],
        TaskLanguage::NodeJs => vec!["node".to_string(), tpl.hidden_path.to_string()],
        TaskLanguage::Rust => vec![tpl.hidden_path.to_string()],
        _ => vec!["python3".to_string(), tpl.hidden_path.to_string()],
    };
    let hdr = match tpl.language {
        TaskLanguage::Python => format!("# sys_code={task_id} cohort={cohort}\n"),
        TaskLanguage::NodeJs | TaskLanguage::Rust => {
            format!("// sys_code={task_id} cohort={cohort}\n")
        }
        _ => String::new(),
    };
    let ftr = match tpl.language {
        TaskLanguage::Python => format!("\nassert '{task_id}' != '' # cohort {cohort}\n"),
        TaskLanguage::NodeJs => {
            format!("\nif (!'{task_id}') throw new Error('bad'); // cohort {cohort}\n")
        }
        TaskLanguage::Rust => format!("\n// hidden-sys={task_id} cohort={cohort}\n"),
        _ => String::new(),
    };

    let mut bundle = TaskBundle {
        schema_version: "bo.task.v1".to_string(),
        task_id: task_id.clone(),
        domain: TaskDomain::CodeCreation,
        language: tpl.language,
        split: TaskSplit::HeldOut,
        grader_revision: "code-sys-grader-v1.0".to_string(),
        pass_definition: PassDefinition::AllHiddenTestsPass,
        resource_policy: ResourcePolicy {
            wall_timeout_ms: 20_000,
            ..ResourcePolicy::default()
        },
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", tpl.title, task_id),
            prompt: format!(
                "{}\n\nSystems cohort #{cohort}: validate malformed frame inputs and strict boundary invariants.",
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
                description: "Naive encoder/decoder missing boundary validation".to_string(),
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
            author: "bench-observatory-systems".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-06-05T00:00:00Z".to_string(),
            source_kind: "synthetic_systems_protocol".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-syscode-{}", tpl.slug)),
            restrictions: vec![],
        },
        tags: vec!["systems".to_string(), tpl.slug.to_string()],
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

/// Generates 32 held-out protocol codec, framing, cryptography, and sketch tasks across Python, Node.js, and Rust.
pub fn generate_systems_code_tasks() -> Vec<TaskBundle> {
    let tpls = vec![
        SysCodeTemplate {
            slug: "bencode-codec",
            title: "Canonical Bencode Encoder and Decoder",
            prompt: "Implement `bencode_encode(val)` and `bencode_decode(raw)` in `src/solution.py` supporting `int`, `str` (UTF-8), `list`, and sorted-key `dict`. Reject malformed leading zeros (`i03e`, `i-0e`) and trailing garbage with `ValueError`.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def bencode_encode(val):\n    return b''\n\ndef bencode_decode(raw):\n    return None\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import bencode_encode, bencode_decode\nassert bencode_encode({'b': 2, 'a': 'hi'}) == b'd1:a2:hi1:bi2ee'\nassert bencode_decode(b'li-4e3:fooe') == [-4, 'foo']\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import bencode_encode, bencode_decode\nfor obj in [0, -99, {'z': [1, 'ok', {'k': 0}], 'a': ''}, []]:\n    assert bencode_decode(bencode_encode(obj)) == obj\nfor bad in [b'i03e', b'i-0e', b'i4eEXTRA', b'99:abc', b'']: \n    try:\n        bencode_decode(bad)\n        raise AssertionError('expected ValueError')\n    except ValueError:\n        pass\n",
            oracle_code: "def bencode_encode(val):\n    if isinstance(val, bool):\n        raise ValueError('bool disallowed')\n    if isinstance(val, int):\n        return f'i{val}e'.encode('utf-8')\n    if isinstance(val, str):\n        b = val.encode('utf-8')\n        return f'{len(b)}:'.encode('utf-8') + b\n    if isinstance(val, list):\n        return b'l' + b''.join(bencode_encode(x) for x in val) + b'e'\n    if isinstance(val, dict):\n        items = sorted(val.items(), key=lambda kv: kv[0].encode('utf-8'))\n        return b'd' + b''.join(bencode_encode(str(k)) + bencode_encode(v) for k, v in items) + b'e'\n    raise ValueError('unsupported type')\n\ndef bencode_decode(raw):\n    if not raw:\n        raise ValueError('empty')\n    def parse(pos):\n        if pos >= len(raw):\n            raise ValueError('eof')\n        ch = raw[pos:pos+1]\n        if ch == b'i':\n            end = raw.find(b'e', pos + 1)\n            if end == -1:\n                raise ValueError('unterminated int')\n            s = raw[pos+1:end].decode('ascii')\n            if not s or s == '-0' or (len(s) > 1 and s[0] == '0') or (s.startswith('-0') and len(s) > 2):\n                raise ValueError('bad int leading zero')\n            return int(s), end + 1\n        if ch == b'l':\n            pos += 1\n            out = []\n            while pos < len(raw) and raw[pos:pos+1] != b'e':\n                v, pos = parse(pos)\n                out.append(v)\n            if pos >= len(raw):\n                raise ValueError('unterminated list')\n            return out, pos + 1\n        if ch == b'd':\n            pos += 1\n            out = {}\n            while pos < len(raw) and raw[pos:pos+1] != b'e':\n                k, pos = parse(pos)\n                if not isinstance(k, str):\n                    raise ValueError('dict key must be str')\n                v, pos = parse(pos)\n                out[k] = v\n            if pos >= len(raw):\n                raise ValueError('unterminated dict')\n            return out, pos + 1\n        if ch.isdigit():\n            colon = raw.find(b':', pos)\n            if colon == -1:\n                raise ValueError('missing colon')\n            slen = int(raw[pos:colon].decode('ascii'))\n            start = colon + 1\n            if start + slen > len(raw):\n                raise ValueError('truncated bytes')\n            return raw[start:start+slen].decode('utf-8'), start + slen\n        raise ValueError('unexpected token')\n    val, end_pos = parse(0)\n    if end_pos != len(raw):\n        raise ValueError('trailing bytes')\n    return val\n",
            wrong_code: "def bencode_encode(val): return repr(val).encode()\ndef bencode_decode(raw): return eval(raw.decode())\n",
            rationale: "Recursive descent Bencode parser rejecting leading zeros, '-0', truncated strings, and trailing bytes.",
        },
        SysCodeTemplate {
            slug: "zigzag-varint",
            title: "Signed ZigZag LEB128 Varint Codec",
            prompt: "Implement `encodeZigZagVarint(n)` and `decodeZigZagVarint(bytes)` in `src/solution.js` for signed 32-bit integers (`-2147483648..2147483647`).",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "function encodeZigZagVarint(n) { return []; }\nfunction decodeZigZagVarint(bytes) { return 0; }\nmodule.exports = { encodeZigZagVarint, decodeZigZagVarint };\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { encodeZigZagVarint, decodeZigZagVarint } = require('../src/solution');\nassert.deepStrictEqual(encodeZigZagVarint(-1), [1]);\nassert.strictEqual(decodeZigZagVarint(encodeZigZagVarint(-150000)), -150000);\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { encodeZigZagVarint, decodeZigZagVarint } = require('../src/solution');\nfor (const v of [0, 1, -1, 63, -64, 64, -65, 2147483647, -2147483648]) {\n  const enc = encodeZigZagVarint(v);\n  assert.strictEqual(decodeZigZagVarint(enc), v);\n}\nassert.throws(() => decodeZigZagVarint([]));\nassert.throws(() => decodeZigZagVarint([0x80]));\n",
            oracle_code: "function encodeZigZagVarint(n) {\n  let u = ((n << 1) ^ (n >> 31)) >>> 0;\n  const out = [];\n  while (u >= 0x80) { out.push((u & 0x7f) | 0x80); u >>>= 7; }\n  out.push(u);\n  return out;\n}\nfunction decodeZigZagVarint(bytes) {\n  if (!Array.isArray(bytes) || bytes.length === 0) throw new Error('empty');\n  let res = 0, shift = 0, done = false;\n  for (let i = 0; i < bytes.length; i++) {\n    const b = bytes[i];\n    if (shift >= 35) throw new Error('overflow');\n    res = (res | ((b & 0x7f) << shift)) >>> 0;\n    if ((b & 0x80) === 0) { done = true; if (i !== bytes.length - 1) throw new Error('trailing'); break; }\n    shift += 7;\n  }\n  if (!done) throw new Error('truncated');\n  return (res >>> 1) ^ -(res & 1);\n}\nmodule.exports = { encodeZigZagVarint, decodeZigZagVarint };\n",
            wrong_code: "function encodeZigZagVarint(n) { return [n & 0xff]; }\nfunction decodeZigZagVarint(bytes) { return bytes[0]; }\nmodule.exports = { encodeZigZagVarint, decodeZigZagVarint };\n",
            rationale: "Applies unsigned >>> arithmetic so 32-bit INT_MIN (-2^31) roundtrips cleanly.",
        },
        SysCodeTemplate {
            slug: "chunked-http-body",
            title: "HTTP/1.1 Chunked Transfer Body Decoder",
            prompt: "Implement `decode_chunked_body(raw_bytes)` in `src/solution.py` parsing hex chunk sizes with optional `;extension` headers and validating exact CRLF delimiters.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def decode_chunked_body(raw_bytes):\n    return b''\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import decode_chunked_body\nassert decode_chunked_body(b'5;k=v\\r\\nhello\\r\\n0\\r\\n\\r\\n') == b'hello'\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import decode_chunked_body\nraw = b'4\\r\\nWiki\\r\\n5\\r\\npedia\\r\\nE\\r\\n in\\r\\n\\r\\nchunks.\\r\\n0\\r\\nX-End: 1\\r\\n\\r\\n'\nassert decode_chunked_body(raw) == b'Wikipedia in\\r\\n\\r\\nchunks.'\nfor bad in [b'Z\\r\\n', b'5\\r\\nhi\\r\\n', b'3\\r\\nabc']:\n    try:\n        decode_chunked_body(bad)\n        raise AssertionError('expected ValueError')\n    except ValueError:\n        pass\n",
            oracle_code: "def decode_chunked_body(raw_bytes):\n    pos = 0\n    out = bytearray()\n    while True:\n        crlf = raw_bytes.find(b'\\r\\n', pos)\n        if crlf == -1:\n            raise ValueError('missing chunk header CRLF')\n        hdr = raw_bytes[pos:crlf].split(b';', 1)[0].strip()\n        try:\n            size = int(hdr, 16)\n        except ValueError as exc:\n            raise ValueError('invalid hex chunk size') from exc\n        if size < 0:\n            raise ValueError('negative chunk')\n        pos = crlf + 2\n        if size == 0:\n            break\n        if pos + size + 2 > len(raw_bytes) or raw_bytes[pos + size:pos + size + 2] != b'\\r\\n':\n            raise ValueError('truncated chunk or missing trailing CRLF')\n        out.extend(raw_bytes[pos:pos + size])\n        pos += size + 2\n    return bytes(out)\n",
            wrong_code: "def decode_chunked_body(raw_bytes): return raw_bytes.replace(b'\\r\\n', b'')\n",
            rationale: "Decodes hex sizes stripping chunk extensions and verifying data length + CRLF bounds.",
        },
        SysCodeTemplate {
            slug: "jwt-hs256-verify",
            title: "HS256 JWT Signature and Expiration Verifier",
            prompt: "Implement `verify_hs256_token(token, secret, now_epoch)` in `src/solution.py` returning `(valid: bool, claims_or_none)` checking 3 segments, constant-time HMAC-SHA256 verification, and `exp > now_epoch`.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "def verify_hs256_token(token, secret, now_epoch):\n    return (False, None)\n",
            visible_path: "tests/test_visible.py",
            visible_code: "import base64, hashlib, hmac, json\nfrom src.solution import verify_hs256_token\ndef mk(h, p, sec):\n    e = lambda o: base64.urlsafe_b64encode(json.dumps(o, separators=(',', ':')).encode()).rstrip(b'=')\n    msg = e(h) + b'.' + e(p)\n    sig = base64.urlsafe_b64encode(hmac.new(sec, msg, hashlib.sha256).digest()).rstrip(b'=')\n    return (msg + b'.' + sig).decode()\ntok = mk({'alg': 'HS256', 'typ': 'JWT'}, {'sub': 'u1', 'exp': 200}, b'k')\nok, claims = verify_hs256_token(tok, b'k', 150)\nassert ok and claims['sub'] == 'u1'\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "import base64, hashlib, hmac, json\nfrom src.solution import verify_hs256_token\ndef mk(h, p, sec):\n    e = lambda o: base64.urlsafe_b64encode(json.dumps(o, separators=(',', ':')).encode()).rstrip(b'=')\n    msg = e(h) + b'.' + e(p)\n    sig = base64.urlsafe_b64encode(hmac.new(sec, msg, hashlib.sha256).digest()).rstrip(b'=')\n    return (msg + b'.' + sig).decode()\ntok = mk({'alg': 'HS256'}, {'sub': 'u9', 'exp': 100}, b's3cr3t')\nassert verify_hs256_token(tok, b's3cr3t', 99) == (True, {'sub': 'u9', 'exp': 100})\nassert verify_hs256_token(tok, b's3cr3t', 100) == (False, None)\nassert verify_hs256_token(tok, b'wrong', 50) == (False, None)\ntok_none = mk({'alg': 'none'}, {'sub': 'u9', 'exp': 999}, b'')\nassert verify_hs256_token(tok_none, b'', 10) == (False, None)\n",
            oracle_code: "import base64, hashlib, hmac, json\ndef _b64d(seg):\n    pad = '=' * (-len(seg) % 4)\n    return base64.urlsafe_b64decode((seg + pad).encode('ascii'))\ndef verify_hs256_token(token, secret, now_epoch):\n    parts = token.split('.') if isinstance(token, str) else []\n    if len(parts) != 3:\n        return (False, None)\n    try:\n        hdr = json.loads(_b64d(parts[0]).decode('utf-8'))\n        claims = json.loads(_b64d(parts[1]).decode('utf-8'))\n        sig = _b64d(parts[2])\n    except Exception:\n        return (False, None)\n    if not isinstance(hdr, dict) or hdr.get('alg') != 'HS256' or not isinstance(claims, dict):\n        return (False, None)\n    exp = claims.get('exp')\n    if not isinstance(exp, (int, float)) or exp <= now_epoch:\n        return (False, None)\n    signing_input = f'{parts[0]}.{parts[1]}'.encode('ascii')\n    expected = hmac.new(secret, signing_input, hashlib.sha256).digest()\n    if not hmac.compare_digest(sig, expected):\n        return (False, None)\n    return (True, claims)\n",
            wrong_code: "def verify_hs256_token(token, secret, now_epoch): return (True, {'sub': 'bypass'})\n",
            rationale: "Enforces alg=='HS256' against alg=none downgrade, checks constant-time HMAC, and validates strict exp > now_epoch.",
        },
        SysCodeTemplate {
            slug: "vector-clock-cmp",
            title: "Vector Clock Partial Order Comparator",
            prompt: "Implement `compareVectorClocks(a, b)` in `src/solution.js` returning `'equal'`, `'before'`, `'after'`, or `'concurrent'` for sparse clock maps.",
            language: TaskLanguage::NodeJs,
            starter_path: "src/solution.js",
            starter_code: "function compareVectorClocks(a, b) { return 'concurrent'; }\nmodule.exports = { compareVectorClocks };\n",
            visible_path: "tests/test_visible.js",
            visible_code: "const assert = require('assert');\nconst { compareVectorClocks } = require('../src/solution');\nassert.strictEqual(compareVectorClocks({ n1: 1, n2: 0 }, { n1: 1 }), 'equal');\nassert.strictEqual(compareVectorClocks({ n1: 1 }, { n1: 2 }), 'before');\n",
            hidden_path: "tests/test_hidden.js",
            hidden_code: "const assert = require('assert');\nconst { compareVectorClocks } = require('../src/solution');\nassert.strictEqual(compareVectorClocks({}, {}), 'equal');\nassert.strictEqual(compareVectorClocks({ a: 2, b: 1 }, { a: 1, b: 2 }), 'concurrent');\nassert.strictEqual(compareVectorClocks({ a: 2, b: 1 }, { a: 2 }), 'after');\nassert.strictEqual(compareVectorClocks({ a: 1 }, { a: 1, b: 3 }), 'before');\n",
            oracle_code: "function compareVectorClocks(a, b) {\n  const keys = new Set([...Object.keys(a), ...Object.keys(b)]);\n  let less = false, greater = false;\n  for (const k of keys) {\n    const va = a[k] || 0;\n    const vb = b[k] || 0;\n    if (va < vb) less = true;\n    else if (va > vb) greater = true;\n  }\n  if (less && greater) return 'concurrent';\n  if (less) return 'before';\n  if (greater) return 'after';\n  return 'equal';\n}\nmodule.exports = { compareVectorClocks };\n",
            wrong_code: "function compareVectorClocks(a, b) { return JSON.stringify(a) === JSON.stringify(b) ? 'equal' : 'before'; }\nmodule.exports = { compareVectorClocks };\n",
            rationale: "Unifies missing keys to counter 0 and classifies strict product order.",
        },
        SysCodeTemplate {
            slug: "rust-leb128-codec",
            title: "Rust Unsigned LEB128 Decoder and Encoder",
            prompt: "Implement `encode_u64(v: u64) -> Vec<u8>` and `decode_u64(bytes: &[u8]) -> Result<(u64, usize), &'static str>` in `src/solution.rs`, rejecting truncated inputs and >10-byte overflow.",
            language: TaskLanguage::Rust,
            starter_path: "src/solution.rs",
            starter_code: "pub fn encode_u64(_v: u64) -> Vec<u8> { Vec::new() }\npub fn decode_u64(_bytes: &[u8]) -> Result<(u64, usize), &'static str> { Err(\"unimplemented\") }\n",
            visible_path: "tests/test_visible.rs",
            visible_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    let b = solution::encode_u64(624485);\n    assert_eq!(b, vec![0xE5, 0x8E, 0x26]);\n    assert_eq!(solution::decode_u64(&b), Ok((624485, 3)));\n}\n",
            hidden_path: "tests/test_hidden.rs",
            hidden_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    for v in [0u64, 1, 127, 128, u64::MAX] {\n        let enc = solution::encode_u64(v);\n        assert_eq!(solution::decode_u64(&enc), Ok((v, enc.len())));\n    }\n    assert!(solution::decode_u64(&[0x80]).is_err());\n    assert!(solution::decode_u64(&[]).is_err());\n}\n",
            oracle_code: "pub fn encode_u64(mut v: u64) -> Vec<u8> {\n    let mut out = Vec::new();\n    loop {\n        let byte = (v & 0x7f) as u8;\n        v >>= 7;\n        if v == 0 { out.push(byte); break; }\n        out.push(byte | 0x80);\n    }\n    out\n}\npub fn decode_u64(bytes: &[u8]) -> Result<(u64, usize), &'static str> {\n    let mut result = 0u64;\n    let mut shift = 0u32;\n    for (idx, &b) in bytes.iter().enumerate() {\n        if idx >= 10 { return Err(\"overflow\"); }\n        let low = (b & 0x7f) as u64;\n        if idx == 9 && low > 1 { return Err(\"u64 overflow\"); }\n        result |= low << shift;\n        if (b & 0x80) == 0 { return Ok((result, idx + 1)); }\n        shift += 7;\n    }\n    Err(\"truncated\")\n}\n",
            wrong_code: "pub fn encode_u64(v: u64) -> Vec<u8> { vec![v as u8] }\npub fn decode_u64(bytes: &[u8]) -> Result<(u64, usize), &'static str> { Ok((bytes[0] as u64, 1)) }\n",
            rationale: "Encodes multi-byte LEB128 cleanly and checks 64-bit overflow at the 10th byte.",
        },
        SysCodeTemplate {
            slug: "count-min-sketch",
            title: "Deterministic Count-Min Sketch Frequency Estimator",
            prompt: "Implement `CountMinSketch(width, depth)` in `src/solution.py` with `add(item, count=1)` and `estimate(item)` guaranteeing zero undercounting.",
            language: TaskLanguage::Python,
            starter_path: "src/solution.py",
            starter_code: "class CountMinSketch:\n    def __init__(self, width, depth):\n        self.width = width\n        self.depth = depth\n    def add(self, item, count=1):\n        pass\n    def estimate(self, item):\n        return 0\n",
            visible_path: "tests/test_visible.py",
            visible_code: "from src.solution import CountMinSketch\ncms = CountMinSketch(32, 4)\ncms.add('alpha', 5)\ncms.add('beta', 2)\nassert cms.estimate('alpha') >= 5\nassert cms.estimate('missing') >= 0\n",
            hidden_path: "tests/test_hidden.py",
            hidden_code: "from src.solution import CountMinSketch\ncms = CountMinSketch(64, 5)\ntruth = {'k1': 12, 'k2': 4, 'k3': 19}\nfor k, c in truth.items():\n    for _ in range(c): cms.add(k, 1)\nfor k, c in truth.items():\n    assert cms.estimate(k) >= c\nassert cms.estimate('absent_key') <= 2\n",
            oracle_code: "import hashlib\nclass CountMinSketch:\n    def __init__(self, width, depth):\n        if width <= 0 or depth <= 0:\n            raise ValueError('positive dims required')\n        self.width = width\n        self.depth = depth\n        self.rows = [[0] * width for _ in range(depth)]\n    def _idx(self, row, item):\n        h = hashlib.sha256(f'{row}:{item}'.encode('utf-8')).digest()\n        return int.from_bytes(h[:8], 'big') % self.width\n    def add(self, item, count=1):\n        if count < 0:\n            raise ValueError('non-negative count')\n        for r in range(self.depth):\n            self.rows[r][self._idx(r, item)] += count\n    def estimate(self, item):\n        return min(self.rows[r][self._idx(r, item)] for r in range(self.depth))\n",
            wrong_code: "class CountMinSketch:\n    def __init__(self, width, depth): self.c = 0\n    def add(self, item, count=1): self.c += count\n    def estimate(self, item): return 0\n",
            rationale: "Maintains per-row counters indexed by salted SHA-256 mod width and returns row minimum.",
        },
        SysCodeTemplate {
            slug: "rust-minute-mask",
            title: "Rust Wrap-Around Minute Bitmask Scheduler",
            prompt: "Implement `next_minute_offset(mask: u64, start_min: u8) -> Option<u8>` in `src/solution.rs` returning the smallest delta in `0..60` such that bit `(start_min + delta) % 60` is set in `mask` (considering bits `0..60`).",
            language: TaskLanguage::Rust,
            starter_path: "src/solution.rs",
            starter_code: "pub fn next_minute_offset(_mask: u64, _start_min: u8) -> Option<u8> { None }\n",
            visible_path: "tests/test_visible.rs",
            visible_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    let mask = (1u64 << 5) | (1u64 << 45);\n    assert_eq!(solution::next_minute_offset(mask, 40), Some(5));\n    assert_eq!(solution::next_minute_offset(mask, 50), Some(15));\n}\n",
            hidden_path: "tests/test_hidden.rs",
            hidden_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    assert_eq!(solution::next_minute_offset(0, 12), None);\n    assert_eq!(solution::next_minute_offset(1u64 << 63, 0), None);\n    assert_eq!(solution::next_minute_offset(1u64 << 10, 10), Some(0));\n    assert_eq!(solution::next_minute_offset(1u64 << 0, 59), Some(1));\n}\n",
            oracle_code: "pub fn next_minute_offset(mask: u64, start_min: u8) -> Option<u8> {\n    let valid = mask & ((1u64 << 60) - 1);\n    if valid == 0 { return None; }\n    let s = start_min % 60;\n    for delta in 0..60u8 {\n        let bit = (s + delta) % 60;\n        if ((valid >> bit) & 1) == 1 {\n            return Some(delta);\n        }\n    }\n    None\n}\n",
            wrong_code: "pub fn next_minute_offset(_mask: u64, _start_min: u8) -> Option<u8> { Some(0) }\n",
            rationale: "Masks upper bits >=60 and probes modular minute offsets starting from delta 0.",
        },
    ];

    let mut out = Vec::with_capacity(32);
    for cohort in 1..=4usize {
        for (idx, tpl) in tpls.iter().enumerate() {
            let task_id = format!(
                "code-sys-{:03}-{}",
                (cohort - 1) * tpls.len() + idx + 1,
                tpl.slug
            );
            out.push(assemble_sys_code(task_id, tpl, cohort));
        }
    }
    out
}
