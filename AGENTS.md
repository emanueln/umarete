# Agent Guidelines for `umarete`

## Simulation Budget & Runtime Limits (Strict)

Long simulation runs burn huge wall-clock time if left unchecked. Follow these hard limits unless the user explicitly asks for a longer or larger run:

- **Total measurement budget per task: ≤ 5 minutes wall clock.** Never queue multi-thousand-year full-size calibration batches (e.g., 7 worlds × 2,600–3,400 years). If a batch will exceed 5 minutes, shrink the grid, reduce years, or cut seed count.
- **Develop and tune on small worlds first:** `--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2` (400–700 years). Once farming takes hold these grow to a few thousand people, so a 400-year run takes a minute or two; run several seeds in parallel rather than one long batch.
- **Full-size verification cap:** at most **2 full-size worlds** (`--farming-tribes 4`, **400–700 years**). For era/tech-pace work that must reach the Iron Age, run at most **2 full-size worlds** (≤ 1,500–2,000 years) in parallel—never queue a multi-seed 2,500+ year sequence.
- **Single-world requests:** when the user asks for one history/showcase run, run **exactly one** instance, never multiple.
- **Use available cores sensibly:** check `uptime` and `nproc`. Don't throttle to 2 processes on an otherwise idle 12-core machine, and cap at 2–3 concurrent sims when sharing the machine with sibling agents.
- **Keep scratch files inside the repo/worktree `target/`**, never `/tmp`.

## Code Style & Architecture

- **Never run `cargo fmt` / `rustfmt`.** The codebase is hand-formatted. Match the surrounding style and plain, evocative prose voice in comments, docs, and chronicle lines.
- **Emergent mechanics only:** never script macro outcomes ("price caps cause shortages", "speculators help/harm"); let behavior follow from individual incentives and traits, and report measured outcomes honestly.
- **Feature switches & parity:**
  - Every new system gets a switch. If it is on by default, off in `Config::bare()` and `Config::plain()` and has a plain `--no-...` flag, add one line for it to the `switches!` table in `src/world.rs`, in its place by name: that makes the `Config` field, the flag and its help, and its place in the switch test. Anything else (opt-in like `apocalyptic`, or a flag that turns off more than one thing) is written out in `Config`, `bare()`, `Default` and `src/main.rs` by hand.
  - When switched off, worlds must remain **byte-identical** (`fingerprint()`, report, CSV) to before the change. Never re-pin existing pinned tests.
- **Determinism & portability:**
  - Give new random systems their own deterministic ChaCha RNG stream (`World::*_rng`) with a unique seed constant so switching off makes zero draws.
  - `clippy.toml` bans non-portable float methods: use `crate::maths::Maths`.
  - Pick random indices from slices with `crate::maths::pick`, never `gen_range` on `usize`.
  - Never iterate a `HashMap`/`HashSet` where iteration order can affect simulation state; use `BTreeMap`/`BTreeSet` or sorted `Vec`.
  - Respect `Watched` wrappers (`world.sims`, `tribe`, `tribes`, `land`, `crews`, `warbands`).
- **World canon:** the simulated map is canonically an island surrounded by sea.

## Required Checks Before Committing

1. `CARGO_PROFILE_TEST_OPT_LEVEL=1 cargo test` (all lib + bin tests pass)
2. `cargo clippy --all-targets` (0 warnings)
3. `cargo check --lib --target wasm32-unknown-unknown` (clean)
4. Byte-identical fingerprint/report/CSV parity with the feature switched off (2–3 seeds).
5. Update `DESIGN.md` (with concise measured numbers), `README.md` (CLI flag), report/CSV/live-view hooks where applicable.
