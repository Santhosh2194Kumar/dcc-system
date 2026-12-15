#!/bin/bash
# Builds and installs dcc-builder (the DCC engine) on this Mac. Run once, and again after updates.
cd "$(dirname "$0")/.." || exit 1
echo "=== Install dcc-builder ==="
if ! command -v cargo >/dev/null 2>&1 && [ -s "$HOME/.cargo/env" ]; then . "$HOME/.cargo/env"; fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "Rust is not installed. Installing it now (official installer from rust-lang.org)..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y || { echo "Rust installation failed."; read -r -p "Press Enter to close." _; exit 1; }
  . "$HOME/.cargo/env"
fi
echo "Building (first time takes a few minutes)..."
cargo build --release --locked || { echo "Build failed."; read -r -p "Press Enter to close." _; exit 1; }
mkdir -p "$HOME/bin"
cp target/release/dcc-builder "$HOME/bin/dcc-builder"
grep -q 'HOME/bin' "$HOME/.zshrc" 2>/dev/null || echo 'export PATH="$HOME/bin:$PATH"' >> "$HOME/.zshrc"
echo
"$HOME/bin/dcc-builder" --version
echo "Installed to $HOME/bin/dcc-builder"
echo "Self-test:"
"$HOME/bin/dcc-builder" build template/DCC_Template.xlsx --pdf --out-dir "$HOME/Desktop/dcc-selftest" && echo "Self-test OK: see Desktop/dcc-selftest (UNSIGNED DRAFT)."
read -r -p "Press Enter to close." _
