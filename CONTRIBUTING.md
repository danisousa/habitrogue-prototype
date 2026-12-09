# Contributing to habitrogue

Thanks for your interest. This guide explains how to propose a change so that your time is not wasted. The reasons behind these rules are in [ADR 0004](docs/adr/0004-open-source-license-issue-first-and-ai-policy.md).

## Start with an issue

Open an issue before writing code, and wait until it is accepted. A pull request for work without an accepted issue may be closed.

Two exceptions go straight to a pull request:

- typos and wording fixes in docs or code;
- trivial bugs whose fix is obvious and small.

## Labels

- `needs-triage`: new, not looked at yet.
- `needs-info`: waiting on the reporter.
- `ready-for-agent` / `ready-for-human`: accepted and specified well enough to implement.
- `wontfix`: will not be done.
- `help wanted`: the maintainer would like someone else to take it. Issues without this label are reserved for the maintainer; ask in the issue if you want one.
- `good first issue`: a good entry point if you are new to the codebase.

Comment on an issue before you start, so two people do not work on the same thing.

## Local checks

CI runs these on every pull request. Run them before you push:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests go through the public `Game` API. Domain terms follow [GLOSSARY.md](GLOSSARY.md), and code conventions are in [AGENTS.md](AGENTS.md).

## Pull request titles

Pull requests are squash-merged, so the title becomes the commit on `main`. It must follow [Conventional Commits](https://www.conventionalcommits.org/): a type, an optional scope and a short summary, for example `feat: add Quest sizes` or `fix(calendar): keep the 04:00 boundary`. A CI check rejects titles without a type.

Link the issue in the description with `Closes #N`.

## AI-assisted contributions

You may use coding agents and other AI tools. If you do:

- **Disclose it** with the AI checkbox in the pull request template, naming the tool.
- **Understand it.** You must be able to explain every change and answer review questions yourself.
- **Test it.** Run the local checks and try the change in the game.

Pull requests that do not meet these rules, including low-effort generated ones, may be closed without a detailed review.

## License

By contributing, you agree that your contributions are dual licensed under `MIT OR Apache-2.0`, as described in the [README](README.md#license). There is no CLA.
