# umarete

A simulation of life, adaptation and reproduction.

Sims carry Mendelian genes, forage, pair up, have children and die. Tribes elect
chiefs, chiefs decide how food is shared, and ambitious sims fight for the seat.
Run it many times and watch which individual and cultural traits win out.

See [DESIGN.md](DESIGN.md) for how the simulation works.

## Getting started

### Prerequisites

Rust (stable). With [mise](https://mise.jdx.dev): `mise install` in this folder.
Otherwise install it with [rustup](https://rustup.rs).

### Running

```
cargo run --release
```

This runs 20 founding hunter-gatherers on an 8×8 grid of land for 100 years with the defaults and prints a report. Useful options:

```
cargo run --release -- --help

# A bigger world for longer
cargo run --release -- --capacity 3000 --grid 16 --population 50 --years 2000

# Compare every election method, 100 runs each (in parallel), saving yearly data
cargo run --release -- --election all --runs 100 --years 500 --csv runs.csv

# Experiments: force a food policy, turn off challenges
cargo run --release -- --policy need --no-challenges
```

Runs are reproducible: the same `--seed` gives the same result.

### Tests

```
cargo test
```

The original 2019 Python version is kept in [`legacy/`](legacy/).

## Contributing

Please read [CONTRIBUTING.md](CONTRIBUTING.md) for details on the process for submitting pull requests.

## Authors

* **Emanuel Neves** - *Owner* - [emanueln](https://github.com/emanueln)

See also the list of [contributors](https://github.com/emanueln/umarete/graphs/contributors) who participated in this project.

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details
