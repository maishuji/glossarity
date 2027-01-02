# Windows prototype

Throwaway code for the [Windows prototype plan](../../docs/windows-prototype.md).
It needs Windows 10 or 11, a recent Rust toolchain and the Visual Studio C++ Build Tools.

**`taps` and `glossarity` listen to the keyboard of the whole session.** On a work
computer, ask IT before running steps 3 to 5. They only compare keys with Left Ctrl:
no other key is identified, stored or printed.

```powershell
cargo run --release --bin strings -- 복사 취소        # step 1: translate labels
cargo run --release --bin strings -- --files 복사     # step 1: files containing a label
cargo run --release --bin read                       # step 2: label under the pointer
cargo run --release --bin taps                       # step 3: count double taps
cargo run --release --bin popup                      # step 4: test popup
cargo run --release --bin glossarity                 # step 5: whole chain, in a terminal
cargo run --release --bin glossarity-app             # step 5: as an application
```

`strings` translates from Korean to English. To try other installed languages, add for
example `--from en-US --to fr-FR`.

`glossarity` and `glossarity-app` read labels in the display language of Windows. Choose
the language of the translations with *Translate to*, in the menu of the icon near the
clock. The menu lists the languages installed in Windows. The choice is kept in
`%APPDATA%\glossarity\settings.toml`. After changing the display language of Windows,
sign out and in again.

To add Glossarity to the Start menu, run this from the root of the repository.
It needs [GNU Make](https://community.chocolatey.org/packages/make):

```powershell
make install-windows      # for your user only
make uninstall-windows
```

Quit Glossarity before installing again: Windows cannot replace an open program.

Installing starts nothing, and nothing starts at login. Once opened, **the application
listens to the keyboard until you turn it off or quit**, from its icon near the clock.
Windows 11 can hide this icon behind the `^` arrow. The `glossarity` command does the
same in a terminal, prints each lookup, and stops with Ctrl+C.

Tests:

```powershell
cargo test                                                       # needs no desktop
cargo test --release --test reading -- --ignored --nocapture     # reads a window of its own
cargo test --release --test menu -- --ignored                    # opens the menu of the icon
cargo run --release --bin strings -- --from fr-FR --check labels-fr.tsv
```

`read` and `glossarity` print labels, which can contain names of files or people. Do
not commit their output.
