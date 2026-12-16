# tpch

An experimental [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension that generates the tables of TPC-H.
Every table has a table function, e.g. `tpch_lineitem(sf)` returns the line items of a scale factor.

```
bazel build //:tpch   # bazel-bin/tpch.wasm
bazel test //...
```

`dbdcx.toml` declares the extension: its title, description, version, functions and examples, which the build writes
into the file. A tag `v<version>` of it publishes the file, signed with an attestation of GitHub, in the release of the
tag as `dbdcx-tpch-wasm32-wasip1.wasm`. Every commit of main has the file too, unsigned, as an artifact of its run of the
workflow Build. Both workflows are that of the SDK (`.github/workflows/extension.yml`).
