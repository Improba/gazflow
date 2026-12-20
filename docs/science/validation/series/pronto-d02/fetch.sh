#!/usr/bin/env bash
set -euo pipefail

case "$1" in
  index) first=1720480438; last=1720560936; file=pronto-catalogue.tail ;;
  developpement) first=41203025; last=42690283; file=developpement.zip-part ;;
  reserve) first=325973309; last=326281470; file=reserve.zip-part ;;
  *) printf '%s\n' 'Phase attendue : index, developpement ou reserve' >&2; exit 2 ;;
esac

length=$((last - first + 1))
status=$(curl --fail --silent --show-error --max-time 25 --max-filesize "$length" \
  --range "$first-$last" --dump-header "$file.http" --output "$file" \
  --write-out '%{http_code}' 'https://zenodo.org/records/1341583/files/PRONTO%20benchmark%20case%20study.zip?download=1')
if [[ "$status" != 206 ]] || ! tr -d '\r' < "$file.http" | \
    rg --quiet --ignore-case "^content-range: bytes $first-$last/1720560937$" || \
    [[ $(wc -c < "$file") != "$length" ]]; then
  printf '%s\n' "Réponse hors plage $first-$last" >&2
  exit 2
fi
