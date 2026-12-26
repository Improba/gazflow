#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 || -z "$1" ]]; then
    printf 'Usage : %s RÉPERTOIRE_DE_DESTINATION\n' "$0" >&2
    exit 2
fi

destination=$1
mkdir -p -- "$destination"
temporary=$(mktemp -d -- "$destination/.leeds.XXXXXXXX")
trap 'rm -rf -- "$temporary"' EXIT

verify() {
    local directory=$1 filename=$2 sha256=$3
    (
        cd -- "$directory"
        printf '%s  %s\n' "$sha256" "$filename" | sha256sum --check --strict
    )
}

fetch() {
    local file_id=$1 filename=$2 sha256=$3
    if [[ -e "$destination/$filename" ]]; then
        verify "$destination" "$filename" "$sha256"
        return
    fi

    curl --fail --silent --show-error --location --max-time 60 \
        "https://archive.researchdata.leeds.ac.uk/1218/$file_id/$filename" \
        --output "$temporary/$filename"
    verify "$temporary" "$filename" "$sha256"
    ln -- "$temporary/$filename" "$destination/$filename"
}

fetch 1 Experimental_and_modelling_Data-Ex_Setup.xlsx \
    b50d647d3c07fdc7a4f52c212087bb59643b5b4a4d6973cf5ce666dda9193f8e
fetch 4 readme.docx \
    aa97b7819220ce3265e72858ccb66d58913a5e88fd762abd081092d7b5a316b4
