#!/bin/bash
# One-time setup of the DCC Generator Excel add-in on this Mac (runs locally, nothing uploaded).
cd "$(dirname "$0")" || exit 1
echo "=== DCC Generator: Mac setup ==="

# Load Node.js (supports nvm and Homebrew installs)
[ -s "$HOME/.nvm/nvm.sh" ] && . "$HOME/.nvm/nvm.sh"
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
if ! command -v npx >/dev/null 2>&1; then
  echo
  echo "Node.js is not installed. Install the LTS version from https://nodejs.org, then double-click this file again."
  read -r -p "Press Enter to close." _; exit 1
fi
echo "Node.js $(node -v) found."

echo
echo "Step 1/3: trusted local certificate (macOS may ask for your Mac password)..."
npx -y office-addin-dev-certs install || { echo "Certificate step failed."; read -r -p "Press Enter to close." _; exit 1; }

echo
echo "Step 2/3: installing the add-in manifest into Excel..."
WEF="$HOME/Library/Containers/com.microsoft.Excel/Data/Documents/wef"
mkdir -p "$WEF"
sed -e 's#https://YOUR-HOST/dcc-addin#https://localhost:3000#g' -e 's#https://YOUR-HOST#https://localhost:3000#g' manifest.xml > "$WEF/dcc-generator-manifest.xml"
echo "Manifest written to: $WEF/dcc-generator-manifest.xml"

echo
echo "Step 3/3: starting the add-in server..."
echo "Setup complete. Now: quit Excel (Cmd+Q), reopen it, then Home > Add-ins > DCC Generator."
echo "KEEP THIS WINDOW OPEN while you use the add-in. Close it when you are done."
echo
exec npx -y http-server . -S -C "$HOME/.office-addin-dev-certs/localhost.crt" -K "$HOME/.office-addin-dev-certs/localhost.key" -p 3000 -c-1 --silent
