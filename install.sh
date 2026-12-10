#!/bin/sh
# Installs Laocoon. Run it from inside the laocoon folder:  sh install.sh
set -e

cd "$(dirname "$0")"

if [ "$(id -u)" = "0" ]; then
    echo "Run this without sudo. It will ask for your password when it needs it."
    exit 1
fi

if command -v apt-get >/dev/null 2>&1; then
    echo "==> Installing the tools needed to build it"
    sudo apt-get update -qq
    sudo apt-get install -y -qq build-essential curl
fi

if ! command -v cargo >/dev/null 2>&1 && [ ! -x "$HOME/.cargo/bin/cargo" ]; then
    echo "==> Installing Rust (from rustup.rs, the official installer)"
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
fi
PATH="$HOME/.cargo/bin:$PATH"

echo "==> Building Laocoon"
cargo build --release

echo "==> Installing it"
sudo install -m 755 target/release/laocoon /usr/local/bin/laocoon

echo
echo "Done! Now run:  sudo laocoon setup"
