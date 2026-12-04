#!/usr/bin/env bash
# Runs one oracle on an explicit versioned case. JSON is written to standard output.
set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"
if [[ $# -lt 2 ]]; then
    echo 'Usage: back/oracles/run.sh TOOL CASE [--generated-on YYYY-MM-DD]' >&2
    exit 2
fi
tool=$1
case_id=$2
shift 2
if [[ ! "$case_id" =~ ^[a-z0-9][a-z0-9_-]*$ ]]; then
    echo 'Invalid case identifier' >&2
    exit 2
fi
case_dir="$repo/docs/science/validation/cases/$case_id"
if [[ "$tool" == gasmodels && "$case_id" =~ ^v4_gasmodels_gaslib(40|135)$ ]]; then
    case_dir="$repo/docs/science/validation/stations/$case_id"
fi
[[ -f "$case_dir/case.json" ]] || { echo "Missing case $case_id" >&2; exit 2; }
base='python@sha256:44cf1793efa7c7a476bb0f2cff81443f4a072c90c1cb127e2924933daa3e8c64'
common=(--rm --network none --pull never --platform linux/amd64 -v "$case_dir:/case:ro")
case "$tool" in
    analytical)
        exec docker run "${common[@]}" -e PYTHONPATH=/oracle -e PYTHONDONTWRITEBYTECODE=1 \
            -v "$repo/back/oracles:/oracle:ro" "$base" python /oracle/analytical/closed_form.py /case/case.json "$@"
        ;;
    coolprop) image='gazflow-lv-coolprop:7.1.0' ;;
    pandapipes) image='gazflow-lv-pandapipes:0.12.0' ;;
    gasmodels) image='gazflow-lv-gasmodels:0.13.4' ;;
    morgen) image='gazflow-lv-morgen:1.2' ;;
    *) echo "Unknown oracle: $tool" >&2; exit 2 ;;
esac
exec docker run "${common[@]}" "$image" /case/case.json "$@"
