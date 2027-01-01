# Getting Started

## Install

=== "Homebrew"

    For macOS and Linux:

    ```console
    brew install findyourexit/tap/ztl
    ```

=== "crates.io"

    Needs Rust 1.88 or newer:

    ```console
    cargo install --locked zonetimeline-tui
    ```

=== "Pre-built binaries"

    Download the archive for your platform from [GitHub Releases](https://github.com/findyourexit/zonetimeline-tui/releases):

    - macOS (Apple Silicon and Intel)
    - Linux (`x86_64` and `aarch64`)
    - Windows (`x86_64`)

=== "From source"

    Needs Rust 1.88 or newer:

    ```console
    git clone https://github.com/findyourexit/zonetimeline-tui.git
    cd zonetimeline-tui
    cargo build --release
    ./target/release/ztl
    ```

## Upgrading

=== "Homebrew"

    ```console
    brew update
    brew trust --formula findyourexit/tap/ztl
    brew upgrade ztl
    ```

    You only need `brew trust` once. Newer versions of Homebrew skip formulae from outside its own collection until you trust them, and a plain `brew upgrade` **doesn't always say so**. If `ztl --version` still shows an old version after upgrading, this is probably why.

=== "crates.io"

    ```console
    cargo install --locked zonetimeline-tui
    ```

=== "Pre-built binaries"

    Download the new archive from [GitHub Releases](https://github.com/findyourexit/zonetimeline-tui/releases) and replace the old program.

[What's New](whats-new.md) covers what has changed since 0.4.

## First Steps

Run `ztl`. With nothing set up yet, it shows `UTC`, your own time zone, New York and London.

1. Press <kbd>a</kbd> and type a city to [add a place](guide/places.md). Press <kbd>x</kbd> to remove the selected one.
2. Press <kbd>Left</kbd> and <kbd>Right</kbd> to move through the day, and <kbd>n</kbd> to come back to now.
3. Press <kbd>b</kbd> to jump to the next good time to meet.
4. Press <kbd>e</kbd> to set somebody's working hours.
5. Press <kbd>?</kbd> for every key, and <kbd>q</kbd> to quit.

What you change is saved as you go.

To look at a few places without touching your saved list, name them:

```console
ztl Tokyo "San Francisco" "Mum=Naples"
```

## Shell Completions

Homebrew installs these for you. Otherwise, pick your shell:

```bash
# zsh, in a folder listed in $fpath
ztl completions zsh > "${fpath[1]}/_ztl"

# bash
ztl completions bash > ~/.local/share/bash-completion/completions/ztl

# fish
ztl completions fish > ~/.config/fish/completions/ztl.fish
```

`elvish` and `powershell` work too.
