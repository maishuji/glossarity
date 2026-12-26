# M0 prototype

Throwaway code for the [M0 feasibility plan](../../docs/m0-feasibility.md).
It needs an X11 session and a recent Rust toolchain.

```bash
cargo run --bin trigger   # step 1: report each double tap on Left Ctrl
cargo run --bin popup     # step 2: show a test popup on each double tap
cargo run --bin read      # step 3: print the label under the pointer
cargo test                # gesture, scaling and position rules
cargo build && ./nested-test.sh   # steps 1 and 2 with an open menu, in Xephyr
```

The programs see every key press while they run. They only compare it with
Left Ctrl: nothing else is identified, stored or printed.
