use bo_domain::TaskLanguage;
use serde::{Deserialize, Serialize};

/// Category of source-level mutation operator applied to oracle or candidate files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MutationOperator {
    RelationalBoundaryFlip,
    ArithmeticSignInvert,
    BooleanNegate,
    ReturnEarlyConstant,
    LoopBoundOffByOne,
}

/// Generated mutant artifact paired with line number and operator provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedMutant {
    pub mutant_id: String,
    pub operator: MutationOperator,
    pub line_number: usize,
    pub original_line: String,
    pub mutated_line: String,
    pub mutated_source: String,
    pub likely_equivalent: bool,
}

fn is_comment_or_blank(line: &str, lang: TaskLanguage) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return true;
    }
    match lang {
        TaskLanguage::Python | TaskLanguage::Bash => t.starts_with('#'),
        TaskLanguage::NodeJs | TaskLanguage::Rust => {
            t.starts_with("//") || t.starts_with("/*") || t.starts_with('*')
        }
        _ => true,
    }
}

/// Generates systematic, language-aware single-site mutants while filtering comments,
/// imports, and trivially equivalent logging lines so mutation scores remain discriminative.
pub fn generate_language_mutants(
    source: &str,
    language: TaskLanguage,
    max_mutants: usize,
) -> Vec<GeneratedMutant> {
    let lines: Vec<&str> = source.lines().collect();
    let mut out = Vec::new();
    let replacements: &[(&str, &str, MutationOperator)] = &[
        ("<=", "<", MutationOperator::RelationalBoundaryFlip),
        (">=", ">", MutationOperator::RelationalBoundaryFlip),
        ("==", "!=", MutationOperator::BooleanNegate),
        ("!=", "==", MutationOperator::BooleanNegate),
        ("True", "False", MutationOperator::BooleanNegate),
        ("False", "True", MutationOperator::BooleanNegate),
        ("true", "false", MutationOperator::BooleanNegate),
        ("false", "true", MutationOperator::BooleanNegate),
        (" + ", " - ", MutationOperator::ArithmeticSignInvert),
        (" - ", " + ", MutationOperator::ArithmeticSignInvert),
        (
            "return ",
            "return None # ",
            MutationOperator::ReturnEarlyConstant,
        ),
    ];

    for (idx, line) in lines.iter().enumerate() {
        if out.len() >= max_mutants {
            break;
        }
        if is_comment_or_blank(line, language) {
            continue;
        }
        let trimmed = line.trim();
        if trimmed.starts_with("import ")
            || trimmed.starts_with("from ")
            || trimmed.starts_with("use ")
            || trimmed.starts_with("const {")
        {
            continue;
        }

        for &(needle, repl, op) in replacements {
            if out.len() >= max_mutants {
                break;
            }
            if op == MutationOperator::ReturnEarlyConstant && language != TaskLanguage::Python {
                continue;
            }
            if !line.contains(needle) {
                continue;
            }
            // Avoid generating duplicate mutant by mutating inside assertions or strings blindly.
            if trimmed.starts_with("assert")
                || trimmed.starts_with("print")
                || trimmed.starts_with("console.log")
            {
                continue;
            }
            let mutated_line = line.replacen(needle, repl, 1);
            if mutated_line == *line {
                continue;
            }
            let mut copy: Vec<String> = lines.iter().map(|s| (*s).to_string()).collect();
            copy[idx] = mutated_line.clone();
            let likely_equivalent = trimmed.contains("range(0,") && needle == " + ";
            out.push(GeneratedMutant {
                mutant_id: format!("mut-L{}-{}", idx + 1, out.len() + 1),
                operator: op,
                line_number: idx + 1,
                original_line: (*line).to_string(),
                mutated_line,
                mutated_source: copy.join("\n") + "\n",
                likely_equivalent,
            });
        }
    }
    out
}

/// Computes effective mutation kill rate after discounting flagged equivalent mutants.
pub fn adjusted_mutation_kill_rate(killed: usize, total: usize, equivalent: usize) -> f64 {
    let denom = total.saturating_sub(equivalent);
    if denom == 0 {
        1.0
    } else {
        (killed.min(denom) as f64) / (denom as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_distinct_mutants_skipping_imports_and_comments() {
        let src = "# header comment\nimport heapq\ndef check(x):\n    if x <= 10:\n        return True\n    return x + 1\n";
        let muts = generate_language_mutants(src, TaskLanguage::Python, 12);
        assert!(muts.len() >= 4);
        assert!(muts.iter().all(|m| m.line_number >= 4));
        assert!(
            muts.iter()
                .any(|m| m.operator == MutationOperator::RelationalBoundaryFlip)
        );
    }

    #[test]
    fn adjusted_mutation_rate_excludes_equivalent_mutants() {
        let rate = adjusted_mutation_kill_rate(8, 10, 2);
        assert!((rate - 1.0).abs() < 1e-9);
    }
}
