# shellcheck shell=bash
# `--help` of a command is its own head, the comment under its first line: source this before anything else is done.
# A command may have gone to the folder above its bin/ first.
case "${1:-}" in
  -h | --help)
    sed -n '2,/^[^#]/s/^# \{0,1\}//p' "$([ -f "$0" ] && echo "$0" || echo "bin/$(basename "$0")")"
    exit 0
    ;;
esac
