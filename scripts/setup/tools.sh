#!/usr/bin/env bash
# The commands this repository asks of a machine, and for each the line that brings it: tried every week in a bare Debian and a
# bare Ubuntu (clone.sh). bin/setup sources it for `how`.
#
#   scripts/setup/tools.sh need <command>...   an error for each that is missing, and exit 1 then
#   scripts/setup/tools.sh how <command>...    `<command>: <the line that brings it>`

packages() {
  local root='' first=''
  [ "$(id -u)" = 0 ] || root='sudo '
  if command -v apt-get >/dev/null; then
    # A bare container has no list of what there is.
    [ -n "$(compgen -G '/var/lib/apt/lists/*_Packages*')" ] || first="${root}apt-get update && "
    echo "${first}${root}apt-get install -y $*"
  elif command -v brew >/dev/null; then
    echo "brew install $*"
  else
    echo "from the packages of your system: $*"
  fi
}

# Where the installers of others put things. A shell that was open before them does not look there.
placed() {
  local tilde
  # shellcheck disable=SC2088 # for whoever pastes the line
  for tilde in '~/.bun/bin' '~/.cargo/bin' '~/.local/bin' '~/.local/share/mise/shims'; do
    [ ! -x "${tilde/#\~/$HOME}/$1" ] || echo "$tilde"
  done | head -1
}

# package <command>: what it is called among the packages of the system; nothing where it comes another way.
package() {
  case "$1" in
    cc | c++) [ "$(uname -s)" = Darwin ] || echo g++ ;;
    Xvfb) echo xvfb ;;
    curl-config) if command -v brew >/dev/null; then echo curl; else echo libcurl4-openssl-dev; fi ;;
    curl | unzip | git | shellcheck | cmake | strace | valgrind | ccache) echo "$1" ;;
  esac
}

how() {
  local at machine there pinned
  there=$(placed "$1")
  [ -z "$there" ] || { echo "export PATH=$there:\$PATH"; return; }
  at=$(dirname "${BASH_SOURCE[0]}")/../..
  case "$1" in
    bun) echo "curl -fsSL https://bun.sh/install | bash -s bun-v$(<"$at/.bun-version") && export PATH=~/.bun/bin:\$PATH" ;;
    uv) echo "curl -LsSf https://astral.sh/uv/install.sh | sh && export PATH=~/.local/bin:\$PATH" ;;
    cargo | rustup) # the version of this repository at once, and not today's before it
      pinned=$(sed -n 's/^channel = "\(.*\)"/\1/p' "$at/rust-toolchain.toml")
      echo "curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain $pinned -c clippy -c rustfmt && . ~/.cargo/env"
      ;;
    ruby)
      echo "curl -fsSL https://mise.run | sh && ~/.local/bin/mise use -g ruby@4.0 && export PATH=~/.local/share/mise/shims:\$PATH"
      ;;
    cargo-nextest)
      case "$(uname -sm)" in
        Darwin*) machine=mac ;;
        *aarch64) machine=linux-arm ;;
        *) machine=linux ;;
      esac
      echo "curl -LsSf https://get.nexte.st/latest/$machine | tar -xzf - -C ~/.cargo/bin"
      ;;
    clang-format) echo "uv tool install clang-format==22.1.8" ;; # its version decides printed bytes
    google-chrome)
      if command -v apt-get >/dev/null; then
        echo "curl -fsSLo /tmp/chrome.deb https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb && $(packages /tmp/chrome.deb)"
      else
        echo "https://www.google.com/chrome"
      fi
      ;;
    docker) echo "https://docs.docker.com/engine/install" ;;
    cc | c++) if [ "$(uname -s)" = Darwin ]; then echo "xcode-select --install"; else packages g++; fi ;;
    *) packages "$(package "$1")" ;;
  esac
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
  verb=$1
  shift
  missing=0
  for tool in "$@"; do
    if [ "$verb" = how ]; then
      echo "$tool: $(how "$tool")"
    elif ! command -v "$tool" >/dev/null; then
      echo "error: no $tool on the PATH: $(how "$tool")" >&2
      missing=1
    fi
  done
  exit "$missing"
fi
