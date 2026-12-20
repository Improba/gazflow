#!/usr/bin/env bash
set -euo pipefail

case "$1" in
  ajuster) starts=(0 12096634 24193268 60483172 120966344) ;;
  tester) starts=(302415860 604831721 907247582) ;;
  *) printf '%s\n' 'Phase attendue : ajuster ou tester' >&2; exit 2 ;;
esac

for start in "${starts[@]}"; do
  end=$((start + 524287))
  destination="plage-$start"
  status=$(curl --fail --silent --show-error --max-time 25 --max-filesize 524288 \
    --range "$start-$end" --dump-header "$destination.http" --output "$destination.csv" \
    --write-out '%{http_code}' 'https://zenodo.org/records/7766691/files/MetroPT2.csv?download=1')
  if [[ "$status" != 206 ]] || ! tr -d '\r' < "$destination.http" | \
      rg --quiet --ignore-case "^content-range: bytes $start-$end/1209663443$" || \
      [[ $(wc -c < "$destination.csv") != 524288 ]]; then
    printf '%s\n' "Réponse hors plage $start-$end" >&2
    exit 2
  fi
done
