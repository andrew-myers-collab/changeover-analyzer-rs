# Golden files

Each line of `cases.txt` is one case: `name|expected exit code|arguments`. The arguments are
separated by single spaces and use paths relative to the root of this repository.

- `<name>.out` is the standard output of the original Python tool `changeover-analyzer` for that case.
- `<name>.err` is its standard error (empty for most cases).
- `demo.out` is the output of the demo of the original (`python demo.py`).
- `inputs/` holds the extra synthetic inputs: an edge case set (`edge_*.csv`), a planted defect set
  (`defect_*.csv`) and two rules files. The main sample files are in `samples/`.

The files were made by running the original on this computer with
`python tools/make_golden.py PATH/TO/changeover-analyzer`. No expected value was written by hand.
`tests/golden.rs` runs each case through the port and compares stdout, stderr and the exit code.
