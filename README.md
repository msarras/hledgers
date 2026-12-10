# hledgers

hledgers is a Rust port of [hledger](https://hledger.org) (without the UI/web
components), the plain text accounting tool: the command-line program and its
library, with the same commands, flags, output formats and error messages,
checked against hledger's own functional test corpus. It aims to be
substantially faster with extended import parsing functionality. As such, the
philosophy behind hledgers deviates from hledger in a subtle but important way,
informed by my own experiences using ledger-cli originally and then moving to
hledger years later for its powerful reporting functionality.

The problem is that I've always struggled with the strict parsing framework of
hledger's import into journal entries because it meant that I had to lean on
automated transactions for any arithmetic I wanted to apply. The hard data I saw
in my journal wasn't the exact representation of my accounts. It had to be
ingested with `--auto` which meant I had two distinct states depending on the
CLI invocation. Maybe that's crucial to some, but for me it's an increased
cognitive load. It also meant that identifying discrepancies was difficult for
me because I also had to keep track of automated transaction rules and maintain
a growing list of exceptions, all of which are specified in a journal file
separate from a `.rules` file. I guess I could have maintained auxiliary scripts
for parsing but then I would need to do just that: maintain them.  Why not just
build on the already simple and powerful framework of `import` to do everything
I need? hledger also starts getting slow for journals spanning multiple years
which meant that I also had to reconcile automated transactions at year-end and
start a fresh journal for the new year to keep things relatively fast. It meant
that I'd have to go digging through readmes to remember how to do it, and also
tinker with it to make sure everything checked out. All of these friction points
pushed me to flesh out an hledger derivative that aligns with my own way of
thinking. Namely:

1. The data I see in my plain text journal file should be complete and explicit
   so I'm never surprised, which means
2. parsing structured files like CSV and inserting their lines as journal
   entries should be complete and self-contained, which means
3. all of my parsing and arithmetic rules are together in their own
   separate file and one `import` takes care of it all, which also means
4. I don't have to spend time reconciling transactions and their automated
   arithmetic at year-end just to start a new journal file to keep runtimes low
   and,
5. I wouldn't have to maintain any auxiliary scripts or perform manual
   processing of structured files prior to parsing, and finally,
6. it should all be essentially instantaneous to run my personal finance
   reports regardless of how long or short the period is (monthly or 15+ years)

I know some people swear by automated transactions and may be perfectly happy
with the way hledger currently works, that's fine. hledgers still does all of
those things exactly the same way.

The reference is hledger 1.99.6 (development version), pinned as the `hledger/`
git submodule at commit 61d999db5. That tree supplies the test corpus, the
embedded documents and the benchmark journals; it is never built.

## Status

The port is complete up to hledger commit fb09198fc, the submodule's commit
until 2026-11-23. Of what hledger changed from there to 61d999db5, the
submodule's commit now, the fixes and small improvements are ported, and
of the new features the `assert` directive and the `balance:` and `change:`
queries, with `amt:` taking a commodity. The others are not, though the
embedded manuals describe them: `holdings` over a period (and its changes
to sold-off holdings and charts), the `files` options, and the `init`
command. The port covers the journal reader
and writer, valuation, cost conversion, lot tracking, the listing commands, the balance reports, the
register reports and holdings, with all their output formats, the CSV,
timeclock and timedot readers, the import command, and the command-line
interface (help, config files, command aliases, add-ons, translations,
`run` and `repl`, `add`, `get`, `setup`). `hledgers` reads journal files
with every directive, include globs, amount expressions, costs, balance
assertions and assignments, auto postings and periodic transactions, and
this repo's unquoted dotted commodity symbols (below); it balances and
checks entries as hledger 1.99 does and prints the same error messages; it
converts amounts to cost and values them with declared, inferred and
commodity alias prices (`-B`, `-V`, `-X`, `--value`,
`--infer-market-prices`), and pivots account names (`--pivot`). It tracks
investment lots: cost bases written as `{...}` annotations or lot
subaccounts, or inferred from costs; acquisitions,
disposals (FIFO, LIFO, HIFO, average cost, specific lots, and their
all-accounts variants, set by `lots:` tags), transfers with their fees,
short positions, and lots carried through closing balances; it adds lot
subaccounts and realised gain postings, and checks them (`--lots` shows the
lot detail, `--ignore-lots` skips it). `print`, `check`, `files`, `prices`,
`rewrite`, `accounts`, `payees`, `codes`, `notes`, `descriptions`, `tags`,
`commodities`, `stats`, `transactions`, `balance`, `balancesheet`,
`balancesheetequity`, `incomestatement`, `cashflow`, `register`,
`aregister`, `activity`, `close`, `diff`, `roi`, `holdings`, `run`,
`repl`, `add`, `get` and `setup` work, with
the general input, report and query options; long flags may be abbreviated
to a unique prefix. `balance` shows single-column lists and trees (with
`--format` line formats) and multi-period tables: changes, cumulative or
historical balances, value changes, gains and counts, with totals,
averages, percentages, sorting, `--invert`, `--transpose`, the wide, tall,
bare, barewide and tidy layouts, plain or `--pretty`; with `--budget`, it
compares the actual changes with the goals of the periodic transactions.
The four compound commands show their sections (assets and liabilities,
revenues and expenses, ...) normally positive, each with its totals, and
the net totals. `register` lists postings with their running total or
average (`--historical`, `--cumulative`, `--average`), or with a report
interval, summary postings per account and period, related postings,
sorted, depth-clipped, laid out to `--width`; `aregister` lists an
account's transactions with its running balance; `activity` charts the
number of transactions or postings per period; `close` writes closing,
opening, retain earnings, assertion and assignment transactions, with
`--lots` per lot; `diff` compares an account's transactions in two files;
`roi` calculates an investment's internal and time-weighted rates of
return; `holdings` shows the lots held, per account or lot, with their
cost, value, weight, unrealised and realised gains and rate of return, in
a list or tree, or their totals at each period's end. `print`, `balance`,
the compound commands, `register`, `aregister` and `holdings` write txt,
csv, tsv, json, html and fods (`-O`, or `-o FILE` by its extension), html
and fods with links to hledger-web's register (`--base-url`); `print`
also writes Beancount, Ledger and SQL (`-O beancount|ledger|sql`; with
`--export`, the whole journal, Beancount's with its options and open,
commodity and price directives); `balance`,
the compound commands, `register`, `aregister`, `activity` and `holdings`
draw charts (`--chart[=KIND,SCALE]`, `-O svg`) as text, svg, html, or
their data as csv, tsv and json. It reads CSV, SSV and TSV files (by
extension, `csv:`/`ssv:`/`tsv:` prefix, or from standard input with
`--rules-file`) converted by their rules files, with every rule: fields
lists, field assignments with templates, `%{...}` expressions and their
functions, if blocks and ifs tables with field and record matchers, skip,
end and merge rules, date formats and time zones, decimal marks,
currencies, amounts and amount expressions, balance assertions, postings 1
to 99, separators, encodings, and included rules files; rules files read
as data through their source rule (a file pattern, a data cleaning or
generating command); and CSV and rules files included by journals. CSV
rules also have this repo's `let`, `split` and `pair` (below). It reads timeclock
files (clock-in and clock-out sessions, split at midnight, open ones
ending now; `--old-timeclock`) and timedot files (dots, numbers with
units, letters), directly or included. `import` appends the new
transactions of data files, or of the rules files in `rules/`, to the
journal, remembering how far each was read in `.latest` files (as `print
--new` does), with `--dry-run`, `--catchup`, `--strict`, `--get` and the
`archive` rule. `--obfuscate` hides descriptions, codes and account names
behind hashes, as hledger's does.

The command line is processed as hledger's is: flags before the command
are moved after it, commands are found by name, alias or unique prefix,
`@FILE` arguments are expanded, and errors read as cmdargs' do. Each
command's `-h`/`--help` and `hledger -h` show the same help, laid out as
cmdargs lays it out, with the program's name as invoked. The `help`
command shows the quick reference, the commands list (with installed
add-ons and config file aliases), a command's usage, the embedded hledger,
hledger-ui and hledger-web manuals at a topic (in info, man, a pager or as
text), topic lists, and tldr examples; `--info`, `--man`, `--webman` and
`--examples` work too. Config files (`hledger.conf` in the current
directory or above, `~/.hledger.conf`, the XDG one, or `--conf`; `-n` for
none) add general and per-command arguments and command aliases, shell
aliases only from a trusted file. `hledger-*` executables in PATH run as
add-on commands. `--lang` (or `auto`, following the locale) translates
report titles, headings, month names and chart labels with hledger's
eleven built-in catalogs or the user's own, and `--write-lang` starts a
translation. Today's date and CSV time zones use the local time zone;
register and text charts use the terminal's width; long help and reports
go through a pager on a terminal; `--view` opens the output in a viewer;
`--test` runs 147 unit tests and doctests, the 135 ported from hledger's
(whose own `--test` runs 356) and 12 of its own, 11 on lots. `run` runs commands one after
another, from its command line, files or standard input, reading each
journal once, and can collect their outputs into one html page; `repl`
does so at a prompt (with line editing on a terminal), reloading changed
files and aliases. `add` asks for transactions, with defaults from the
command line or a similar past entry, completion on a terminal, and
checks against the whole journal, and appends them. `get` runs the
journal's `data/getdata` and `prices/getprices` helpers, merging the
prices into per-commodity files, and without the second fetches the
prices of the commodities held itself, from Yahoo, or from ECB or
Coinbase for the pairs a tag names (see Prices fetched by `get`). `setup`
checks the installation, the terminal and the default journal, contacting
hledger.org over HTTPS (pure Rust TLS: rustls with a
RustCrypto provider, TLS 1.3 only). Of hledger's
2621 functional test cases 2541 pass byte-identically, all of them gated,
with this repo's 167. Another 44 fail: they test those features (`holdings`
in 26 cases, `files` in 10 and `init` in 8; three of the `holdings` cases
use `change:`, which selects the same lines here, and fail on the period's
gains they also show). Eight
more of the `init` and `assert` cases use shell constructs the harness does
not run. The other 28 are listed as by design and not run:
four (`journal/fastpath.test` 6, 9, 11 and 13) check the statistics line of
hledger's fast-path journal parser, which hledgers does not have, two
(`balance/balance.test` 7 and 8) expect a dotted commodity symbol in
quotes, which hledgers prints without them (see Dotted commodity symbols),
one (`roi.test` 43) expects no return on lots sold at a profit (see the
deliberate differences below), and 21 draw text charts, which have an axis
here (see Additions to reports and checks); `tests/rules/chart-axis.test`
has those with it.
hledgers is several times faster than hledger on journals of every size
(see Benchmark).

Known differences, on inputs hledger's tests do not cover: the `encoding`
rule refuses the DOS code pages (cp437, cp737, cp775, cp850, cp852, cp855,
cp857, cp860 to cp865 and cp869) and JIS X 0201 and 0208, which no pure-Rust
decoder provides, with an error saying so; `--debug` accepts its levels but
prints few of hledger's debug messages and none of its value dumps; a
regular expression whose alternatives overlap (`a|ab`) takes the
leftmost-first match where hledger takes the longest; and colour-only
details (the heading gradient of `help`, charts coloured for the terminal's
background) are not reproduced. `--version` prints hledger's version and
then hledgers' own.

Deliberate differences, where hledger loses data or reports a wrong number
and its issue is still open: `import` with an `archive` rule never writes
over a file in the archive. Data archived under the same rules file name
and date as an earlier file is saved as `RULES.DATE.2.EXT`, then `.3` and so
on, where hledger replaces the earlier file
([hledger #2515](https://github.com/hledgerorg/hledger/issues/2515)).
`roi` counts the realised gain of a transaction that disposes of the
investment's lots as its profit whether or not `--pnl` matches the gain
posting, so that a sale takes out its proceeds, as it does without lot
tracking. hledger counts the gain only if `--pnl` matches its account
(`--pnl revenues:gain`, which gives the same result in both), and otherwise
treats the sale as a withdrawal of the cost basis, reporting a return of 0%
on a purchase sold at a profit
([hledger #2832](https://github.com/hledgerorg/hledger/issues/2832)); the
embedded manual's "Using roi with lots" still describes that. The gain
posting holds the whole transaction's gain, so a transaction that also
disposes of lots outside the investment has their gain counted too. And
valuation (`-V`, `-X`, `--value`) converts by the freshest chain of market
prices, the one whose oldest price is the newest, and among equally fresh
chains chooses as hledger does: one of forward prices only if there is
one, then the shortest. hledger takes the shortest chain whatever the age
of its prices, so that a commodity priced in `$` until 2024 and in usd
since, with usd priced in `$`, is valued in `$` at its 2024 price in every
later period
([hledger #1558](https://github.com/hledgerorg/hledger/issues/1558)); the
embedded manual's "Finding market price" still describes that. An older
chain is used when there is no fresher one, and alias rates have no age.

Additions: `roi --bracket` and `roi --multiples`, `check` reporting every
problem it finds, `aregister` with a report interval, and `--median` in the
balance reports, each taking up an open hledger issue; and an axis below the
bars of text charts (see Additions to reports and checks). The embedded
manuals do not describe them.

## Download

Each release on the repository's Releases page carries archives built by
`.github/workflows/release.yml`, named `hledgers-vX.Y.Z-TARGET.tar.gz`
(`.zip` on Windows), for Linux x86_64 and arm64 (glibc 2.28 or later: Debian
10, Ubuntu 18.10, RHEL 8 or newer), macOS on Apple silicon and Intel, and
Windows x86_64, plus a `SHA256SUMS` file. Unpack the archive and put
`hledgers` (`hledgers.exe` on Windows) on your PATH.

On Windows, shell command lines (`source` rules, `!` in `run` and `repl`)
run through `cmd /C`, the home directory is `%USERPROFILE%` when `HOME` is
unset, and colour needs a terminal that understands ANSI escapes, such as
Windows Terminal.

## Build

Requires Rust 1.97 or later.

    git clone --recursive URL hledgers    # or, in an existing clone: git submodule update --init
    cd hledgers
    cargo build --release                 # target/release/hledgers

The build stops with a hint if the submodule has not been checked out.

## Test

    cargo test

This runs the unit tests and then the functional tests: every case in
`hledger/hledger/test/**/*.test` (shelltestrunner format) plus this repo's
`tests/rules/*.test`, run against the hledgers binary, which the tests see as
`hledger`. No shell or external tools are used: the harness interprets the
small subset of sh that the test command lines use, and runs only `hledger` as
a separate process.

- `tests/shelltest-gate.txt` lists the test files (or `FILE:N-M` case ranges)
  that must pass: every case that passes, so that none can silently fail
  again. Other cases are run and counted but do not fail the build.
- `tests/shelltest-unsupported.txt` lists the cases the harness does not run,
  with the reason: a command line outside its sh subset, or (reason
  `by-design: ...`) a case that can not pass by design, counted apart. At
  present it holds the 28 by-design cases and eight cases of hledger's
  `init` and `assert` tests. The text charts among them have copies in
  `tests/rules/chart-axis.test`, checked to differ only in the axis.
- `HLEDGERS_TEST_FILTER=GLOB` runs only matching test files, eg `'cli/*.test'`.
- `HLEDGERS_TEST_VERBOSE=1` lists every passing case and shows the details of
  every failing case, not just gated ones.
- `HLEDGERS_TEST_BIN=PATH` runs the corpus against another binary, such as a
  hledger built from the submodule's commit, to check the harness itself.

## Release

Set `version` in Cargo.toml and run `cargo build`, which records it in
Cargo.lock: the release build is `--locked` and stops if the two disagree.
Commit both files, then tag the commit and push the tag:

    git tag v0.2.0
    git push origin v0.2.0

The release workflow runs the CI checks, builds the binary for each
platform, runs it on `hledger/examples/sample.journal`, and creates the
GitHub release with the archives, `SHA256SUMS` and generated release notes.
Started by hand from the Actions tab (Run workflow), it does all of that but
publishes nothing, which checks the platforms before a release. The CI
checks are `cargo fmt --check`, `cargo clippy` and `cargo test` on Linux;
the `ci` workflow also runs them on every branch push and pull request. The Linux
arm64 build uses GitHub's `ubuntu-24.04-arm` runner, which is free for
public repositories only.

## Benchmark

    cargo run -p hledgers-bench -- --setup              # once
    cargo build --release
    cargo run --release -p hledgers-bench -- --run [--runs N]

`--setup` finds the Haskell hledger to compare against (`HLEDGERS_BENCH_BASELINE`,
else `target/bench-cache/hledger`, else `hledger` on `PATH`) and generates the
benchmark journals into `target/bench-cache/`: household journals of 0, 10,
100, 1000 and 100,000 transactions (`--household N` prints one: declared and
typed accounts, a salary, card spending, bills, savings, a brokerage account
trading lotful stocks at cost, dividends, spending in euros, weekly market
prices; one year per 10,000 transactions), and generatejournal's 10k- and
100k-transaction journals (`--generate NUMTXNS NUMACCTS ACCTDEPTH` prints
one). `--run` times both programs, their runs
alternating, with `balance`, `register`, `is`, `bs` and `roi -V` on the
household journals, and with `stats`, `balance`, `print`, `register`,
`bal -M`, `reg -w 120` and `print -O json` on the others and on
`hledger/hledger/bench/10000x1000x10.journal`, reporting the median wall time,
peak memory and whether their output is identical, in `bench/results.md`.

The best baseline is hledger built from the same commit as the submodule, so
the two programs are compared feature for feature. With GHC and cabal
installed (for example through ghcup), from a clone of the submodule's commit
with a `cabal.project` that lists only `hledger-lib` and `hledger`:

    cabal install exe:hledger --installdir=$HOME/.local/bin --install-method=copy

Linking needs `libgmp-dev`. The bench crate has no dependencies.

### Results

The daily commands on the household journals, hledger 1.99 / hledgers
(speedup), median wall time of 100 alternating runs of each program (5 at
100,000 transactions), from `bench/results.md`; `roi` is `roi --inv
assets:investments --pnl income:investments -V`, which both programs refuse
on the empty journal:

| transactions | `balance` | `register` | `is` | `bs` | `roi` |
|---|---:|---:|---:|---:|---:|
| 0 | 31.1 ms / 6.3 ms (5.0x) | 30.1 ms / 6.0 ms (5.0x) | 31.6 ms / 6.6 ms (4.8x) | 31.5 ms / 6.5 ms (4.8x) | n/a |
| 100 | 57.8 ms / 10.6 ms (5.4x) | 78.7 ms / 12.8 ms (6.2x) | 55.7 ms / 10.3 ms (5.4x) | 55.4 ms / 10.3 ms (5.4x) | 55.3 ms / 10.3 ms (5.4x) |
| 1,000 | 168.1 ms / 31.7 ms (5.3x) | 515.2 ms / 67.5 ms (7.6x) | 167.3 ms / 31.6 ms (5.3x) | 165.9 ms / 32.8 ms (5.1x) | 204.7 ms / 32.5 ms (6.3x) |
| 100,000 | 7.546 s / 1.468 s (5.1x) | 18.851 s / 3.030 s (6.2x) | 7.653 s / 1.445 s (5.3x) | 8.306 s / 1.544 s (5.4x) | 69.684 s / 1.373 s (50.8x) |

A run on an empty journal takes hledgers about 6 ms and hledger 31 ms; of
those 6 ms, about 2 ms is what starting any program takes on this machine
(`/bin/true` takes 2.0 ms), and much of the rest is the kernel loading the
17 MB binary and mapping its pages in.

On the 100k-transaction journal (`generatejournal 100000 1000 10`: a
thousand accounts nested up to ten deep, 26 commodities, costs on two
entries in three, and 100,000 price directives), median of five
alternating runs:

| command | hledger 1.99 | hledgers | speedup | peak RSS hledger | peak RSS hledgers |
|---|---:|---:|---:|---:|---:|
| `stats` | 6.749 s | 1.089 s | 6.2x | 563 MB | 294 MB |
| `balance` | 7.128 s | 1.157 s | 6.2x | 567 MB | 295 MB |
| `print` | 9.319 s | 1.354 s | 6.9x | 565 MB | 295 MB |
| `register` | 36.872 s | 6.067 s | 6.1x | 641 MB | 1267 MB |
| `bal -M` | 113.831 s | 14.195 s | 8.0x | 3688 MB | 3618 MB |
| `reg -w 120` | 41.461 s | 7.083 s | 5.9x | 641 MB | 1495 MB |
| `print -O json` | 36.156 s | 6.735 s | 5.4x | 1424 MB | 502 MB |

The machine is a Xen virtual machine with 16 cores of an Intel Xeon
E5-2690 v2 (3.0 GHz) and 16 GB of memory, running Debian with Linux 6.12;
hledger 1.99 is built with GHC from the submodule's commit. Its timings
vary from run to run, at times by a factor of two, with the host's load.

hledgers does work over independent items on all cores: a large file's
transactions after its directives are parsed in parts (an included file's
too), transactions are
balanced and styled, market prices inferred, and `print`, `register`,
`aregister` and the balance report render their lines, each in parallel,
the results in order. Work on fewer than 5000 transactions, postings or
lines stays on one thread, unless the threads were started already, as
starting them costs more than a small journal's whole run. This is the
`parallel` feature, on by default; `cargo build --release
--no-default-features` builds hledgers to use one core, with the same
output.

## `let` and `split` in CSV rules

hledgers extends CSV rules with named values and an exact split, so that one
amount in a bank's CSV can become several postings without editing the CSV.
Rules files that use neither behave exactly as hledger's.

**`let NAME VALUE`** (or `let NAME: VALUE`) names a value, which is a field
template like any other: `let principal %payment - %interest`. A let can be
assigned wherever a field can: at top level, indented in an `if` block (where
it overrides earlier assignments for the records the block matches, and its
`\1` refers to the block's match groups), and in an `ifs` table, as a
`let:NAME` column. The last assignment in effect wins, as for fields.
`%{NAME}` gives a let's value, and so does a bare `NAME` in a template
function's arguments; a let's value can use other lets and hledger fields
(`let memo paid at %{description}`), and its own name gives its previous
value. A name is a lowercase letter, then lowercase letters, digits and
underscores, and may not be a hledger field's name (`amount1`, `skip`...) or a
template function's (`split`...). A let can be used before it is declared. A
value that is an amount expression is substituted in parentheses where it
goes into an amount (the value of an amount or balance field, through any
number of lets, or split's first argument), so with `let sum %a + %b`,
`amount1 %{sum} * 2` doubles the sum. Anywhere else it is substituted as it
is, so a let can hold text with `-`, `+`, `*` or `/` in it, such as
`expenses:co-op`, a description or a date.

**`%{split(VALUE, WEIGHTS, I)}`** gives part `I` (from 1) of the amount
`VALUE` split in proportion to `WEIGHTS`: a number of equal parts (`3`), or
positive numbers separated by colons (`"30:70"`, `"0.3:0.7"`). `VALUE` is
read as a CSV amount is, with the `decimal-mark` rule and the `currency`
rule's commodity: an amount expression if it has an operator, otherwise with
its sign made canonical. The split is exact: the amount, rounded to the
decimal places it is written with, is shared out in whole units of its last
place; each part is rounded down, and the units left over go one each to the
parts that lost most in rounding, the later part first among equal losses.
So the parts always add up to the amount: 100.00 split in 3 is 33.33, 33.33
and 33.34, 333.33 split "30:70" is 100.00 and 233.33. A negative amount's
parts are negative. A part is written with the amount's commodity, without
digit group marks, with the same decimal places, so reading it as an amount
again changes nothing. Bad weights, a part number out of range, and a first
argument that is not an amount are errors: when the rules are read if they
are written there, otherwise for the record.

A mortgage payment, of which the bank's CSV gives the interest, shared
between two owners, the principal equally and the interest 30:70:

    date,description,payment,interest
    2024-01-01,mortgage,1000.00,333.33

    skip 1
    fields date, description, payment, interest
    let interest %interest
    let principal %payment - %interest
    account1 assets:checking
    amount1 -%payment
    account2 liabilities:mortgage:alice
    amount2 %{split(principal, 2, 1)}
    account3 liabilities:mortgage:bob
    amount3 %{split(principal, 2, 2)}
    account4 expenses:interest:alice
    amount4 %{split(interest, "30:70", 1)}
    account5 expenses:interest:bob
    amount5 %{split(interest, "30:70", 2)}

    $ hledgers -f mortgage.csv print
    2024-01-01 mortgage
        assets:checking                            -1000.00
        liabilities:mortgage:alice                   333.33
        liabilities:mortgage:bob                     333.34
        expenses:interest:alice                      100.00
        expenses:interest:bob                        233.33

Conditions need not nest, and `if` blocks can not contain other `if` blocks.
Every block applies in turn and the last assignment wins, so a `let` carries
a choice from one block to the next: many inner conditions set only a let,
and the few outer conditions lay out the postings around it, each written
once. Here a `card` column says whether a purchase was joint or personal; a
joint one is split half to the expense and a quarter to each friend:

    skip 1
    fields date, description, amount, card
    account1 assets:checking
    amount1 %amount

    let category expenses:unknown
    if,let:category
    DINNER|RESTAURANT,expenses:dining
    SUPERMARKET|GROCER,expenses:groceries
    FUEL|SHELL,expenses:car:fuel

    if %card joint
        account2 %{category}
        amount2 -%{split(%amount, "2:1:1", 1)}
        account3 assets:receivable:alice
        amount3 -%{split(%amount, "2:1:1", 2)}
        account4 assets:receivable:bob
        amount4 -%{split(%amount, "2:1:1", 3)}
    if %card personal
        account2 %{category}

The row `2026-11-05,DINNER WITH FRIENDS,-90.01,joint` gives dining 45.01 and
22.50 to each receivable; a personal supermarket row gives one groceries
posting. The inner conditions could as well be `if` blocks, each setting the
let. When one case needs both conditions, hledger's `&` matcher lines AND
them within one block.

The choice can also go the other way. A matcher names a let as it names a
CSV field: `%NAME REGEX` tests the CSV field `NAME` if there is one,
otherwise the let `NAME` as assigned above the block, by the top-level `let`
lines and the blocks and tables before it (above its first assignment a let
is empty, and `!%NAME REGEX` negates the test). So a table can name each
account number once, and later blocks branch on the name:

    if,let:account
    %account_number 1234,joint
    %account_number 5678,personal

    if %account joint
    & %type Internal Transfer
      skip

`tests/rules/let-split.test` has more examples. Limits: a split part has no
cost (an `@` cost of `VALUE` is dropped); weights use `.` as their decimal
mark; and since `split` is a template function, hledger's error for an
unknown function, which lists them all, lists it too.

## `pair` in CSV rules

Some banks export every account into one file, and a transfer between two
of them appears twice: a record for the account the money left and one for
the account it reached, with the same date and time. hledger converts
records one at a time (its `merge` rule joins only the records that follow
one), so the two halves can only become two transactions. hledgers adds a
`pair` rule that joins them wherever they are in the file:

    if MATCHER
      pair KEY

A record the block matches is the first row of its group. Its partner is
the first other record in the file, before or after it, that has no `pair`
rule of its own, is not paired already, and for which `KEY`, an ordinary
field template, renders to the same text. The partner's fields are then the
record's row 2 fields, `%FIELD_2` or `%N_2`, as after `merge`, and the
partner makes no transaction of its own. A record with no partner converts
on its own, with its row 2 fields empty. The block's other assignments
apply whether or not a partner was found, so assignments meant only for a
pair go in a block that matches a partner field, as `if %side_2 Destination`
does below, and `!%side_2 .` matches the records left unpaired. Skipped
records never pair, and pairing follows merging, so a merged group
can be a partner, its rows becoming rows 2 and 3. An error in a paired
transaction cites the first record's line and shows both rows.

Here two of the bank's accounts, 1234 and 5678, are in one export. The
transfer at 09:24:50 becomes one transaction; the Destination at 08:14:21
has no Source in the file, so it came from an account outside the export:

    date,time,account_number,type,side,amount
    2026-09-30,09:24:50,5678,Internal Transfer,Source,-1000.00
    2026-09-30,08:14:21,1234,Internal Transfer,Destination,1000.00
    2026-09-30,09:24:50,1234,Internal Transfer,Destination,1000.00

    skip 1
    fields date, time, account_number, type, side, amount
    if,let:account
    %account_number 1234,joint
    %account_number 5678,personal

    account1 assets:bank:%{account}
    amount1 %amount

    # A transfer between our own accounts is two records with the same date
    # and time: the Source becomes posting 1 and its Destination posting 2.
    if %side Source
      pair %date %time

    # Only a Source that found its Destination has row 2 fields.
    if %side_2 Destination
      description transfer to %{to}
      account2 assets:bank:%{to}
      amount2 %amount_2
    if,let:to
    %account_number_2 1234,joint
    %account_number_2 5678,personal

    # A Destination without a Source in the file came from an account that
    # is not in the export.
    if %side Destination
      description contribution from partner
      account2 equity:contributions:partner

    $ hledgers -f bank.csv print
    2026-09-30 transfer to joint
        assets:bank:personal                       -1000.00
        assets:bank:joint                           1000.00

    2026-09-30 contribution from partner
        assets:bank:joint                           1000.00
        equity:contributions:partner               -1000.00

`tests/rules/pair.test` has more examples. Limits: the key is compared as
text, so a field in it must be written the same way in both records; and a
match group (`\1`) in the key is empty on the partner's side, whose record
the block did not match.

## Dotted commodity symbols

In a commodity symbol written without quotes, hledgers reads a `.` as part
of the symbol when a symbol character comes before it and a letter after it,
so tickers such as `VEQT.TO` and `BRK.B` need no quotes, in amounts, costs
and directives:

    commodity BRK.B 1,000.00

    P 2026-01-02 VEQT.TO 45.10 CAD

    2026-01-05 buy
        assets:broker            10 VEQT.TO @ 45.00 CAD
        assets:cash         -450.00 CAD

A `.` before a digit still begins the number, as in hledger: `$.50` and
`EUR.50` are 0.50 dollars and euros. A symbol can not begin with a `.`, and
one with a `.` before anything but a letter, such as `A.` or `A.5`, still
needs quotes. Quoted symbols are read as before. The argument of an
`amt:`, `change:` or `balance:` query reads a symbol the same way, so
`balance:'>10 VEQT.TO'` works, where hledger needs the quotes. Symbols are written as
they are read, without quotes when they read back without them, so
`"VEQT.TO"` is printed as `VEQT.TO` where hledger keeps the quotes.

hledger does not read these symbols without quotes: it refuses a journal
that uses them, except in the amount of a `P` or `D` directive, where it
reads `10 VEQT.TO` as `10 VEQT` and ignores the rest of the line. A journal
kept for both should quote its dotted symbols; hledgers' own output
(`print`, `close`) leaves them unquoted. `print -O ledger` quotes them as
hledger does, for Ledger, though not in the directives that `--export`
copies as written. `tests/rules/dotted-symbols.test` has more examples.

## Prices fetched by `get`

Without a `prices/getprices` helper script, `get` (and `import --get`)
fetches the market prices of the commodities held itself, from Yahoo
Finance, or from the European Central Bank or Coinbase for the pairs a tag
names, and merges them into the files `prices/COMMODITY.prices` as it
merges a helper's output. With the script, it runs the script, as hledger
does. Nothing needs declaring for the usual case:

    commodity $ ; price: CAD base

    2026-10-01 buy
        assets:broker      10 XIU.TO @ $50
        assets:cash      $-500

    2026-10-02 usd
        assets:usd        100 usd @ $1.40
        assets:cash      $-140

    2026-10-05 btc
        assets:crypto     0.001 btc @ 72000 usd
        assets:usd        -72 usd

    $ hledgers -f DIR/main.journal get --prices
    running: yahoo XIU.TO 2026-09-24..2026-11-11 >DIR/prices/XIU.TO.prices
    wrote DIR/prices/XIU.TO.prices (existing 0, added 34)
    running: yahoo BTC 2026-09-28..2026-11-11 >DIR/prices/btc.prices
    running: yahoo BTC-USD 2026-09-28..2026-11-11 >DIR/prices/btc.prices
    wrote DIR/prices/btc.prices (existing 0, added 45)
    running: yahoo USDCAD=X 2026-09-25..2026-11-11 >DIR/prices/usd.prices
    wrote DIR/prices/usd.prices (existing 0, added 34)

The commodities fetched are those with a non-zero balance in some asset or
liability account, other than the base currency, and then the commodities
they are priced in, and so on: btc, priced in usd, brings usd, priced in
`$`. The base currency is the commodity tagged `CODE base` (below), or else
the commodity most used in postings and their costs: unlike hledger's
guess, this one does not count the P directives, so that the prices
fetched can not change it. Tagging it is recommended, as the guess follows
the postings: where usd is used more than `$`, usd is the guess. A
commodity is priced in the commodity of its latest price in the journal,
declared or implied by a cost, or else in the base currency; it is the
base currency if its market code is the base currency's. Its prices are
wanted from 7 days before its first posting, or before that of a commodity
priced in it, to yesterday, for completed days only. Only the days missing
are asked for, those with no P directive for the commodity in its quote in
the journal or the price file, and of them only runs longer than 7 days or
reaching yesterday: a weekend or holiday is not asked for again.

A commodity's market code is the code of its `price:` tag, or else its ISO
4217 code or symbol, uppercased (`$` is USD, btc BTC). The Yahoo tickers
tried, in turn, are the FX pair of two currencies (`USDCAD=X`), the market
code (`XIU.TO`), and, when the quote is a currency, the pair a
cryptocurrency is quoted as (`BTC-USD`). A ticker must pass two checks:
Yahoo must quote it in the currency of the quote's market code, and of the
journal's prices of the commodity in its quote (P directives, costs, and
the price file's) and the closes fetched, the price and close nearest in
time, if within 7 days of each other, must be within half and double of
each other. The first ticker that passes both is used: above, `BTC`, an
exchange-traded fund near 33 USD, fails the second, and `BTC-USD` is used.
With no journal price within 7 days, two currencies' FX pair is used, and
otherwise the only ticker that Yahoo quotes in the quote's currency.
Otherwise the commodity is skipped with a warning saying what Yahoo has and
the tags that settle it:

    Warning: XIU.TO: Yahoo quotes XIU.TO in CAD but $ is taken as USD; Yahoo has no XIU.TO-USD; if $ is CAD, declare: commodity $ ; price: CAD; or to fetch it in CAD, declare: commodity XIU.TO ; price: yahoo XIU.TO QUOTE, QUOTE being your commodity for CAD

A `price:` tag on a commodity directive overrides. One word names the
commodity's market code: `commodity $ ; price: CAD` makes `$` the Canadian
dollar. Two words, `CODE base`, name it too and make the commodity the base
currency, whatever the guess: `commodity $ ; price: CAD base`. Three words,
`SOURCE TICKER QUOTE`, name a ticker and the commodity its prices are in,
used without the checks: `commodity VEQT ; price: yahoo VEQT.TO $`.
Several three-word tags, separated by commas, are several prices to fetch,
each in a different commodity: `commodity btc ; price: yahoo BTC-USD usd,
price: yahoo BTC-CAD $`. The sources are `yahoo`, `ecb` and `coinbase`. A
malformed tag (two words other than `CODE base`, more than three, an
unknown source, an `ecb` ticker that is not a pair, a `coinbase` one that
is not a product id) or a conflicting one (a second tag with a market
code, two in the same quote, a three-word one on the commodity tagged
`base`, a second commodity tagged `base`) is an error before anything is
fetched.

`ecb` fetches the euro reference rates of the European Central Bank, and
only for a three-word tag: nothing is inferred to it. Its ticker is a pair
of currency codes, `A-B`, the price of 1 A in B: `commodity usd ; price:
ecb USD-CAD $`. With EUR as A, the price is B's rate as published (ECB's
rates are units of a currency for 1 euro); otherwise it is B's rate over
A's on the days both have one (with EUR as B, one over A's), rounded to six
significant digits, with no trailing zeros. A reference rate is final when
it is published, around 16:00 CET, so the days wanted from ECB reach today
rather than yesterday; a run before publication asks for today, gets
nothing, and asks again on the next run. Each run of days is one request,
for the currencies of the pair other than the euro.

`coinbase` fetches the daily candles of Coinbase Exchange, also only for a
three-word tag. Its ticker is a product id, `A-B`, the price of 1 A in B:
`commodity btc ; price: coinbase BTC-USD usd`. The price of a day is the
close of its candle, the UTC day's, written as Coinbase gives it
(`P 2026-11-11 btc 73927.63 usd`). The days wanted end yesterday, as
Yahoo's, and a candle not over, today's in UTC, is left out: ahead of
UTC, yesterday's is not over until midnight UTC, and a run before then
gets no price for it and asks again on the next run. Coinbase refuses a
request spanning more than 300 days, so a longer run of days is asked for
in requests of 300 days and one of the rest, each shown as it is made:

    running: coinbase BTC-USD 2025-05-27..2026-03-22 >DIR/prices/btc.prices
    running: coinbase BTC-USD 2026-03-23..2026-11-11 >DIR/prices/btc.prices
    wrote DIR/prices/btc.prices (existing 0, added 534)

A commodity that fails is a warning, and the others go on; the exit status
stays 0, as with a helper script. Each file is written as soon as its
prices are in, so a run that stops is resumed by the next. A rerun asks
only for what is missing, and never changes a price already written: the
file's prices win, as in merging. The journal sees the prices once it has
`include prices/*.prices`, a line to add once a price file exists, since an
include glob that matches nothing is an error, as in hledger. Prices keep
the decimals fetched (Yahoo's single-precision numbers are written in their
shortest form, such as `$54.82` or `$1.41548`), and hledger counts the
decimals of P directives in a commodity's display style, so a format on
the commodity directive, such as `commodity $1,000.00 ; price: CAD`, keeps
reports as they were.

Fetching sends Yahoo (query1.finance.yahoo.com) the tickers of the
commodities held and the dates wanted, ECB (data-api.ecb.europa.eu) the
currency codes of the pairs tagged and the dates wanted, and Coinbase
(api.exchange.coinbase.com) the product ids tagged and the dates wanted,
with the User-Agent `hledgers/VERSION`, and nothing else from the
journal; requests are made one after another, with no retries, and give
up after 120 seconds. Yahoo's certificate chain is signed with RSA,
which HTTPS verifies through the pure-Rust rsa crate.

Limits: a run of days that Yahoo has nothing for (before a listing, a long
trading halt, a weekend or holiday just before today) is asked for again on
each run, a request for each ticker tried, and so is a run that ECB has
nothing for (before 1999, when its rates begin, or a weekend or holiday up
to today, ECB publishing no rates on those days), and one that Coinbase
has nothing for (before the product was listed), a request for each 300
days of it; ECB has rates for about thirty currencies only, and a pair
with another is a warning; Yahoo's prices are adjusted for later splits,
so prices fetched after a split do not match the quantities held before
it, while prices written earlier are kept; Yahoo quotes London shares in
pence (`GBp`), which the currency check refuses, though a three-word tag
fetches them, in pence; only the currencies of hledger's table of symbols
and codes are recognised as currencies, so no FX pair is tried for others
(such as AED); and `get` takes no `--today`, as in hledger (`import --get`
does). `tests/rules/get-prices.test` has more examples.

## Additions to reports and checks

These are not in hledger. `check`, `aregister` with a report interval, and
text charts differ from hledger's as described; the others are options,
without which the output is hledger's.

`roi --bracket=LO,HI` looks for the IRR between LO and HI percent a year,
instead of between -100 and 999900
([hledger #1331](https://github.com/hledgerorg/hledger/issues/1331)). A
large gain over a few days is an annual rate beyond that, which shows as
`error`; `--bracket=-100,10000000` finds it. An IRR outside the range given
is an error that names the range.

`roi --multiples` adds columns
([hledger #2750](https://github.com/hledgerorg/hledger/issues/2750)):

- `IRR/period`, the IRR compounded over the period's length, as
  `TWR/period` is to `TWR/year`; the annual IRR is headed `IRR/year` beside
  it.
- `Contributed` and `Distributed`, what was put in and what was taken out,
  which `Cashflow` nets. A transaction's flows on one day count as one or
  the other, by their sum.
- `DPI`, `RVPI` and `TVPI`: what was taken out, the value at the end, and
  both together, each divided by what was put in, shown as `0.30x`. They
  describe an investment since its inception, so a row has them only if the
  investment is worth nothing at its start and something was put in; the row
  of a later period leaves them blank, and the `Total` row has them when the
  report starts before the investment does.

`check` reports every problem the checks it names find, each as an error of
its own, where hledger stops at the first
([hledger #2203](https://github.com/hledgerorg/hledger/issues/2203)):
`accounts`, `commodities`, `payees` and `tags` report each undeclared name
where it first appears, `recentassertions` each account, `uniqueleafnames`
each leaf name, and every assert rule given as an argument that fails is
reported. The checks made as the journal is read (the basic ones,
`balanced`, `ordereddates`) and `--strict` still stop at the first problem.
With one problem the output is hledger's.

`aregister` with a report interval (`-M`, `-Q`, `-p 'weekly'`...) shows a
line per report period that has transactions, as `register` shows summary
postings, where hledger ignores the interval
([hledger #1937](https://github.com/hledgerorg/hledger/issues/1937)):

    $ hledgers areg checking -M
    Transactions in assets:bank:checking and subaccounts:
    2024-12   eq:opening                                         $1000         $1000
    2025-01   in:salary, ex:food, ex:rent                        $1150         $2150
    2025-02   ex:food, as:ba:savings                             $-170         $1980

A line has the period, the other accounts of its transactions, the period's
change and the balance at its end. `--empty` also shows the periods with no
transactions; `--average` is the running average of the periods' changes;
`change:` and `balance:` terms test a period's change and the balance at its
end. As csv, html or json a line has the date its period starts on (the
period, with `--period-titles=dates`) and no transaction number, code or
description; a chart has a point per period.

`--median` adds a row median column to the multi-period reports of
`balance`, `balancesheet`, `balancesheetequity`, `cashflow` and
`incomestatement`, after the total and the average
([hledger #1956](https://github.com/hledgerorg/hledger/issues/1956)). A
row's median is the middle one of its periods' amounts in order, or of an
even number, the mean of the two middle ones, each commodity apart, a period
without it counting as zero: one large amount moves it less than the
average. It is the median of what the row shows (ending balances with `-H`,
percentages with `-%`), and in a budget report, the medians of the amounts
and of the goals. It shows as text, csv, tsv, html and fods; json and charts
do not have it, and `-S` does not sort by it.

`--chart` as text shows an axis as the last row below the bars:

    $ hledgers bal -M expenses --chart -w 60
    Balance changes in 2024Q1:

    Jan  $1234.50  █████████████████▏
    Feb  $3250.00  █████████████████████████████████████████████
    Mar   $800.00  ███████████▏
                 0└───────────1k┴───────────2k┴───────────3k┴───

A tick mark is under the last cell of a bar of its value, and the value is
left of it, in thousands (k), millions (M), billions (G) and so on. The
ticks are at multiples of 1, 2 or 5 times a power of ten, as many as there
is room for. A chart with a panel per commodity has an axis for each; a
chart where everything is zero has none, nor does `activity`.

`tests/rules/roi-options.test`, `check-all.test`, `aregister-interval.test`,
`median.test` and `chart-axis.test` have examples of each.

## Licence

GPL-3.0-or-later, the same as hledger, from which this is derived
(hledger is copyright Simon Michael and contributors). See `LICENSE`.
