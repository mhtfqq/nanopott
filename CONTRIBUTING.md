# Contributing

Bug reports and pull requests are welcome. For a bug, please include your system, the steps, and what you expected.

## Set up

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22 or newer, and [pnpm](https://pnpm.io).

```bash
pnpm install
pnpm tauri dev    # the desktop app
pnpm dev          # only the UI, in a browser with sample data
```

Set `NANOPOTT_DATA_DIR` to an empty folder while testing, so that your own settings and marks stay as they are.

## Checks

Run these before you open a pull request. CI runs the same ones, and a production build, on Windows and macOS.

```bash
pnpm build        # first: the desktop crate needs the result. Also checks the types
pnpm lint
pnpm test
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Rules

- **Never risk an original photo.** Nothing may delete, move or replace one.
- A bug fix comes with a test that fails without it. Data-safety tests are in `crates/nanopott-core/tests/regressions.rs`.
- Archives of format version 1 must stay readable. See [Archive format](docs/archive-format.md).
- Put logic in `nanopott-core` or in plain TypeScript, not in components.
- Every text in the UI needs English and Indonesian.
- Code, comments and documentation are in English.

[Architecture](docs/architecture.md) explains where things are.
