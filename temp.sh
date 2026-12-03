#!/usr/bin/env bash
# Create a temporary directory and cd into it
function t() {
    local dir
    if command -v tempdir >/dev/null 2>&1; then
        dir=$(command tempdir "$@" | command tail -n 1)
    else
        dir=$(command mktemp -d)
    fi
    [[ -n "$dir" ]] && builtin cd "$dir" || return 1
}
