#!/bin/sh
set -eu
export PYTHONDONTWRITEBYTECODE=1
run_dir=$1
sha256sum --check protocol.sha256
python3 -m unittest -v
python3 prepare.py mask "$run_dir"
python3 predict.py "$run_dir"
python3 prepare.py reveal "$run_dir"
python3 evaluate.py "$run_dir"
