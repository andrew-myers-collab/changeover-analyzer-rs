# changeover-analyzer-rs

[![ci](https://github.com/andrew-myers-collab/changeover-analyzer-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/andrew-myers-collab/changeover-analyzer-rs/actions/workflows/ci.yml)

A Rust port of the Python tool `changeover-analyzer`. Same rules, same rule IDs, same rounding, same exit codes, same results on the same synthetic data.

## Problem statement

A changeover is often logged as one total number, so nobody can see which steps run while the line is stopped, which of them could run before the stop, and which product pairs cost the most. This tool reads an event log and a step log. It splits every step into internal time (line stopped) and external time (line running), lists internal steps that are candidates to move outside the stop, ranks the loss per product pair as a Pareto list, and compares a "before" period with an "after" period. Rust stable, edition 2021, no crates.

## Quick start

```
cargo run --quiet -- demo
cargo run --quiet -- summary --events samples/events.csv --steps samples/steps.csv
cargo test
```

Commands (all take `--events FILE --steps FILE [--format text|json|csv] [--rules RULES.json]`):

| Command | What it prints |
| --- | --- |
| `check [--strict]` | Data findings CO001 to CO009. Exit 2 on an error; with `--strict` exit 1 on a warning. |
| `summary [--line L]` | One row per event: total, internal, external, unassigned, movable, projected. Then a TOTAL row. |
| `candidates [--min-minutes 1.0]` | One row per internal step that is a candidate to move outside the stop. |
| `pareto [--by pair\|category]` | Loss ranking with share and cumulative share. |
| `compare (--split YYYY-MM-DD \| --before LABEL --after LABEL)` | Median per pair and overall, before and after. |
| `demo` | Runs pareto, candidates and compare on `samples/` and prints a 3-part report. |

Exit codes: 0 done; 1 only for `check --strict` with a warning; 2 input error (bad file, or a CO001 to CO004 error) or usage error. Data warnings never change the exit code of a report command. The demo exits 0.

## Input files

`events.csv`: `event_id` (unique), `line`, `from_product`, `to_product`, `stop_at` (last good part of the old product), `first_good_at` (first good part of the new product), `period` (optional label).

`steps.csv`: `event_id`, `step_id` (unique in the event), `step_name`, `category`, `start`, `end`, `movable` (optional: `yes`, `no`, or empty).

Date-time format: `YYYY-MM-DDTHH:MM[:SS]`, local time, no time zone. Categories: `prepare`, `transport`, `remove`, `mount`, `adjust`, `trial`, `clean`, `inspect`, `wait`, `other`.

Rules file (JSON, all keys optional): `{"external_categories":["prepare","transport"],"adjust_share_pct":40,"gap_warn_min":2.0,"window_pad_h":4}`.

## How time is split

1. The stop window is W = [stop_at, first_good_at). Changeover time C = first_good_at - stop_at.
2. Step internal = length of [start, end) inside W. External = step length - internal.
3. Covered = length of the union of all step intervals inside W. Unassigned = C - covered, never below 0.
4. If steps overlap in time (parallel work), the internal sum is larger than covered. Overlap = internal sum - covered. The `summary` footer shows both.
5. Movable = sum of internal minutes of candidate steps (CO010, CO011). Projected = C - movable, minimum 0. Projected is arithmetic, not a forecast.

Worked example (a test checks it): stop 08:00, first good part 08:40; S1 prepare 07:50-08:10, S2 remove 08:10-08:20, S3 mount 08:20-08:30, S4 trial 08:32-08:40. C 40.0; internal S1 10.0, S2 10.0, S3 10.0, S4 8.0; external S1 10.0; covered 38.0; unassigned 2.0; movable 10.0 (CO010 on S1); projected 30.0.

## Findings

| ID | Severity | Meaning |
| --- | --- | --- |
| CO001 | error | Missing file, missing column, unparseable date-time, empty key, or bad `movable` value |
| CO002 | error | Duplicate `event_id`, or duplicate `step_id` in one event |
| CO003 | error | `first_good_at <= stop_at`, or a step with `end < start` |
| CO004 | error | A step names an unknown event |
| CO005 | warning | Event with no steps |
| CO006 | warning | Step fully outside [stop_at - pad, first_good_at + pad] |
| CO007 | warning | Unknown category (used as `other`) |
| CO010 | info | Internal step in an external category (default `prepare`, `transport`): move outside the stop |
| CO011 | info | Internal step with `movable = yes` |
| CO012 | warning | `wait` step with internal time: waiting inside the stop |
| CO013 | info | `adjust` + `trial` internal minutes above `adjust_share_pct` percent of C |
| CO014 | warning | Unassigned time above `gap_warn_min` |

CO008 and CO009 are reserved and not used. A step with `movable = no` does not fire CO010. A step gets one candidate finding: CO010 is tested before CO011. `check` prints CO001 to CO009; CO010 to CO014 appear in `summary` (text, except CO010 and CO011), in `candidates`, and in the `findings` list of every JSON output.

`pareto` key is `from>to` (loss = changeover minutes C) or a category (loss = internal minutes). Rows sort by loss descending, then key. `compare` puts events into "before" and "after" by `--split` (`stop_at` before the date is "before") or by the `period` label. Delta = median after - median before. Change % is blank when the before median is 0. A group with no events shows `-`. The flag `low n` shows when either group has fewer than 3 events.

## Sample output

`cargo run --quiet -- demo` must print exactly `golden/demo.out`, the real output of the original demo (the test `golden_demo` checks this):

```
1. Top 5 product pairs by changeover loss
key            events  loss_min  mean_min  share_%  cum_%
DEMO-C>DEMO-A       7     569.0      81.3     21.6   21.6
DEMO-A>DEMO-B       7     466.0      66.6     17.7   39.4
DEMO-B>DEMO-C       7     420.0      60.0     16.0   55.3
DEMO-D>DEMO-B       6     420.0      70.0     16.0   71.3
DEMO-C>DEMO-D       7     392.0      56.0     14.9   86.2

2. Candidate steps to move outside the stop (largest 8 of 51)
event_id  step_id  step_name               category  internal_min  rule_id
CO-0001   S1       Get tools and material  prepare           14.0  CO010
CO-0011   S1       Get tools and material  prepare           14.0  CO010
...
total movable: 496.0 min in 51 steps

3. Before and after
key            n_before  median_before  n_after  median_after  delta_min  change_%  low_n
DEMO-A>DEMO-B         4           79.5        3          49.0      -30.5     -38.4
...
overall              20           72.0       20          50.0      -22.0     -30.6
overall: median 72.0 -> 50.0 min (-30.6 %)
```

`summary` on the sample files ends with the planted findings:

```
CO012 warning CO-0007 S4 waiting inside the stop
CO014 warning CO-0012 - unassigned time 6.0 min
CO013 info CO-0019 - adjustment loss high
```

## Design notes

- Modules: `readers` (CSV in, CO001 to CO004), `timeparse` (date-time input), `analysis` (time split, rules, Pareto, compare), `report` (text, JSON, CSV out), `rules` (rules file), `cli` (options and commands). `run(args)` returns the exit code and the stdout and stderr text, so the tests call it without a child process.
- No crates. A small CSV reader (quotes, doubled quotes, CR/LF), a small JSON reader for the rules file, and a JSON writer with sorted keys and an indent of 2 are in the source.
- Times are whole seconds from 1970-01-01 in `i64`. Sums and minutes are `f64` and are added in the same order as the original, so the sums are bit-equal.
- Rounding to one decimal uses the exact decimal value of the `f64`; an exact half goes to the even digit. This gives the same digits as the original.
- Report rows are `BTreeMap<String, Val>`, so the JSON keys come out sorted, as in the original.
- The stop window is the source of truth. Parallel work is not hidden: internal minutes are summed per step, covered time is the union, and the difference is shown as overlap. `compare` uses medians, `pareto` shows mean and median side by side.

## Differences from the original

- The original has no HTML or SVG output, so nothing of that kind is left out. All commands, options, rule IDs (CO001 to CO014), messages and exit codes are ported.
- `tools/gen_samples.py` (the sample data generator of the original) is not ported. The port uses copies of the generated sample files in `samples/`.
- Usage error text (stderr) and `--help` text differ from the Python argparse text. The exit code (2 for a usage error, 0 for help) is the same.
- A CSV or rules file that is not valid UTF-8: the original stops with a Python traceback; the port gives CO001.
- A rules file error other than "file not found" or a JSON syntax error can have other wording after "cannot use rules file:". Rare JSON syntax errors (for example a bad `\u` escape) can have other wording.
- Option abbreviation follows argparse for unique prefixes (`--ev` for `--events`); the help and error texts for an ambiguous prefix differ.
- `demo` finds `samples/` from the package folder at build time.

## Limits

Out of scope (as in the original): time zones and daylight-saving changes (local times only, no time zone is accepted); live machine or MES data; video or stopwatch capture; operator names and per-operator analysis; parallel crew balancing; changeover sequence optimization; cost in money; charts; significance tests; a recommended standard work document. A candidate step is a rule match, not a decision. Movable minutes add up per step, so parallel candidate steps count twice.

## References

- Shingo, S., "A Revolution in Manufacturing: The SMED System", Productivity Press, 1985 (English edition). Source of the internal and external setup terms.
- ISO 22400-2:2014 with Amd 1:2017, context for setup time (no newer edition found at the time of writing; not confirmed on iso.org). The tool does not calculate its KPIs.
- ISO 8601-1:2019, date and time format of the input.

All data is synthetic.

## License

MIT. See `LICENSE`.
