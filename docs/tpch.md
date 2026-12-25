# tpch

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension that generates the tables of TPC-H, like `dbgen` in
DuckDB. The rows come from [tpchgen](https://github.com/datafusion-contrib/tpcgen-rs), a port of dbgen, and are
generated in parallel.

DuckDB's `CALL dbgen(sf = 1)` creates the tables. Extensions cannot create tables, so every table has a function:

```sql
CREATE TABLE lineitem AS SELECT * FROM tpch_lineitem(1);
```

The functions are `tpch_customer`, `tpch_lineitem`, `tpch_nation`, `tpch_orders`, `tpch_part`, `tpch_partsupp`,
`tpch_region` and `tpch_supplier`.

## Arguments

`tpch_lineitem(sf)` or `tpch_lineitem(sf, children, step)`, with constants:

| Argument | Type | |
| --- | --- | --- |
| `sf` | Double | The scale factor, from 0.001 to 100000. 0 has the columns without rows |
| `children`, `step` | Integer | Generate only one of `children` parts of the table, `step` from 0. The parts together have every row once |

E.g. `tpch_lineitem(0.01, 4, 0)` is the first quarter of the line items of scale factor 0.01. Numbers of other types
convert, e.g. `1` for `sf`; text does not.

`tpch_nation` and `tpch_region` have the same rows for every scale factor, all of them in step 0.

## Types

Keys are BigInt, those of nations and regions Integer. Amounts are Numeric(15, 2), dates Date, strings Varchar. No
column is nullable.

## Memory

dbgen takes its comments from 300 MiB of random text. The first worker on an instance generates it, without yielding,
and the instance keeps it. Instances that share a memory also share the text. The module declares at most 512 MiB of
memory: **hosts with the default limit of 64 MiB have to raise it** for this extension.

A table function yields work once, with a morsel for each part. Every worker has an output of at most 2 MiB in memory.
The host decides how many there are.

## Log

Events for the log of the host, for those who run it. The host adds the call, so the table, and the time.

| Topic | Level | JSON |
| --- | --- | --- |
| `generating` | info | `scale_factor`, `parts`, `first_part`, `of`: the parts of the table that the call generates |
| `part-generated` | trace | `part`, `rows` |

## Build and test

```
bazel build -c opt //:tpch   # bazel-bin/tpch.wasm
bazel test //...
```

`bazel test //:hyper_test_chromium` runs SQL on the extension in Hyper, with the hyperdb-wasm of the SDK.

`bazel test //:dbgen_test` runs the compiled extension with `dbdcx-driver` and compares every table with the text
output of tpchgen. The tests share a four-instance session to reuse the cached comment text.
The driver schedules up to 64 workers on those instances.

`bazel run @dbdcx//bazel:rustfmt` formats the code.

Keep the SDK commit in `MODULE.bazel`, `.github/workflows/build.yml` and `.github/workflows/release.yml` in sync.
To build against a local checkout, add this to `.bazelrc.user`, which git ignores:

```
common --override_module=dbdcx=/absolute/path/to/dbdc-extension-sdk
```
