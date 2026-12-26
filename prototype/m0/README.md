# M0 prototype

Throwaway code for the [M0 feasibility plan](../../docs/m0-feasibility.md). See
[how it works](../../docs/m0-architecture.md).
It needs an X11 session and a recent Rust toolchain.

```bash
cargo run --bin glossarity   # translate the label under the pointer
```

To try it without changing the system language, start one application in Korean:

```bash
LANGUAGE=ko LC_ALL=ko_KR.UTF-8 dolphin --new-window
```

Single steps and tests:

```bash
cargo run --bin trigger   # step 1: report each double tap on Left Ctrl
cargo run --bin popup     # step 2: show a test popup on each double tap
cargo run --bin read      # step 3: print the label under the pointer
cargo test                # rules that need no desktop
cargo build && ./nested-test.sh   # steps 1 and 2 with an open menu, in Xephyr
./dolphin-test.sh 1.5     # 20 Dolphin labels at 1.5x scale, in Xephyr
```

The programs see every key press while they run. They only compare it with
Left Ctrl: no other key is identified, stored or printed.
