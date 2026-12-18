#!/bin/sh
# Quick tour of free-council against the real OpenRouter list and this machine's
# ~/.hermes/.env. Needs network for `refresh`. Set FREE_COUNCIL_DEMO_COUNCIL=1 to also
# run a council over the ready seats (spends free-tier quota; never prints keys).
set -eu
BIN=${FREE_COUNCIL_BIN:-free-council}

echo "== refresh"
"$BIN" refresh

echo
echo "== seats list"
"$BIN" seats list

echo
echo "== today.md (first 40 lines)"
sed -n '1,40p' "$HOME/.hermes/free-council/today.md"

echo
echo "== daily"
"$BIN" daily

if [ "${FREE_COUNCIL_DEMO_COUNCIL:-0}" = 1 ]; then
  echo
  echo "== council"
  "$BIN" council "Say hi in five words" --max-seats 3 --timeout 60
fi
