---
type: gotcha
title: A cargo test filter that matches nothing still passes
description: Acceptance-test Run commands must check that exactly one test ran.
---

# A cargo test filter that matches nothing still passes

`cargo test <filter>` exits 0 when the filter matches no test ("0 passed"). An acceptance-test Run command built on a filter therefore passes before the test exists, which gives a false red step (`verify.py red`) and a false green after a rename.

Pipe the run through a check for exactly one test:

```sh
cargo test --bin bloatwatch linux_menu::tests::<name> -- --exact | grep "test result: ok. 1 passed"
```

`swift test --filter` and `dotnet test --filter` behave the same way: check the count they print.
