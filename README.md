# tempdir

Manage temporary directories from the command line.

## Installation

Build and install the release binary so `tempdir` is available in your `$PATH`:

```bash
cargo install --path .
```

Or build it manually and copy `target/release/tempdir` to a directory in your `$PATH` (such as `~/.local/bin`):

```bash
cargo build --release
```

## Shell Setup

Source the included `temp.sh` wrapper script from your `~/.zshrc` or `~/.bashrc`. It automatically defines the `t` function and detects whether you are running Zsh or Bash to register dynamic tab completions:

```sh
source /path/to/temp.sh
```

Alternatively, you can paste the snippet directly into your `~/.zshrc` or `~/.bashrc`:

```sh
# Create a temporary directory and cd into it
t() {
    local dir
    if command -v tempdir >/dev/null 2>&1; then
        dir=$(command tempdir "$@" | command tail -n 1)
    else
        dir=$(command mktemp -d)
    fi
    [[ -n "$dir" ]] && builtin cd "$dir" || return 1
}

# Register dynamic completions for the active shell
if command -v tempdir >/dev/null 2>&1; then
    if [[ -n "$ZSH_VERSION" ]]; then
        eval "$(tempdir --completions zsh)"
    elif [[ -n "$BASH_VERSION" ]]; then
        eval "$(tempdir --completions bash)"
    fi
fi
```

## Usage

Use `t --help` for an explanation of all command-line options:

* `t [name]` Create (or jump to) a temporary directory symlinked under `~/.cache`.
* `t git <url>` Clone a Git repository into a temporary directory and `cd` into it.
* `t dl [name] [-m|--move]` Copy (or move) your most recently downloaded file into a new temporary directory.
* `t persist [name]` Convert the current or named temporary directory into a persistent directory.
* `t rename [from] [to]` Rename the current or named temporary directory.
* `t delete [name] [-a|--all]` Delete a temporary directory (or all non-persistent ones with `--all`).
* `t shell` Start a subshell in a temporary directory that automatically deletes itself on exit.
* `t status` Show the current tempdir status and list all active tempdirs.
* `t hidden` Create an unlinked temporary directory that stays hidden from `~/.cache`.

## Configuration

* `TEMPDIRS` Override the directory where temporary directory symlinks are stored (defaults to `$HOME/.cache`).
* `XDG_DOWNLOAD_DIR` Override the downloads directory used by `t dl` (falls back to `~/Downloads`, `~/storage/downloads`, or `~/dl`).
