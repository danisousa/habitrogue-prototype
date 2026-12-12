# habitrogue

A terminal companion game for people in software. Your real-life Habits and one-off Quests pay Gold that powers a weekly roguelike Run, and the work you finish with your coding agent feeds XP to a Pet that grows alongside your Hero. A daily session takes a few minutes, and losing never takes away what you earned.

pi is the first supported coding agent harness: a small pi extension reports finished Pi tasks to the game. Integrations with other harnesses are welcome later; open an issue to propose one.

## Status

Early development. Today you can add Habits and mark them done; Quests, Runs, the Pet and the pi extension are still being built. The game's vocabulary lives in [GLOSSARY.md](GLOSSARY.md) and its design decisions in [docs/adr/](docs/adr/).

## Build and run

You need a stable Rust toolchain ([rustup](https://rustup.rs)) that supports the 2024 edition.

```sh
git clone https://github.com/danisousa/habitrogue-prototype.git
cd habitrogue-prototype
cargo run --release
```

The game keeps its data in `~/.local/share/habitrogue/`.

## Install the pi extension

The extension in [`pi-habitrogue/`](pi-habitrogue/) reports each finished pi run to the game by appending one line to `~/.local/share/habitrogue/inbox.jsonl`. It works while the game is closed and never blocks or breaks pi. From the repository root:

```sh
pi install ./pi-habitrogue
```

Then restart pi, or run `/reload` in an open session. Check it with `pi list`; remove it with `pi remove ./pi-habitrogue`.

To run its tests you need Node.js 22.18 or newer:

```sh
cd pi-habitrogue
npm test
```

## Platforms

macOS and Linux, in any modern terminal. CI runs on Linux. Windows is not supported yet.

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first: anything beyond a typo or a trivial bug starts with an issue. Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
