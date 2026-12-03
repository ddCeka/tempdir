# tempdir

Manage temporary directories from the command line.

## Installation

Build and install the release binary into your `$PATH` (for example, via `cargo install --path .` or copying `target/release/tempdir` to `~/.local/bin`):

```bash
cargo install --path .
```

## Shell Setup

Add the `t` wrapper function and dynamic shell completions to your `~/.zshrc` or `~/.bashrc` file.

### Zsh (`~/.zshrc`)

```zsh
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

# Enable dynamic tab completions for tempdir and t
if command -v tempdir >/dev/null 2>&1; then
    eval "$(tempdir --completions zsh)"
fi
```

### Bash (`~/.bashrc`)

```bash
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

# Enable dynamic tab completions for tempdir and t
if command -v tempdir >/dev/null 2>&1; then
    eval "$(tempdir --completions bash)"
fi
```

## Configuration

* `TEMPDIRS` (or `--tempdirs <PATH>`): Override the directory where temporary directory symlinks are stored (defaults to `~/.cache`).
* `XDG_DOWNLOAD_DIR`: Override the downloads directory used by `t dl` (falls back to `~/Downloads`, `~/storage/downloads`, or `~/dl`).

## Usage

Use `t --help` for an explanation of all command line options:

* `t [name]` Create (or jump to) a temporary directory symlinked under `~/.cache`.
* `t git <url>` Clone a Git repository into a temporary directory and `cd` into it.
* `t dl [name] [-m|--move]` Copy (or move) your most recently downloaded file into a new temporary directory.
* `t persist [name]` Convert the current or named temporary directory into a persistent directory.
* `t rename [from] [to]` Rename the current or named temporary directory.
* `t delete [name] [-a|--all]` Delete a temporary directory (or all non-persistent ones with `--all`).
* `t shell` Start a subshell in a temporary directory that automatically deletes itself on exit.
* `t status` Show the current tempdir status and list all active tempdirs.
* `t hidden` Create an unlinked temporary directory that stays hidden from `~/.cache`.
