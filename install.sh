#!/bin/sh
# Installs Laocoon.
#
#   wget -qO- https://raw.githubusercontent.com/bora-builds/laocoon/main/install.sh | sh
#
# or, from inside a copy of the code:  sh install.sh
set -e

# Everything is inside a function, so nothing runs until the whole script has
# arrived.
main() {
    if [ "$(id -u)" = "0" ]; then
        echo "Run this without sudo. It will ask for your password when it needs it."
        exit 1
    fi

    if command -v apt-get >/dev/null 2>&1; then
        echo "==> Installing the tools needed to build it"
        # A fresh Linux can still list its install disc as a source, which makes
        # "update" fail. The online sources still work, so carry on.
        sudo apt-get update -qq || echo "(one package source didn't work, carrying on)"
        sudo apt-get install -y -qq build-essential curl
    fi

    if ! command -v cargo >/dev/null 2>&1 && [ ! -x "$HOME/.cargo/bin/cargo" ]; then
        echo "==> Installing Rust (from rustup.rs, the official installer)"
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    fi
    PATH="$HOME/.cargo/bin:$PATH"

    if ! grep -qs '^name = "laocoon"' Cargo.toml; then
        echo "==> Downloading Laocoon"
        folder="$(mktemp -d)"
        trap 'rm -rf "$folder"' EXIT
        curl -fsSL https://github.com/bora-builds/laocoon/archive/refs/heads/main.tar.gz |
            tar -xz -C "$folder" --strip-components=1
        cd "$folder"
    fi

    echo "==> Building Laocoon"
    cargo build --release

    echo "==> Installing it"
    sudo install -m 755 target/release/laocoon /usr/local/bin/laocoon

    echo
    echo "Done! Now run:  sudo laocoon setup"
}

main
