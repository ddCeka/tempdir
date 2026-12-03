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
