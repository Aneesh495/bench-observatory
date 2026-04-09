use bo_domain::{RepoFile, TaskLanguage};
use serde::{Deserialize, Serialize};

/// Extracted symbol signature from candidate or starter source files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedSymbol {
    pub kind: String,
    pub name: String,
    pub arity: usize,
    pub line_number: usize,
}

/// Structural contract check comparing candidate symbol signatures against starter/oracle files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolContractReport {
    pub contract_satisfied: bool,
    pub expected_symbols: Vec<ExtractedSymbol>,
    pub missing_symbols: Vec<String>,
    pub arity_mismatches: Vec<String>,
}

/// Extracts top-level functions and classes from Python, Node.js, or Rust source code.
pub fn extract_symbols(source: &str, language: TaskLanguage) -> Vec<ExtractedSymbol> {
    let mut out = Vec::new();
    for (idx, line) in source.lines().enumerate() {
        let ln = idx + 1;
        let trimmed = line.trim();
        match language {
            TaskLanguage::Python => {
                if let Some(rest) = trimmed.strip_prefix("def ")
                    && !line.starts_with(' ')
                    && !line.starts_with('\t')
                    && let Some((name, params_part)) = rest.split_once('(')
                {
                    let params = params_part.split(')').next().unwrap_or("");
                    out.push(ExtractedSymbol {
                        kind: "function".to_string(),
                        name: name.trim().to_string(),
                        arity: count_params(params, false),
                        line_number: ln,
                    });
                } else if let Some(rest) = trimmed.strip_prefix("class ")
                    && !line.starts_with(' ')
                {
                    let name = rest
                        .split(['(', ':'])
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if !name.is_empty() {
                        out.push(ExtractedSymbol {
                            kind: "class".to_string(),
                            name,
                            arity: 0,
                            line_number: ln,
                        });
                    }
                }
            }
            TaskLanguage::NodeJs => {
                if let Some(rest) = trimmed.strip_prefix("function ")
                    && let Some((name, params_part)) = rest.split_once('(')
                {
                    let params = params_part.split(')').next().unwrap_or("");
                    out.push(ExtractedSymbol {
                        kind: "function".to_string(),
                        name: name.trim().to_string(),
                        arity: count_params(params, false),
                        line_number: ln,
                    });
                } else if let Some(rest) = trimmed.strip_prefix("class ") {
                    let name = rest
                        .split([' ', '{'])
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if !name.is_empty() {
                        out.push(ExtractedSymbol {
                            kind: "class".to_string(),
                            name,
                            arity: 0,
                            line_number: ln,
                        });
                    }
                }
            }
            TaskLanguage::Rust => {
                if let Some(rest) = trimmed.strip_prefix("pub fn ")
                    && let Some((name, params_part)) = rest.split_once('(')
                {
                    let clean_name = name.split('<').next().unwrap_or(name).trim().to_string();
                    let params = params_part.split(')').next().unwrap_or("");
                    out.push(ExtractedSymbol {
                        kind: "pub_fn".to_string(),
                        name: clean_name,
                        arity: count_params(params, true),
                        line_number: ln,
                    });
                } else if let Some(rest) = trimmed.strip_prefix("pub struct ") {
                    let name = rest
                        .split(['<', ' ', '{', '('])
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if !name.is_empty() {
                        out.push(ExtractedSymbol {
                            kind: "pub_struct".to_string(),
                            name,
                            arity: 0,
                            line_number: ln,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn count_params(params: &str, skip_rust_self: bool) -> usize {
    let items: Vec<&str> = params
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if skip_rust_self {
        items
            .into_iter()
            .filter(|p| {
                !p.starts_with("self") && !p.starts_with("&self") && !p.starts_with("&mut self")
            })
            .count()
    } else {
        items.len()
    }
}

/// Checks whether candidate files preserve all top-level symbols defined in starter files.
pub fn verify_symbol_contract(
    starter_files: &[RepoFile],
    candidate_files: &[RepoFile],
    language: TaskLanguage,
) -> SymbolContractReport {
    let expected: Vec<ExtractedSymbol> = starter_files
        .iter()
        .flat_map(|f| extract_symbols(&f.content, language))
        .collect();
    let actual: Vec<ExtractedSymbol> = candidate_files
        .iter()
        .flat_map(|f| extract_symbols(&f.content, language))
        .collect();

    let mut missing = Vec::new();
    let mut arity_mismatches = Vec::new();

    for exp in &expected {
        if let Some(found) = actual
            .iter()
            .find(|a| a.kind == exp.kind && a.name == exp.name)
        {
            if exp.kind != "class" && exp.kind != "pub_struct" && found.arity < exp.arity {
                arity_mismatches.push(format!(
                    "{} '{}' expected at least {} args, got {}",
                    exp.kind, exp.name, exp.arity, found.arity
                ));
            }
        } else {
            missing.push(format!("{} '{}'", exp.kind, exp.name));
        }
    }

    let contract_satisfied = missing.is_empty() && arity_mismatches.is_empty();
    SymbolContractReport {
        contract_satisfied,
        expected_symbols: expected,
        missing_symbols: missing,
        arity_mismatches,
    }
}
