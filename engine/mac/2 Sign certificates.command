#!/bin/bash
# For the AUTHORISED SIGNER: turn checked DCC workbooks (.xlsx) into signed DCC (.xml) + certificate PDF.
CONF="$HOME/.dcc-signer.conf"
BIN="$HOME/bin/dcc-builder"
[ -x "$BIN" ] || { echo "Run '1 Install dcc-builder.command' first."; read -r -p "Press Enter to close." _; exit 1; }
if [ ! -f "$CONF" ]; then
  echo "First use: drag your PRIVATE KEY file (.pem) into this window, then press Return:"
  read -r KEY; KEY="${KEY//\\ / }"; KEY="${KEY%\"}"; KEY="${KEY#\"}"; KEY="$(echo "$KEY" | sed "s/^'//; s/'$//; s/ *$//")"
  echo "Now drag your CERTIFICATE file (.pem / .crt) into this window, then press Return:"
  read -r CERT; CERT="${CERT//\\ / }"; CERT="${CERT%\"}"; CERT="${CERT#\"}"; CERT="$(echo "$CERT" | sed "s/^'//; s/'$//; s/ *$//")"
  printf 'KEY=%q\nCERT=%q\n' "$KEY" "$CERT" > "$CONF"; chmod 600 "$CONF"
  echo "Saved in $CONF"
fi
. "$CONF"
OUT="$HOME/Documents/DCC issued"
mkdir -p "$OUT"
echo
echo "Drag one or more checked DCC workbooks (.xlsx) into this window, then press Return:"
read -r LINE
eval "FILES=($LINE)"
if grep -q "ENCRYPTED" "$KEY" 2>/dev/null; then
  read -r -s -p "Private key password: " DCC_KEY_PASSWORD; echo; export DCC_KEY_PASSWORD
fi
"$BIN" build "${FILES[@]}" --sign --pdf --key "$KEY" --cert "$CERT" --out-dir "$OUT"
RC=$?
unset DCC_KEY_PASSWORD
echo
if [ $RC -eq 0 ]; then echo "Done. Signed certificates are in: $OUT"; open "$OUT"; else echo "Some files were NOT issued — read the messages above."; fi
read -r -p "Press Enter to close." _
