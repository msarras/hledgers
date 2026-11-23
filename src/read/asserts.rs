//! Checking assert directives (Hledger.Data.JournalChecks.Assert): standing
//! rules declared in the journal, each a query that must match no rows, or
//! some rows, of the equivalent balance report, over the whole journal or
//! in every period of a period expression.
//!
//! The rows are calculated here, by accumulating over the journal's
//! postings what `hledger bal -E QUERY` would show, rather than by running
//! the balance report.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::account::clip_or_ellipsify_account_name;
use crate::amount::render::show_mixed_amount_one_line;
use crate::amount::{Amount, MixedAmount};
use crate::dates::{DateSpan, Day, split_span_to_date_spans};
use crate::model::errors::decorate_excerpt;
use crate::model::{AssertDirective, AssertQuantifier, Journal, PostingRef};
use crate::query::{QUERY_PREFIXES, Query, parse_query, query_words};
use crate::text::{display_width, fit_text};

/// The most matches an assert rule's error message shows.
const MAX_MATCHES_SHOWN: usize = 10;

/// The most failing periods an assert rule's error message names.
const MAX_PERIODS_SHOWN: usize = 5;

/// Check the rules of all the journal's assert directives, in the order
/// they were read; the error is the first failure's
/// (journalCheckAsserts). Relative dates in their queries are relative to
/// `today`.
pub fn journal_check_asserts(today: Day, j: &Journal) -> Result<(), String> {
    journal_check_assert_rules(today, j, &j.asserts)
}

/// Like [`journal_check_asserts`], for these rules instead of the
/// journal's.
pub fn journal_check_assert_rules(
    today: Day,
    j: &Journal,
    rules: &[AssertDirective],
) -> Result<(), String> {
    if rules.is_empty() {
        return Ok(());
    }
    // found once, for all the rules: the journal's postings in date order,
    // those of a day in the order they were read, each with the number of
    // its account names; and the journal's date span
    let mut postings: Vec<PostingRef> = j.postings().collect();
    postings.sort_by_key(|p| p.date());
    let mut accounts: HashMap<PostingAccounts, usize> = HashMap::new();
    let numbered: Vec<(usize, PostingRef)> = (postings.into_iter())
        .map(|p| {
            let n = accounts.len();
            (*accounts.entry(posting_accounts(p)).or_insert(n), p)
        })
        .collect();
    let mut names = vec![("", None); accounts.len()];
    for (k, i) in accounts {
        names[i] = k;
    }
    let span = j.date_span(false);
    rules
        .iter()
        .try_for_each(|ad| check_assert(today, j, &names, &numbered, span, ad))
}

/// A posting's account names, as account query terms see them: its
/// account, and its original account, from before aliases or pivoting, if
/// that differs.
type PostingAccounts<'a> = (&'a str, Option<&'a str>);

fn posting_accounts(p: PostingRef) -> PostingAccounts {
    let a = &*p.p.account;
    let original = p.p.original.as_ref().map(|o| &*o.account);
    (a, original.filter(|o| *o != a))
}

/// A posting the rule's query selected: itself, for its date and for an
/// error message; its amount as the balance report would sum it, the
/// parts `amt:` and `cur:` terms match, without costs; and its account
/// clipped to the query's depth, which the rows are of.
struct Selected<'a> {
    p: PostingRef<'a>,
    amount: Cow<'a, MixedAmount>,
    account: &'a str,
}

/// What matched at a failing checkpoint, for the error message: the
/// matching rows (account, change, balance), or for a query with no
/// `change:` or `balance:` terms, which is about what postings exist, the
/// matching postings with their amounts.
enum Evidence<'a> {
    Rows(Vec<(&'a str, MixedAmount, MixedAmount)>),
    Postings(Vec<(PostingRef<'a>, MixedAmount)>),
}

/// A failing checkpoint: its span, how many rows or postings matched
/// there, and the first of them, as many as the error message may still
/// show.
struct Failure<'a> {
    span: DateSpan,
    matched: usize,
    evidence: Evidence<'a>,
}

/// Check one assert directive's rule, given the journal's distinct posting
/// account names, its postings in date order with the number of theirs,
/// and its date span (checkAssert).
///
/// Each checkpoint is the balance report `bal -E -b START -e END QUERY`:
/// its rows are the accounts (clipped to the query's depth) with postings
/// the query matches in the period, and when the query has `balance:`
/// terms, the accounts with earlier ones, whose change is zero; each row
/// has its change in the period and its balance at the period's end. All
/// the checkpoints are checked, so that a failure reports every failing
/// one, and what matched there. Postings before the first count in the
/// balances only; a skipped checkpoint's postings count in the balances
/// too.
fn check_assert(
    today: Day,
    j: &Journal,
    names: &[PostingAccounts],
    numbered: &[(usize, PostingRef)],
    journal_span: DateSpan,
    ad: &AssertDirective,
) -> Result<(), String> {
    let (row_query, other) = parse_query(today, &ad.query_text)
        .and_then(|(q, _)| q.split_row_terms())
        .map_err(|e| format!("{}{e}", error_prefix(ad)))?;
    // as in the balance report, date: terms select no postings: they set
    // the report period, here within the period expression's span
    let date_span = other.date_span(false);
    let depth = other.depth();
    let posting_query = (other.filter(|q| !q.is_depth())).filter(|q| !q.is_date_or_date2());
    let amount_query = posting_query.clone().filter(Query::is_amt_or_cur);
    let types = |a: &str| j.account_type(a);
    // the posting query decided as far as each account's names decide it,
    // when its first posting is met: account terms, the costly ones, are
    // then tested once per account, not once per posting
    let mut by_account: Vec<Option<Query>> = vec![None; names.len()];
    let mut selected = (numbered.iter())
        .filter_map(|&(i, p)| {
            let q = by_account[i].get_or_insert_with(|| {
                let (a, original) = names[i];
                posting_query.for_account(&types, a, original)
            });
            if !p.p.has_amount() || !q.matches_posting_extra(&types, p) {
                return None;
            }
            let costly = |a: &Amount| a.cost.is_some() || a.cost_basis.is_some();
            let amounts = p.p.amount.amounts_raw();
            let amount = if amount_query.is_null() && !amounts.iter().any(costly) {
                Cow::Borrowed(&p.p.amount)
            } else {
                let part = (p.p.amount.clone()).filter(|a| amount_query.matches_amount(a));
                if part.amounts_raw().is_empty() {
                    return None;
                }
                Cow::Owned(part.strip_costs())
            };
            let account = clip_or_ellipsify_account_name(&depth, &p.p.account);
            Some(Selected { p, amount, account })
        })
        .peekable();

    // the change: and balance: terms as amount comparisons, each with
    // whether it is negated; they are combined by AND
    let terms = signed_row_terms(&row_query);
    let comparisons = |balance: bool| -> Vec<(bool, Query)> {
        (terms.iter())
            .filter_map(|(negated, q)| match q {
                Query::Change(o, n, c) if !balance => Some((*negated, (*o, n, c))),
                Query::Balance(o, n, c) if balance => Some((*negated, (*o, n, c))),
                _ => None,
            })
            .map(|(negated, (o, n, c))| (negated, Query::Amt(o, n.clone(), c.clone())))
            .collect()
    };
    let (change_terms, balance_terms) = (comparisons(false), comparisons(true));
    let matches = |terms: &[(bool, Query)], m: &MixedAmount| {
        (terms.iter()).all(|(negated, t)| *negated != t.matches_mixed_amount(m))
    };
    let change_matches = |m: &MixedAmount| matches(&change_terms, m);
    let has_row_terms = !row_query.is_null();
    let has_balance = !balance_terms.is_empty();
    let has_change = !change_terms.is_empty();
    let zero_change_matches = change_matches(&MixedAmount::null());

    // whether a checkpoint is skipped: a skipped date is among the dates it
    // examines, which for a rule with balance: and no change: terms is the
    // period's last day, where the balance is tested, and for any other,
    // the whole period
    let is_skipped = |sp: &DateSpan| {
        if has_balance && !has_change {
            let last = sp.end().map(|e| e.add_days(-1));
            last.is_some_and(|d| ad.skips.iter().any(|s| s.contains(d)))
        } else {
            (ad.skips.iter()).any(|s| {
                let both = sp.intersect(*s);
                !matches!((both.start(), both.end()), (Some(s), Some(e)) if s >= e)
            })
        }
    };

    // the checkpoints: the whole journal within the date: terms' span, or
    // each period of the period expression, as the balance report would
    // make them, from its span and the date: terms', open ends filled from
    // the journal's, starting on an interval boundary unless a start date
    // was given
    let checkpoints: Box<dyn Iterator<Item = DateSpan>> = match &ad.period {
        None => Box::new(std::iter::once(date_span)),
        Some((interval, span)) => {
            let requested = span.intersect(date_span);
            let adjust = requested.start().is_none();
            let filled = requested.valid_defaults_from(journal_span);
            Box::new(split_span_to_date_spans(adjust, interval, filled)?)
        }
    };

    // with balance: terms, the running balances, and the accounts whose
    // balance matches those terms, brought up to date for the accounts
    // posted to before each checkpoint's end
    let mut balances: HashMap<&str, MixedAmount> = HashMap::new();
    let mut matching: BTreeSet<&str> = BTreeSet::new();
    let mut want = MAX_MATCHES_SHOWN;
    let mut failures = Vec::new();
    let mut checked = 0;
    for sp in checkpoints {
        let (start, end) = (sp.start(), sp.end());
        // the period's changes by account, its number of postings, and
        // the first of them an error could show
        let mut changes: BTreeMap<&str, MixedAmount> = BTreeMap::new();
        let mut posted = 0;
        let mut first: Vec<(PostingRef, MixedAmount)> = Vec::new();
        let mut touched: BTreeSet<&str> = BTreeSet::new();
        while let Some(s) = selected.next_if(|s| end.is_none_or(|e| s.p.date() < e)) {
            if has_balance {
                let b = balances.entry(s.account).or_default();
                *b = std::mem::take(b) + &*s.amount;
                touched.insert(s.account);
            }
            if start.is_some_and(|d| s.p.date() < d) {
                continue;
            }
            posted += 1;
            if has_change {
                let c = changes.entry(s.account).or_default();
                *c = std::mem::take(c) + &*s.amount;
            } else if !has_row_terms && first.len() < want {
                first.push((s.p, s.amount.into_owned()));
            }
        }
        for a in touched {
            if matches(&balance_terms, &balances[a]) {
                matching.insert(a);
            } else {
                matching.remove(a);
            }
        }
        if is_skipped(&sp) {
            continue;
        }
        checked += 1;
        // the rows that match: without change: and balance: terms every
        // row does, so it is whether the period has postings
        let unchanged = || matching.iter().filter(|a| !changes.contains_key(*a));
        let changed = || {
            (changes.iter())
                .filter(|(a, c)| (!has_balance || matching.contains(*a)) && change_matches(c))
        };
        let matched = match (has_change, has_balance) {
            (false, false) => posted,
            (true, false) => changed().count(),
            (false, true) => matching.len(),
            (true, true) if zero_change_matches => changed().count() + unchanged().count(),
            (true, true) => changed().count(),
        };
        let passes = match ad.quantifier {
            AssertQuantifier::None => matched == 0,
            AssertQuantifier::Some => matched > 0,
        };
        if passes {
            continue;
        }
        let none = MixedAmount::null;
        let evidence = if !has_row_terms {
            Evidence::Postings(first)
        } else if !has_balance {
            Evidence::Rows(
                (changed().take(want))
                    .map(|(a, c)| (*a, c.clone(), none()))
                    .collect(),
            )
        } else {
            let rows = matching.iter().filter_map(|a| {
                let change = changes.get(a).cloned().unwrap_or_default();
                change_matches(&change).then(|| (*a, change, balances[a].clone()))
            });
            Evidence::Rows(rows.take(want).collect())
        };
        want -= match &evidence {
            Evidence::Rows(rows) => rows.len(),
            Evidence::Postings(ps) => ps.len(),
        };
        failures.push(Failure {
            span: sp,
            matched,
            evidence,
        });
    }
    if failures.is_empty() {
        return Ok(());
    }
    Err(assert_failure_message(ad, &row_query, checked, &failures))
}

/// The `change:` and `balance:` terms of a row query, each with whether it
/// is negated (signedRowTerms).
fn signed_row_terms(q: &Query) -> Vec<(bool, &Query)> {
    match q {
        Query::And(qs) => qs.iter().flat_map(signed_row_terms).collect(),
        Query::Not(q) => (signed_row_terms(q).into_iter())
            .map(|(negated, t)| (!negated, t))
            .collect(),
        q if q.is_row_term() => vec![(false, q)],
        _ => Vec::new(),
    }
}

/// The first lines of an assert directive's error: its file and line, and
/// an excerpt (errorPrefix).
fn error_prefix(ad: &AssertDirective) -> String {
    let (file, line) = (&ad.pos.file, ad.pos.line);
    let excerpt = decorate_excerpt(line, None, &format!("{}\n", ad.source_text));
    format!("{file}:{line}:\n{excerpt}\n")
}

/// The explanation of an assert directive's failure, given its row query,
/// its number of checkpoints, and the failing ones with what matched
/// there: where it failed; which rows (changes, balances or both) or
/// postings matched, up to a limit, or that none did; and the equivalent
/// report command, a balance report for rows and a register for postings,
/// covering all the failing checkpoints (assertFailureMessage).
fn assert_failure_message(
    ad: &AssertDirective,
    row_query: &Query,
    checkpoints: usize,
    failures: &[Failure],
) -> String {
    let has_row_terms = !row_query.is_null();
    let has_change = row_query.has_term(|q| matches!(q, Query::Change(..)));
    let has_balance = row_query.has_balance();
    let periodic = checkpoints > 1;
    let failed = failures.len();
    let show = show_mixed_amount_one_line;

    // what the matches are called, and the matches as table rows, from all
    // the failing checkpoints; rows have a period column when there are
    // several checkpoints, postings have their date
    let noun = match (has_row_terms, has_change, has_balance) {
        (false, ..) => "postings",
        (_, true, false) => "changes",
        (_, false, _) => "balances",
        (_, true, true) => "accounts",
    };
    let mut table: Vec<Vec<String>> = Vec::new();
    for f in failures {
        match &f.evidence {
            Evidence::Rows(rows) => {
                for (a, change, balance) in rows {
                    let period = if periodic {
                        period_label(&f.span)
                    } else {
                        String::new()
                    };
                    let mut row = vec![period, a.to_string()];
                    if has_change {
                        row.push(show(change));
                    }
                    if has_balance || !has_change {
                        row.push(show(balance));
                    }
                    table.push(row);
                }
            }
            Evidence::Postings(ps) => {
                for (p, amount) in ps {
                    let description = p.t.map_or("", |t| t.description.as_str());
                    table.push(vec![
                        p.date().to_string(),
                        fit_text(None, Some(30), true, true, description),
                        p.p.account.to_string(),
                        show(amount),
                    ]);
                }
            }
        }
    }
    let right_aligned: &[bool] = if has_row_terms {
        &[false, false, true, true]
    } else {
        &[false, false, false, true]
    };
    let match_lines = align_columns(right_aligned, &table);
    let hidden = failures.iter().map(|f| f.matched).sum::<usize>() - match_lines.len();

    // where it failed: over the whole journal (or the date: terms' span),
    // in its one period, or in some of its periods
    let where_failed = match (&ad.period, failures) {
        (None, [f]) if f.span == DateSpan::default() => {
            "(checked over the whole journal)".to_string()
        }
        (None, [f]) => format!("(checked over the period {})", f.span),
        (_, [f]) if !periodic && is_one_day(&f.span) => format!("on {}", period_label(&f.span)),
        (_, [f]) if !periodic => format!("for the period {}", period_label(&f.span)),
        _ => {
            let labels: Vec<String> = (failures.iter().take(MAX_PERIODS_SHOWN))
                .map(|f| period_label(&f.span))
                .collect();
            let more = match failed.checked_sub(MAX_PERIODS_SHOWN) {
                Some(n) if n > 0 => format!(" and {n} more"),
                _ => String::new(),
            };
            let labels = labels.join(", ");
            format!("in {failed} of {checkpoints} periods: {labels}{more}")
        }
    };

    let mut lines = Vec::new();
    match ad.quantifier {
        AssertQuantifier::None => {
            lines.push(format!("This assert directive failed {where_failed}."));
            let amounts = if noun == "accounts" {
                " (change, balance)"
            } else {
                ""
            };
            lines.push(format!("These {noun} matched{amounts}:"));
            lines.extend(match_lines.iter().map(|l| format!("  {l}")));
            if hidden > 0 {
                lines.push(format!("  ...and {hidden} more."));
            }
        }
        AssertQuantifier::Some if periodic => {
            lines.push(format!("This assert directive failed {where_failed}."));
            let periods = if failed == 1 {
                "that period"
            } else {
                "those periods"
            };
            lines.push(format!("No {noun} matched in {periods}."));
        }
        AssertQuantifier::Some => {
            lines.push(format!(
                "This assert directive failed {where_failed}: no {noun} matched."
            ));
        }
    }

    // the report command, covering the failing checkpoints, from the start
    // of the first to the end of the last. It has -I, as reading the
    // journal would otherwise fail on this rule again. A balance report of
    // several periods has the period expression's report interval (from
    // its text; -b and -e replace its dates), and leaves out the change:
    // and balance: terms, which in a multi-period report test each row's
    // total, not each period. With balance: terms, -H makes it show the
    // balances that were tested, not the period's changes.
    let multiperiod = has_row_terms && failed > 1;
    let mut command: Vec<String> = vec!["hledger".into()];
    if has_row_terms {
        command.extend(["bal", "-I", "-E"].map(String::from));
        if has_balance {
            command.push("-H".into());
        }
    } else {
        command.extend(["reg", "-I"].map(String::from));
    }
    if ad.period.is_some() {
        if multiperiod {
            command.push(format!("-p {}", shell_quote(&ad.period_text)));
        }
        if let Some(d) = failures.first().and_then(|f| f.span.start()) {
            command.extend(["-b".to_string(), d.to_string()]);
        }
        if let Some(d) = failures.last().and_then(|f| f.span.end()) {
            command.extend(["-e".to_string(), d.to_string()]);
        }
    }
    let is_row_term = |t: &str| {
        let t = t.trim_start_matches("not:");
        t.starts_with("change:") || t.starts_with("balance:")
    };
    command.extend(
        (query_words(&QUERY_PREFIXES, &ad.query_text).iter())
            .filter(|t| !t.is_empty() && !(multiperiod && is_row_term(t)))
            .map(|t| shell_quote(t)),
    );
    let see = if hidden > 0 {
        "To see them all: "
    } else {
        "To see the report: "
    };
    lines.push(format!("{see}{}", command.join(" ")));
    format!("{}{}\n", error_prefix(ad), lines.join("\n"))
}

/// How a checkpoint is shown in an error message: as a date if it is one
/// day, otherwise as a period (periodLabel).
fn period_label(sp: &DateSpan) -> String {
    match sp.start() {
        Some(d) if is_one_day(sp) => d.to_string(),
        _ => sp.to_string(),
    }
}

fn is_one_day(sp: &DateSpan) -> bool {
    matches!((sp.start(), sp.end()), (Some(s), Some(e)) if s.add_days(1) == e)
}

/// A table as lines of text, two spaces between its columns, each column
/// as wide as its widest cell, left aligned or, if its flag is set, right
/// aligned; without the columns that are empty in every row
/// (alignColumns).
fn align_columns(right_aligned: &[bool], rows: &[Vec<String>]) -> Vec<String> {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<Option<usize>> = (0..columns.min(right_aligned.len()))
        .map(|i| {
            let cells = || rows.iter().filter_map(|r| r.get(i));
            (cells().any(|c| !c.is_empty()))
                .then(|| cells().map(|c| display_width(c)).max().unwrap_or(0))
        })
        .collect();
    (rows.iter())
        .map(|r| {
            let cells: Vec<String> = (r.iter().zip(&widths).zip(right_aligned))
                .filter_map(|((cell, width), right)| {
                    let w = (*width)? as isize;
                    Some(fit_text(Some(w), None, false, !right, cell))
                })
                .collect();
            cells.join("  ").trim_end().to_string()
        })
        .collect()
}

/// A query term quoted for a shell command line, if it needs to be
/// (shellQuote).
fn shell_quote(t: &str) -> String {
    let safe = |c: char| c.is_alphanumeric() || ":._-/+=@,%".contains(c);
    if !t.is_empty() && t.chars().all(safe) {
        t.to_string()
    } else {
        format!("'{}'", t.replace('\'', "'\\''"))
    }
}
