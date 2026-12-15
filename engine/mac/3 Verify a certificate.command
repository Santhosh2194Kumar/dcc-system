#!/bin/bash
# Check that a DCC (.xml) signed by dcc-builder has not been changed.
BIN="$HOME/bin/dcc-builder"
echo "Drag a DCC .xml file into this window, then press Return:"
read -r LINE; eval "F=($LINE)"
"$BIN" verify "${F[0]}"
read -r -p "Press Enter to close." _
