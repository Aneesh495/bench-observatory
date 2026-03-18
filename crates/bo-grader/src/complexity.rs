use bo_domain::{RepoFile, TaskLanguage};
use serde::{Deserialize, Serialize};

/// Static code quality & structural complexity metrics computed over candidate files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodeComplexityReport {
    pub non_empty_lines: usize,
    pub branch_points: usize,
    pub cyclomatic_complexity: usize,
    pub max_nesting_depth: usize,
    pub comment_ratio: f64,
    pub quality_score: f64,
}

/// Computes deterministic structural complexity and style metrics across `files`.
pub fn analyze_code_complexity(files: &[RepoFile], language: TaskLanguage) -> CodeComplexityReport {
    if files.is_empty() {
        return CodeComplexityReport {
            non_empty_lines: 0,
            branch_points: 0,
            cyclomatic_complexity: 1,
            max_nesting_depth: 0,
            comment_ratio: 0.0,
            quality_score: 0.0,
        };
    }

    let mut non_empty = 0usize;
    let mut comment_lines = 0usize;
    let mut branch_points = 0usize;
    let mut max_depth = 0usize;

    let branch_keywords: &[&str] = match language {
        TaskLanguage::Python => &["if ", "elif ", "for ", "while ", "except ", " and ", " or "],
        TaskLanguage::NodeJs | TaskLanguage::Rust => &[
            "if ", "else if ", "for ", "while ", "switch ", "match ", " && ", " || ", "? ",
        ],
        TaskLanguage::Bash => &["if ", "elif ", "for ", "while ", "case ", " && ", " || "],
        _ => &["if "],
    };

    for f in files {
        let mut cur_brace_depth = 0usize;
        for line in f.content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            non_empty += 1;
            let is_comment = match language {
                TaskLanguage::Python | TaskLanguage::Bash => trimmed.starts_with('#'),
                TaskLanguage::NodeJs | TaskLanguage::Rust => {
                    trimmed.starts_with("//") || trimmed.starts_with("/*")
                }
                _ => false,
            };
            if is_comment {
                comment_lines += 1;
                continue;
            }
            for kw in branch_keywords {
                if line.contains(kw) {
                    branch_points += 1;
                }
            }
            if language == TaskLanguage::Python {
                let indent_spaces = line.chars().take_while(|c| *c == ' ').count();
                let depth = indent_spaces / 4;
                if depth > max_depth {
                    max_depth = depth;
                }
            } else {
                for ch in trimmed.chars() {
                    if ch == '{' {
                        cur_brace_depth += 1;
                        if cur_brace_depth > max_depth {
                            max_depth = cur_brace_depth;
                        }
                    } else if ch == '}' {
                        cur_brace_depth = cur_brace_depth.saturating_sub(1);
                    }
                }
            }
        }
    }

    let cyclomatic = 1 + branch_points;
    let comment_ratio = if non_empty == 0 {
        0.0
    } else {
        comment_lines as f64 / non_empty as f64
    };
    let complexity_penalty = ((cyclomatic.saturating_sub(12)) as f64 * 0.025).min(0.40);
    let nesting_penalty = ((max_depth.saturating_sub(4)) as f64 * 0.05).min(0.25);
    let quality_score = (1.0 - complexity_penalty - nesting_penalty).clamp(0.25, 1.0);

    CodeComplexityReport {
        non_empty_lines: non_empty,
        branch_points,
        cyclomatic_complexity: cyclomatic,
        max_nesting_depth: max_depth,
        comment_ratio,
        quality_score,
    }
}
