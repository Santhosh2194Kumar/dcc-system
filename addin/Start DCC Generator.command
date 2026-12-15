#!/bin/bash
# Daily use: starts the DCC Generator add-in server. Keep this window open while using Excel.
cd "$(dirname "$0")" || exit 1
[ -s "$HOME/.nvm/nvm.sh" ] && . "$HOME/.nvm/nvm.sh"
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
if [ ! -f "$HOME/.office-addin-dev-certs/localhost.crt" ]; then
  echo "Run 'Setup DCC on Mac.command' first."; read -r -p "Press Enter to close." _; exit 1
fi
echo "DCC Generator is running. In Excel: Home > DCC Generator."
echo "KEEP THIS WINDOW OPEN while you use the add-in. Close it when you are done."
exec npx -y http-server . -S -C "$HOME/.office-addin-dev-certs/localhost.crt" -K "$HOME/.office-addin-dev-certs/localhost.key" -p 3000 -c-1 --silent
