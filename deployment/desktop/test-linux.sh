#!/usr/bin/env bash
# Installe le .deb puis essaie l'application sur des systèmes vierges, sans
# IPOPT ni outil de développement. Captures dans desktop/essai/.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
images=("$@")
if [[ ${#images[@]} -eq 0 ]]; then
  images=(ubuntu:22.04 ubuntu:24.04 debian:12)
fi
for image in "${images[@]}"; do
  echo "=== $image ==="
  out="$root/desktop/essai/${image/:/-}"
  mkdir -p "$out"
  docker run --rm --init --shm-size=1g \
    -v "$root/desktop/dist:/dist:ro" \
    -v "$root/deployment/desktop:/essai:ro" \
    -v "$root/docs/testing/corpus/synthetic/shapefile:/corpus:ro" \
    -v "$out:/out" \
    -e OWNER="$(id -u):$(id -g)" "$image" bash -ec '
      trap "chown -R $OWNER /out" EXIT
      export DEBIAN_FRONTEND=noninteractive
      apt-get update -qq
      apt-get install -y -qq /dist/*.deb >/dev/null
      if dpkg -l | grep -Ei "ipopt|mumps"; then
        echo "IPOPT présent dans le système, essai sans valeur" >&2
        exit 1
      fi
      apt-get install -y -qq --no-install-recommends \
        xvfb xauth xdotool openbox dbus-x11 webkit2gtk-driver python3 fonts-dejavu-core >/dev/null
      useradd -m ingenieur
      install -d -o ingenieur /tmp/essai
      status=0
      su ingenieur -c "cd && xvfb-run -a -s \"-screen 0 1440x900x24\" dbus-run-session -- sh -c \"
        openbox & sleep 1
        python3 /essai/try_app.py --app /usr/bin/gazflow --driver /usr/bin/WebKitWebDriver \
          --log ~/.local/share/fr.improba.gazflow/logs/moteur.log --corpus /corpus --out /tmp/essai\"" || status=$?
      cp -r /tmp/essai/. /out/
      exit $status
    '
done
