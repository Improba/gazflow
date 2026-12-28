#!/bin/sh
# À lancer uniquement à la racine d'une copie jetable contenant sources59.rs.
set -eu
d=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
examples=back/crates/gazflow-io/examples
test -f "$examples/sources59.rs"
test ! -e "$examples/reprise62.rs"
test ! -e "$examples/froid62.rs"
patch --batch --forward --fuzz=0 --output="$examples/reprise62.rs" "$examples/sources59.rs" < "$d/reprise.patch"
# GNU patch crée la sortie en 0600. Le conteneur peut utiliser un autre UID.
sed '/let initial_mass = initial.linepack_kg(network).unwrap();/i\    initial.quality.as_mut().unwrap().transport.set_execution(gazflow_core::quality::transport::TransportExecution::Serial);' "$examples/sources59.rs" > "$examples/froid62.rs"
sed -i '/let initial_mass = initial.linepack_kg(network).unwrap();/i\    initial.quality.as_mut().unwrap().transport.set_execution(gazflow_core::quality::transport::TransportExecution::Serial);' "$examples/reprise62.rs"
for name in reprise62 froid62; do
    test "$(grep -c 'set_execution(' "$examples/$name.rs")" = 1
    chmod 644 "$examples/$name.rs"
done
