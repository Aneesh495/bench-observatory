use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

struct MultiLangTemplate {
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

fn build_multilang_bundle(
    task_id: String,
    split: TaskSplit,
    tpl: &MultiLangTemplate,
    cohort: usize,
) -> TaskBundle {
    let header = match tpl.language {
        TaskLanguage::Rust => format!("// task={task_id} cohort={cohort}\n"),
        TaskLanguage::Bash => format!("# task={task_id} cohort={cohort}\n"),
        _ => String::new(),
    };
    let hidden_footer = match tpl.language {
        TaskLanguage::Rust => format!("\n// hidden-id={task_id}\n"),
        TaskLanguage::Bash => format!("\n# hidden-id={task_id}\n"),
        _ => String::new(),
    };
    let mut bundle = TaskBundle {
        schema_version: "bo.task.v1".to_string(),
        task_id: task_id.clone(),
        domain: TaskDomain::CodeCreation,
        language: tpl.language,
        split,
        grader_revision: "multilang-grader-v1.1".to_string(),
        pass_definition: PassDefinition::AllHiddenTestsPass,
        resource_policy: ResourcePolicy {
            wall_timeout_ms: 20_000,
            ..ResourcePolicy::default()
        },
        displayed_input: DisplayedInput {
            title: format!("{} [{}]", tpl.title, task_id),
            prompt: format!(
                "{}\n\nCohort #{cohort}: adhere strictly to edge cases and memory safety.",
                tpl.prompt
            ),
            starter_files: vec![RepoFile {
                path: tpl.starter_path.to_string(),
                content: format!("{header}{}", tpl.starter_code),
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
                content: format!("{}{hidden_footer}", tpl.hidden_code),
                read_only: true,
            }],
            test_command: vec![tpl.hidden_path.to_string()],
            expected_json: None,
            required_fact_tokens: vec![],
            required_citations: vec![],
            forbidden_output_patterns: vec!["std::process::Command".to_string()],
            snapshot_expected_stdout: None,
            mutation_targets: vec![tpl.starter_path.to_string()],
            adversarial_cases: vec![AdversarialCase {
                case_id: format!("{}-wrong", tpl.slug),
                kind: "known_wrong".to_string(),
                description: "Incomplete stub failing hidden assertions".to_string(),
                candidate_payload: tpl.wrong_code.to_string(),
            }],
        },
        oracle_spec: OracleSpec {
            solution_files: vec![RepoFile {
                path: tpl.starter_path.to_string(),
                content: format!("{header}{}", tpl.oracle_code),
                read_only: false,
            }],
            unified_patch: None,
            text_response: None,
            rationale: tpl.rationale.to_string(),
        },
        provenance: TaskProvenance {
            author: "bench-observatory-core".to_string(),
            license: "MIT".to_string(),
            created_utc: "2026-05-21T00:00:00Z".to_string(),
            source_kind: "synthetic_multilang".to_string(),
            rights_cleared: true,
            paired_group_id: Some(format!("grp-ml-{}", tpl.slug)),
            restrictions: vec![],
        },
        tags: vec![
            tpl.language.as_str().to_string(),
            tpl.slug.to_string(),
        ],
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

/// Generates 24 rights-cleared Rust and POSIX shell tasks (2 dev, 22 held_out)
/// compiled and executed natively inside the isolated sandbox.
pub fn generate_rust_and_bash_tasks() -> Vec<TaskBundle> {
    let dev_tpls = vec![
        MultiLangTemplate {
            slug: "rs-dev-ringbuf",
            title: "Rust Fixed-Capacity Ring Buffer",
            prompt: "Implement `RingBuf<T>` in `src/solution.rs` with `push` overwriting oldest when full and `to_vec` returning items oldest-to-newest.",
            language: TaskLanguage::Rust,
            starter_path: "src/solution.rs",
            starter_code: "pub struct RingBuf<T> { cap: usize, data: std::collections::VecDeque<T> }\nimpl<T: Clone> RingBuf<T> {\n    pub fn new(cap: usize) -> Self { Self { cap, data: std::collections::VecDeque::new() } }\n    pub fn push(&mut self, _v: T) { unimplemented!() }\n    pub fn to_vec(&self) -> Vec<T> { unimplemented!() }\n}\n",
            visible_path: "tests/test_visible.rs",
            visible_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    let mut r = solution::RingBuf::new(2);\n    r.push(1); r.push(2); r.push(3);\n    assert_eq!(r.to_vec(), vec![2, 3]);\n}\n",
            hidden_path: "tests/test_hidden.rs",
            hidden_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    let mut r = solution::RingBuf::new(3);\n    r.push(10); r.push(20); r.push(30); r.push(40);\n    assert_eq!(r.to_vec(), vec![20, 30, 40]);\n    let mut z = solution::RingBuf::new(0);\n    z.push(99);\n    assert!(z.to_vec().is_empty());\n}\n",
            oracle_code: "pub struct RingBuf<T> { cap: usize, data: std::collections::VecDeque<T> }\nimpl<T: Clone> RingBuf<T> {\n    pub fn new(cap: usize) -> Self { Self { cap, data: std::collections::VecDeque::new() } }\n    pub fn push(&mut self, v: T) {\n        if self.cap == 0 { return; }\n        if self.data.len() == self.cap { self.data.pop_front(); }\n        self.data.push_back(v);\n    }\n    pub fn to_vec(&self) -> Vec<T> { self.data.iter().cloned().collect() }\n}\n",
            wrong_code: "pub struct RingBuf<T> { cap: usize, data: std::collections::VecDeque<T> }\nimpl<T: Clone> RingBuf<T> {\n    pub fn new(cap: usize) -> Self { Self { cap, data: std::collections::VecDeque::new() } }\n    pub fn push(&mut self, v: T) { self.data.push_back(v); }\n    pub fn to_vec(&self) -> Vec<T> { self.data.iter().cloned().collect() }\n}\n",
            rationale: "Pops front before push_back at capacity and handles cap==0.",
        },
        MultiLangTemplate {
            slug: "sh-dev-logcount",
            title: "POSIX Shell Error Status Counter",
            prompt: "Write `src/solution.sh` defining `count_errors <file>` which prints the count of lines containing `status=500` in `<file>`.",
            language: TaskLanguage::Bash,
            starter_path: "src/solution.sh",
            starter_code: "#!/bin/sh\ncount_errors() {\n  echo 0\n}\n",
            visible_path: "tests/test_visible.sh",
            visible_code: "#!/bin/sh\nset -e\n. ./src/solution.sh\nprintf 'status=200\\nstatus=500\\n' > sample.log\n[ \"$(count_errors sample.log)\" = \"1\" ]\n",
            hidden_path: "tests/test_hidden.sh",
            hidden_code: "#!/bin/sh\nset -e\n. ./src/solution.sh\nprintf 'status=500\\nstatus=404\\nstatus=500\\n' > h.log\n[ \"$(count_errors h.log)\" = \"2\" ]\n: > empty.log\n[ \"$(count_errors empty.log)\" = \"0\" ]\n",
            oracle_code: "#!/bin/sh\ncount_errors() {\n  grep -c 'status=500' \"$1\" || true\n}\n",
            wrong_code: "#!/bin/sh\ncount_errors() { echo 1; }\n",
            rationale: "Uses grep -c with '|| true' so zero matches returns 0 without failing set -e.",
        },
    ];

    let held_tpls = vec![
        MultiLangTemplate {
            slug: "rs-leb128",
            title: "Rust Unsigned LEB128 Varint Codec",
            prompt: "Implement `encode_u64(v)` and `decode_u64(bytes)` in `src/solution.rs` returning `Result<(u64, usize), &'static str>` and rejecting truncated inputs.",
            language: TaskLanguage::Rust,
            starter_path: "src/solution.rs",
            starter_code: "pub fn encode_u64(_v: u64) -> Vec<u8> { unimplemented!() }\npub fn decode_u64(_b: &[u8]) -> Result<(u64, usize), &'static str> { unimplemented!() }\n",
            visible_path: "tests/test_visible.rs",
            visible_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    let enc = solution::encode_u64(624485);\n    assert_eq!(enc, vec![0xE5, 0x8E, 0x26]);\n    assert_eq!(solution::decode_u64(&enc).unwrap(), (624485, 3));\n}\n",
            hidden_path: "tests/test_hidden.rs",
            hidden_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    for v in [0u64, 1, 127, 128, 16384, u64::MAX] {\n        let enc = solution::encode_u64(v);\n        assert_eq!(solution::decode_u64(&enc).unwrap(), (v, enc.len()));\n    }\n    assert!(solution::decode_u64(&[0x80]).is_err());\n    assert!(solution::decode_u64(&[]).is_err());\n}\n",
            oracle_code: "pub fn encode_u64(mut v: u64) -> Vec<u8> {\n    let mut out = Vec::new();\n    loop {\n        let mut b = (v & 0x7f) as u8;\n        v >>= 7;\n        if v != 0 { b |= 0x80; }\n        out.push(b);\n        if v == 0 { break; }\n    }\n    out\n}\npub fn decode_u64(bytes: &[u8]) -> Result<(u64, usize), &'static str> {\n    let mut val = 0u64;\n    let mut shift = 0u32;\n    for (idx, &b) in bytes.iter().enumerate() {\n        if shift >= 64 { return Err(\"overflow\"); }\n        val |= ((b & 0x7f) as u64) << shift;\n        if (b & 0x80) == 0 { return Ok((val, idx + 1)); }\n        shift += 7;\n    }\n    Err(\"truncated\")\n}\n",
            wrong_code: "pub fn encode_u64(v: u64) -> Vec<u8> { vec![v as u8] }\npub fn decode_u64(b: &[u8]) -> Result<(u64, usize), &'static str> { Ok((b[0] as u64, 1)) }\n",
            rationale: "7-bit little-endian continuation framing with truncation and shift overflow checks.",
        },
        MultiLangTemplate {
            slug: "rs-fnv1a",
            title: "Rust Deterministic 64-bit FNV-1a Hash",
            prompt: "Implement `fnv1a_64(bytes)` in `src/solution.rs` using offset basis `0xcbf29ce484222325` and prime `0x100000001b3`.",
            language: TaskLanguage::Rust,
            starter_path: "src/solution.rs",
            starter_code: "pub fn fnv1a_64(_bytes: &[u8]) -> u64 { unimplemented!() }\n",
            visible_path: "tests/test_visible.rs",
            visible_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    assert_eq!(solution::fnv1a_64(b\"\"), 0xcbf29ce484222325);\n}\n",
            hidden_path: "tests/test_hidden.rs",
            hidden_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    assert_eq!(solution::fnv1a_64(b\"foobar\"), 0x85944171f73967e8);\n    assert_ne!(solution::fnv1a_64(b\"a\"), solution::fnv1a_64(b\"b\"));\n}\n",
            oracle_code: "pub fn fnv1a_64(bytes: &[u8]) -> u64 {\n    let mut h: u64 = 0xcbf29ce484222325;\n    for &b in bytes {\n        h ^= b as u64;\n        h = h.wrapping_mul(0x100000001b3);\n    }\n    h\n}\n",
            wrong_code: "pub fn fnv1a_64(_bytes: &[u8]) -> u64 { 0 }\n",
            rationale: "Exact wrapping arithmetic over FNV-1a 64-bit constants.",
        },
        MultiLangTemplate {
            slug: "rs-rle-bytes",
            title: "Rust Byte-Slice Run-Length Compressor",
            prompt: "Implement `compress_rle(input)` and `decompress_rle(encoded)` in `src/solution.rs` splitting runs longer than 255 across `(count, byte)` pairs.",
            language: TaskLanguage::Rust,
            starter_path: "src/solution.rs",
            starter_code: "pub fn compress_rle(_input: &[u8]) -> Vec<u8> { unimplemented!() }\npub fn decompress_rle(_enc: &[u8]) -> Result<Vec<u8>, &'static str> { unimplemented!() }\n",
            visible_path: "tests/test_visible.rs",
            visible_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    let c = solution::compress_rle(b\"aaabb\");\n    assert_eq!(c, vec![3, b'a', 2, b'b']);\n    assert_eq!(solution::decompress_rle(&c).unwrap(), b\"aaabb\");\n}\n",
            hidden_path: "tests/test_hidden.rs",
            hidden_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    let long = vec![b'x'; 300];\n    let enc = solution::compress_rle(&long);\n    assert_eq!(solution::decompress_rle(&enc).unwrap(), long);\n    assert!(solution::decompress_rle(&[3]).is_err());\n    assert!(solution::decompress_rle(&[]).unwrap().is_empty());\n}\n",
            oracle_code: "pub fn compress_rle(input: &[u8]) -> Vec<u8> {\n    let mut out = Vec::new();\n    let mut i = 0;\n    while i < input.len() {\n        let b = input[i];\n        let mut run = 1usize;\n        while i + run < input.len() && input[i + run] == b && run < 255 { run += 1; }\n        out.push(run as u8);\n        out.push(b);\n        i += run;\n    }\n    out\n}\npub fn decompress_rle(enc: &[u8]) -> Result<Vec<u8>, &'static str> {\n    if enc.len() % 2 != 0 { return Err(\"odd length\"); }\n    let mut out = Vec::new();\n    for pair in enc.chunks_exact(2) {\n        if pair[0] == 0 { return Err(\"zero run\"); }\n        for _ in 0..pair[0] { out.push(pair[1]); }\n    }\n    Ok(out)\n}\n",
            wrong_code: "pub fn compress_rle(i: &[u8]) -> Vec<u8> { i.to_vec() }\npub fn decompress_rle(e: &[u8]) -> Result<Vec<u8>, &'static str> { Ok(e.to_vec()) }\n",
            rationale: "Chunks runs at 255 so u8 counts never wrap.",
        },
        MultiLangTemplate {
            slug: "rs-utf8-count",
            title: "Rust UTF-8 Scalar & ASCII Counter",
            prompt: "Implement `count_codepoints(bytes)` returning `Result<(usize, usize), usize>` as `(total_chars, ascii_chars)` or `Err(bad_byte_offset)`.",
            language: TaskLanguage::Rust,
            starter_path: "src/solution.rs",
            starter_code: "pub fn count_codepoints(_b: &[u8]) -> Result<(usize, usize), usize> { unimplemented!() }\n",
            visible_path: "tests/test_visible.rs",
            visible_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    assert_eq!(solution::count_codepoints(\"hi\".as_bytes()), Ok((2, 2)));\n}\n",
            hidden_path: "tests/test_hidden.rs",
            hidden_code: "#[path = \"../src/solution.rs\"] mod solution;\nfn main() {\n    assert_eq!(solution::count_codepoints(\"aβ\".as_bytes()), Ok((2, 1)));\n    assert_eq!(solution::count_codepoints(&[b'a', 0xff, b'b']), Err(1));\n}\n",
            oracle_code: "pub fn count_codepoints(bytes: &[u8]) -> Result<(usize, usize), usize> {\n    match std::str::from_utf8(bytes) {\n        Ok(s) => {\n            let total = s.chars().count();\n            let ascii = s.chars().filter(|c| c.is_ascii()).count();\n            Ok((total, ascii))\n        }\n        Err(e) => Err(e.valid_up_to()),\n    }\n}\n",
            wrong_code: "pub fn count_codepoints(b: &[u8]) -> Result<(usize, usize), usize> { Ok((b.len(), b.len())) }\n",
            rationale: "Uses std::str::from_utf8 error valid_up_to offset.",
        },
        MultiLangTemplate {
            slug: "sh-kv-sum",
            title: "POSIX Shell Keyed Metric Sum",
            prompt: "Write `src/solution.sh` defining `sum_metric <file> <key>` summing numeric second fields for matching first-column `<key>` lines.",
            language: TaskLanguage::Bash,
            starter_path: "src/solution.sh",
            starter_code: "#!/bin/sh\nsum_metric() { echo 0; }\n",
            visible_path: "tests/test_visible.sh",
            visible_code: "#!/bin/sh\nset -e\n. ./src/solution.sh\nprintf 'hits 10\\nerr 2\\nhits 5\\n' > m.txt\n[ \"$(sum_metric m.txt hits)\" = \"15\" ]\n",
            hidden_path: "tests/test_hidden.sh",
            hidden_code: "#!/bin/sh\nset -e\n. ./src/solution.sh\nprintf 'lat 30\\nhits 7\\nlat 12\\n' > m2.txt\n[ \"$(sum_metric m2.txt lat)\" = \"42\" ]\n[ \"$(sum_metric m2.txt missing)\" = \"0\" ]\n",
            oracle_code: "#!/bin/sh\nsum_metric() {\n  awk -v k=\"$2\" 'BEGIN{s=0} $1==k {s+=$2} END{print s}' \"$1\"\n}\n",
            wrong_code: "#!/bin/sh\nsum_metric() { wc -l < \"$1\"; }\n",
            rationale: "AWK exact field-1 match initialized to 0 handles empty or absent keys.",
        },
        MultiLangTemplate {
            slug: "sh-unique-sorted",
            title: "POSIX Shell Case-Preserving Unique Sorter",
            prompt: "Write `src/solution.sh` defining `unique_sorted <file>` outputting unique non-empty lines sorted in C locale.",
            language: TaskLanguage::Bash,
            starter_path: "src/solution.sh",
            starter_code: "#!/bin/sh\nunique_sorted() { cat \"$1\"; }\n",
            visible_path: "tests/test_visible.sh",
            visible_code: "#!/bin/sh\nset -e\n. ./src/solution.sh\nprintf 'b\\na\\nb\\n\\n' > u.txt\n[ \"$(unique_sorted u.txt | tr '\\n' ',')\" = \"a,b,\" ]\n",
            hidden_path: "tests/test_hidden.sh",
            hidden_code: "#!/bin/sh\nset -e\n. ./src/solution.sh\nprintf 'z\\na\\n\\nm\\na\\nz\\n' > u2.txt\n[ \"$(unique_sorted u2.txt | tr '\\n' ',')\" = \"a,m,z,\" ]\n",
            oracle_code: "#!/bin/sh\nunique_sorted() {\n  LC_ALL=C grep -v '^$' \"$1\" | LC_ALL=C sort -u\n}\n",
            wrong_code: "#!/bin/sh\nunique_sorted() { sort \"$1\"; }\n",
            rationale: "Filters blank lines prior to LC_ALL=C sort -u.",
        },
    ];

    let mut out = Vec::with_capacity(24);
    for (idx, tpl) in dev_tpls.iter().enumerate() {
        out.push(build_multilang_bundle(
            format!("ml-dev-{:03}-{}", idx + 1, tpl.slug),
            TaskSplit::Dev,
            tpl,
            idx + 1,
        ));
    }
    for i in 0..22usize {
        let tpl = &held_tpls[i % held_tpls.len()];
        let cohort = i / held_tpls.len() + 1;
        out.push(build_multilang_bundle(
            format!("ml-held-{:03}-{}", i + 1, tpl.slug),
            TaskSplit::HeldOut,
            tpl,
            cohort + 10 + i,
        ));
    }
    out
}
