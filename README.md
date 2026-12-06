# tpch

An experimental [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension that generates the tables of TPC-H.
Every table has a table function, e.g. `tpch_lineitem(sf)` returns the line items of a scale factor.

```
bazel build //:tpch   # bazel-bin/tpch.wasm
bazel test //...
```
