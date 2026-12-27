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
cargo run --release --bin glossarity                 # step 5: whole chain
```

`strings` and `glossarity` translate from Korean to English. To try them with other
installed languages, add for example `--from en-US --to fr-FR`.

To install step 5 as the `glossarity` command, run this from the root of the
repository. It needs [GNU Make](https://community.chocolatey.org/packages/make):

```powershell
make install-windows      # in %USERPROFILE%\.cargo\bin, for your user only
make uninstall-windows
```

Installing starts nothing. The `glossarity` command listens to the keyboard until you
press Ctrl+C in its terminal.

Tests:

```powershell
cargo test                                                       # needs no desktop
cargo test --release --test reading -- --ignored --nocapture     # reads a window of its own
cargo run --release --bin strings -- --from fr-FR --check labels-fr.tsv
```

`read` and `glossarity` print labels, which can contain names of files or people. Do
not commit their output.
