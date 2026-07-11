#!/usr/bin/env bash
# Idempotent macOS setup for Ç-Mandel on Apple Silicon.
# Checks each prerequisite, installs what it can, and explains the rest.
set -euo pipefail

say() { printf '\033[1;36m[setup]\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[setup]\033[0m %s\n' "$*"; }

# 1. Xcode command-line tools (provides clang, git, Metal toolchain).
if xcode-select -p >/dev/null 2>&1; then
  say "Xcode command-line tools: present ($(xcode-select -p))"
else
  warn "Xcode command-line tools missing. Launching installer..."
  xcode-select --install || true
  warn "Re-run this script after the installer finishes."
  exit 1
fi

# 2. Homebrew.
if command -v brew >/dev/null 2>&1; then
  say "Homebrew: present ($(brew --version | head -1))"
else
  warn "Homebrew missing. Install it from https://brew.sh and re-run:"
  warn '  /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"'
  exit 1
fi

# 3. Native libraries needed by `rug` (GMP/MPFR/MPC) and build tooling.
for pkg in cmake pkg-config gmp mpfr libmpc; do
  if brew list --versions "$pkg" >/dev/null 2>&1; then
    say "$pkg: present ($(brew list --versions "$pkg"))"
  else
    say "Installing $pkg..."
    brew install "$pkg"
  fi
done

# 4. Rust toolchain via rustup.
if command -v rustup >/dev/null 2>&1 || [ -x "$HOME/.cargo/bin/rustup" ]; then
  say "rustup: present"
else
  say "Installing rustup (stable toolchain)..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
fi

export PATH="$HOME/.cargo/bin:$PATH"

rustup default stable >/dev/null
for comp in rustfmt clippy; do
  if rustup component list --installed | grep -q "^$comp"; then
    say "$comp: present"
  else
    say "Installing $comp..."
    rustup component add "$comp"
  fi
done

say "Toolchain: $(rustc --version)"
say "Setup complete. Try: cargo run -p chi-cli -- --help"
