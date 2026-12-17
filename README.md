<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="misc/logo/banner-dark-theme.svg">
    <img src="misc/logo/banner-light-theme.svg" alt="Database.com Extensions" width="220">
  </picture>
</p>
<p align="center"><strong>TPC-H</strong></p>

---

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension that generates the tables of TPC-H, one table function
each, e.g. `tpch_lineitem(sf)`. [More](docs/tpch.md).

```sh
bazel build //:tpch   # bazel-bin/tpch.wasm
bazel test //...
```

`dbdcx.yaml` declares the extension. A tag `v<version>` publishes a signed release, with the workflow of the SDK.
