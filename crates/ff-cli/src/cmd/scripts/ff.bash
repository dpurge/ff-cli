# Tab completion for ff. Load it with: eval "$(ff completions bash)"
# (bash 3.2 on macOS silently ignores "source <(...)", eval works in every bash.)
# Limitation: bash splits "--flag=value" into three words, so only "--flag value" completes values.
_ff() {
    COMPREPLY=()
    local candidate
    while IFS= read -r candidate; do
        COMPREPLY+=("$candidate")
    done < <(ff __complete -- "${COMP_WORDS[@]:1:$COMP_CWORD}" 2>/dev/null)
}
complete -o default -F _ff ff
