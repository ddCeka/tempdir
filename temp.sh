function t() {
    cd $(tempdir $@ | tail -n 1) || return
}
