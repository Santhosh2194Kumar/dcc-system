#!/bin/bash
# Removes the DCC Generator add-in from Excel on this Mac.
rm -f "$HOME/Library/Containers/com.microsoft.Excel/Data/Documents/wef/dcc-generator-manifest.xml"
echo "DCC Generator removed. Quit and reopen Excel."
read -r -p "Press Enter to close." _
