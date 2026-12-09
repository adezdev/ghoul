//! Commit message validation for the `commit-msg` hook.

const TYPES: [&str; 11] = [
    "feat", "fix", "perf", "refactor", "docs", "test", "build", "ci", "chore", "style", "revert",
];

const SCOPES: [&str; 13] = [
    "core", "deploy", "platform", "activity", "presence", "cli", "desktop", "ui", "xtask", "deps",
    "repo", "docs", "release",
];

const FORBIDDEN: [&str; 11] = [
    "co-authored-by",
    "signed-off-by",
    "generated with",
    "claude",
    "codex",
    "chatgpt",
    "openai",
    "anthropic",
    "copilot",
    "ai assistant",
    "language model",
];

const SUBJECT_LIMIT: usize = 72;

/// Checks a commit message against the project convention.
///
/// Returns a description of the first problem found.
pub(crate) fn validate(raw: &str) -> Result<(), String> {
    let message: String = raw
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    let message = message.trim_end();
    if message.is_empty() {
        return Err("message is empty".to_string());
    }

    let lower = message.to_lowercase();
    for phrase in FORBIDDEN {
        if lower.contains(phrase) {
            return Err(format!("message contains the forbidden text `{phrase}`"));
        }
    }

    let mut lines = message.lines();
    let subject = lines.next().unwrap_or_default();
    check_header(subject)?;

    let body: Vec<&str> = lines.collect();
    if body.iter().any(|line| !line.trim().is_empty())
        && !body.first().is_some_and(|l| l.is_empty())
    {
        return Err("add a blank line between the subject and the body".to_string());
    }

    let body_text = body.join("\n");
    if let Some(problem) = trailer_problem(&body_text) {
        return Err(problem);
    }
    Ok(())
}

fn check_header(subject: &str) -> Result<(), String> {
    if subject.chars().count() > SUBJECT_LIMIT {
        return Err(format!(
            "subject is {} characters; the limit is {SUBJECT_LIMIT}",
            subject.chars().count()
        ));
    }
    if subject.starts_with("WIP") {
        return Err("work in progress commits are not allowed".to_string());
    }
    let (header, summary) = subject
        .split_once(": ")
        .ok_or("header must look like `type(scope): subject`")?;

    let (prefix, _) = match header.strip_suffix('!') {
        Some(prefix) => (prefix, true),
        None => (header, false),
    };

    let (kind, scope) = match prefix.split_once('(') {
        Some((kind, rest)) => {
            let scope = rest
                .strip_suffix(')')
                .ok_or("scope must be closed with `)`")?;
            (kind, Some(scope))
        }
        None => (prefix, None),
    };

    if !TYPES.contains(&kind) {
        return Err(format!("`{kind}` is not an allowed type"));
    }
    match scope {
        Some(scope) if SCOPES.contains(&scope) => {}
        Some(scope) => return Err(format!("`{scope}` is not an allowed scope")),
        None => return Err("add a scope, for example `feat(core)`".to_string()),
    }

    if summary.is_empty() {
        return Err("subject is empty after the colon".to_string());
    }
    let first = summary.chars().next().unwrap_or_default();
    if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
        return Err("subject must start with a lowercase letter or a digit".to_string());
    }
    if summary.ends_with('.') {
        return Err("subject must not end with a period".to_string());
    }
    Ok(())
}

fn trailer_problem(body: &str) -> Option<String> {
    let last = body.rsplit("\n\n").next()?;
    let lines: Vec<&str> = last
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    if lines.is_empty() {
        return None;
    }
    let trailer_block = lines
        .iter()
        .all(|line| is_trailer_line(line) || line.starts_with(' ') || line.starts_with('\t'));
    if !trailer_block {
        return None;
    }
    for line in lines {
        if let Some((name, _)) = line.split_once(": ") {
            if name != "BREAKING CHANGE" && name != "Refs" {
                return Some(format!(
                    "trailer `{name}` is not allowed; only BREAKING CHANGE and Refs are"
                ));
            }
        }
    }
    None
}

fn is_trailer_line(line: &str) -> bool {
    let Some((name, _)) = line.split_once(": ") else {
        return false;
    };
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == ' ')
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn accepts_a_feature_commit() {
        assert!(validate("feat(core): add channel type\n").is_ok());
    }

    #[test]
    fn accepts_a_breaking_change_with_footer() {
        let message =
            "refactor(core)!: rename settings fields\n\nBREAKING CHANGE: old keys are migrated\n";
        assert!(validate(message).is_ok());
    }

    #[test]
    fn accepts_a_release_commit() {
        assert!(validate("chore(release): v0.1.0").is_ok());
    }

    #[test]
    fn rejects_an_unknown_type() {
        assert!(validate("feature(core): add channel type").is_err());
    }

    #[test]
    fn rejects_an_unknown_scope() {
        assert!(validate("feat(back): add channel type").is_err());
    }

    #[test]
    fn rejects_a_missing_scope() {
        assert!(validate("feat: add channel type").is_err());
    }

    #[test]
    fn rejects_an_uppercase_subject() {
        assert!(validate("feat(core): Add channel type").is_err());
    }

    #[test]
    fn rejects_a_trailing_period() {
        assert!(validate("fix(deploy): retry downloads.").is_err());
    }

    #[test]
    fn rejects_a_long_subject() {
        let message = format!("feat(core): {}", "a".repeat(70));
        assert!(validate(&message).is_err());
    }

    #[test]
    fn rejects_an_attribution_trailer() {
        let message = "feat(core): add channel type\n\nCo-authored-by: someone\n";
        assert!(validate(message).is_err());
    }

    #[test]
    fn rejects_an_unknown_trailer() {
        let message = "feat(core): add channel type\n\nReviewed-by: someone\n";
        assert!(validate(message).is_err());
    }

    #[test]
    fn rejects_missing_blank_line() {
        assert!(validate("feat(core): add channel type\nbody line").is_err());
    }

    #[test]
    fn ignores_comment_lines() {
        let message = "# comment\nfeat(core): add channel type\n";
        assert!(validate(message).is_ok());
    }
}
