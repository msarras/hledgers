//! The check command (Hledger.Cli.Commands.Check): run checks on the
//! journal. The basic checks (parseable, autobalanced, assertions) run
//! whenever a journal is read.

use crate::cli::args::Mode;
use crate::cli::opts::CliOpts;
use crate::model::Journal;
use crate::read::asserts::journal_check_assert_rules;
use crate::read::checks;
use crate::read::journal::parse_assert_directive;
use crate::text::words_quoted;

pub static MODE: Mode = Mode {
    name: "check",
    aliases: &[],
    flags: &[],
    args: Some("[CHECKS]"),
    doc: crate::command_doc!("Check"),
    ..Mode::DEFAULT
};

/// The checks, in the order they run (Check).
const CHECKS: [&str; 12] = [
    "Parseable",
    "Autobalanced",
    "Assertions",
    "Balanced",
    "Commodities",
    "Accounts",
    "Lots",
    "Ordereddates",
    "Payees",
    "Tags",
    "Recentassertions",
    "Uniqueleafnames",
];

/// The check a name abbreviates, ignoring case, if any (parseCheck).
fn parse_check(s: &str) -> Option<usize> {
    let lower = s.to_lowercase();
    let mut chars = lower.chars();
    let capitalised: String = chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    CHECKS.iter().position(|c| c.starts_with(&capitalised))
}

/// Whether a check argument is an assert rule, like an assert directive:
/// `assert` followed by more words (isAssertRule). A plain `assert`
/// abbreviates, and selects, the assertions check.
fn is_assert_rule(a: &str) -> bool {
    let mut words = a.split_whitespace();
    words.next() == Some("assert") && words.next().is_some()
}

/// What is wrong with a check argument, if it neither names a check nor
/// is an assert rule (checkmode's checkArg). The argument parser asks this
/// of each, so that an unknown one is an error of the parse, before the
/// journal is read and can hide it with its own errors. An assert rule is
/// parsed later, by [`check`].
pub fn check_arg_error(a: &str) -> Option<&'static str> {
    let name = words_quoted(a).and_then(|ws| ws.into_iter().next());
    if is_assert_rule(a) || name.as_deref().and_then(parse_check).is_some() {
        None
    } else if ["none", "some"].contains(&a.to_lowercase().as_str()) {
        Some(
            "unknown check name. To check an assert rule, quote it as one argument, \
             eg 'assert none daily  type:A balance:<0'",
        )
    } else {
        Some("unknown check name")
    }
}

/// Run the check command (check): the named checks, in their order, then
/// the assert rules given as arguments, on the whole journal (all the
/// files read), even with -I. The basic checks, and balanced (which
/// forbids inferring costs), were done when the journal was read, as was
/// ordereddates, and stopped at their first problem. The others go on:
/// every problem they find is an error of its own, a name that is the
/// problem (an undeclared account, say) reported where it first appears,
/// and so is every assert rule that fails (hledger issue 2203; upstream
/// stops at the first).
pub fn check(opts: &CliOpts, j: &Journal) -> Result<String, String> {
    let today = opts.spec.today;
    let (rules, names): (Vec<&str>, Vec<&str>) = opts.raw.args().partition(|a| is_assert_rule(a));
    // the rules are parsed first, so that their syntax errors come before
    // the other checks'
    let rules = (rules.into_iter())
        .map(|r| parse_assert_directive(today, "check argument", r))
        .collect::<Result<Vec<_>, String>>()?;
    let mut checks = Vec::new();
    let mut unknown = Vec::new();
    for a in names {
        let name = words_quoted(a).and_then(|ws| ws.into_iter().next());
        match name.as_deref().and_then(parse_check) {
            Some(c) => checks.push(c),
            None if name.is_none() => unknown.push(crate::text::show_string(a)),
            None => unknown.push(name.unwrap_or_default()),
        }
    }
    if !unknown.is_empty() {
        return Err(format!("These checks are unknown: {}", unknown.join(" ")));
    }
    checks.sort();
    checks.dedup();
    let mut problems: Vec<String> = Vec::new();
    for c in checks {
        problems.extend(match CHECKS[c] {
            "Accounts" => checks::journal_check_accounts(j, true),
            "Commodities" => checks::journal_check_commodities(j, true),
            "Ordereddates" => Vec::from_iter(checks::journal_check_ordereddates(j).err()),
            "Payees" => checks::journal_check_payees(j, true),
            "Recentassertions" => checks::journal_check_recent_assertions(j, true),
            "Tags" => checks::journal_check_tags(j, true),
            "Uniqueleafnames" => checks::journal_check_uniqueleafnames(j, true),
            // checked when reading (journalCheckLots is a no-op)
            _ => Vec::new(),
        });
    }
    for rule in &rules {
        problems.extend(journal_check_assert_rules(today, j, std::slice::from_ref(rule)).err());
    }
    if problems.is_empty() {
        Ok(String::new())
    } else {
        Err(crate::console::errors(&problems))
    }
}
