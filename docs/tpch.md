# tpch

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension that generates the tables of TPC-H, like `dbgen` in
DuckDB. The rows come from [tpchgen](https://github.com/datafusion-contrib/tpcgen-rs), a port of dbgen, and are generated
in parallel.

DuckDB's `CALL dbgen(sf = 1)` creates the tables. Extensions cannot create tables, so every table has a function:

```sql
CREATE TABLE lineitem AS SELECT * FROM tpch_lineitem(1);
```

The functions are `tpch_customer`, `tpch_lineitem`, `tpch_nation`, `tpch_orders`, `tpch_part`, `tpch_partsupp`,
`tpch_region` and `tpch_supplier`.

## Arguments

`tpch_lineitem(sf)` or `tpch_lineitem(sf, children, step)`, with constants:

| Argument | |
| --- | --- |
| `sf` | The scale factor, from 0.001 to 100000. 0 has the columns without rows |
| `children`, `step` | Generate only one of `children` parts of the table, `step` from 0. The parts together have every row once |

`tpch_nation` and `tpch_region` have the same rows for every scale factor, all of them in step 0.

## Types

Keys are BigInt, those of nations and regions Integer. Amounts are Numeric(15, 2), dates Date, strings Varchar. No column
is nullable.

## Memory

dbgen takes its comments from 300 MiB of random text. The first call in a runtime generates it, without yielding, and the
runtime keeps it. The module declares at most 512 MiB of memory: **hosts with the default limit of 64 MiB have to raise
it** for this extension.

Every local has an output of at most 2 MiB in memory. At most 32 locals of a call generate rows; if the host creates more,
the others do nothing.

## Build and test

```
bazel build -c opt //:tpch   # bazel-bin/tpch.wasm
bazel test //...
```

`dbgen_test` compares every table with the text output of tpchgen. `bazel run @dbdcx//bazel:rustfmt` formats the code.

The SDK is pinned to a commit in `MODULE.bazel`, and its action `install-webkit-libraries` to the same one in
`.github/workflows/test.yml`. To build against a local checkout, add this to `.bazelrc.user`, which git ignores:

```
common --override_module=dbdcx=/absolute/path/to/dbdc-extension-sdk
```
