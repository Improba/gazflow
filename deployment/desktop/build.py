#!/usr/bin/env python3
"""Construit l'installateur de l'application de bureau, IPOPT compris.

Linux : lancer deployment/desktop/build-linux.sh, qui fournit le conteneur.
Windows : Python 3, Node 20, rustup, les outils MSVC et l'IPOPT produit par
ipopt-windows.Dockerfile dans desktop/work/ipopt sont requis.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RESOURCES = ROOT / "desktop" / "resources"
ENGINE = RESOURCES / "moteur"
LICENSES = RESOURCES / "licences"
WINDOWS = os.name == "nt"
# Même compilateur que la version web. Celui de la fenêtre est fixé dans desktop/.
ENGINE_TOOLCHAIN = {"RUSTUP_TOOLCHAIN": "1.88.0"}
TAURI_CLI = "@tauri-apps/cli@2.13.1"
EXAMPLE = {
    "source": "https://gaslib.zib.de/download/testData/", "file": "GasLib-11-v1-20211130.zip",
    "sha256": "d264a3de986152a3c8e31e969ee9f492659828dfde8438ed2feffa9b31de43fb",
}
# Bibliothèques fournies par toute distribution, à ne jamais embarquer.
SYSTEM = re.compile(r"^(linux-vdso|ld-linux|libc|libm|libdl|libpthread|librt)[.-]")


def run(*command, cwd=ROOT, env=None, capture=False):
    print("+", *command, flush=True)
    # Sous Windows, npm et npx sont des fichiers .cmd à désigner par leur chemin.
    program = shutil.which(str(command[0])) or str(command[0])
    done = subprocess.run([program, *map(str, command[1:])], cwd=cwd, check=True,
                          env={**os.environ, **(env or {})}, text=True, encoding="utf-8",
                          stdout=subprocess.PIPE if capture else None)
    return done.stdout


def target_dir(manifest):
    data = run("cargo", "metadata", "--no-deps", "--format-version", "1", "--manifest-path", manifest, capture=True)
    return Path(json.loads(data)["target_directory"])


def download(url, path, sha256):
    if not path.exists():
        request = urllib.request.Request(url, headers={"User-Agent": "gazflow-build"})
        with urllib.request.urlopen(request, timeout=120) as response:
            path.write_bytes(response.read())
    if hashlib.sha256(path.read_bytes()).hexdigest() != sha256:
        path.unlink()
        sys.exit(f"empreinte inattendue pour {path.name}")


def fetch_example(work):
    """Ajoute le réseau d'exemple, qui n'est pas versionné dans le dépôt."""
    archive = work / EXAMPLE["file"]
    download(EXAMPLE["source"] + EXAMPLE["file"], archive, EXAMPLE["sha256"])
    with zipfile.ZipFile(archive) as content:
        for kind in ("net", "cs", "scn"):
            data = content.read(f"GasLib-11-v1-20211130.{kind}")
            (RESOURCES / "exemples" / f"GasLib-11.{kind}").write_bytes(data)


def bundle_windows_ipopt(work):
    """Reprend l'IPOPT compilé par ipopt-windows.Dockerfile, de même version que la version web."""
    prefix = work / "ipopt"
    if not (prefix / "bin" / "ipopt.dll").is_file():
        sys.exit("IPOPT manquant. Avec Docker : docker build -f deployment/desktop/ipopt-windows.Dockerfile "
                 f"-o {prefix} deployment/desktop")
    shutil.copy2(prefix / "bin" / "ipopt.dll", ENGINE)
    shutil.copytree(prefix / "licences", LICENSES / "moteur" / "ipopt")
    recipe = "recette dans deployment/desktop/ipopt-windows.Dockerfile"
    archive = "https://launchpad.net/ubuntu/+source/"
    return prefix, [
        (name, f"{license_id}, voir moteur/ipopt/{text}.txt", archive + source, f"moteur/ipopt.dll, {recipe}")
        for name, license_id, text, source in (
            ("Ipopt 3.11.9", "EPL", "ipopt", "coinor-ipopt"),
            ("MUMPS 5.4.1", "CeCILL-C", "mumps", "mumps"),
            ("BLAS et LAPACK 3.10.0", "BSD-3-Clause", "lapack", "lapack"),
            ("Bibliothèques d'exécution GCC 10, dont libquadmath",
             "GPL-3 avec exception d'exécution, LGPL-2.1 pour libquadmath", "gcc", "gcc-mingw-w64"),
            ("Fonctions exp, log et pow de musl 1.2.2", "MIT", "musl", "musl"),
            ("mingw-w64", "ZPL et domaine public", "mingw-w64", "mingw-w64"),
        )]


def fetch_windows_python(work):
    """Installe à côté du moteur l'interpréteur de l'import cartographique."""
    pinned = json.loads((Path(__file__).parent / "python-windows.json").read_text("utf-8"))
    home = ENGINE / "python"
    notices = []

    def fetch(entry, key="url"):
        path = work / (entry["name"].split()[0] + "-" + entry[key].rsplit("/", 1)[1])
        download(entry[key], path, entry["sha256"])
        return path

    def texts(entry):
        folder = LICENSES / "moteur" / entry["name"].split()[0]
        folder.mkdir(parents=True, exist_ok=True)
        return folder

    python = pinned["python"]
    with zipfile.ZipFile(fetch(python)) as archive:
        archive.extractall(home)
    shutil.copy2(home / "LICENSE.txt", texts(python))
    notices.append((python["name"], python["license"], python["home"], "moteur/python"))
    paths = next(home.glob("python*._pth"))
    paths.write_text(paths.read_text("utf-8") + "\nsite-packages\n", "utf-8")
    for wheel in pinned["wheels"]:
        with zipfile.ZipFile(fetch(wheel)) as archive:
            for name in archive.namelist():
                if ".dist-info/licenses/" in name and not name.endswith("/"):
                    (texts(wheel) / Path(name).name).write_bytes(archive.read(name))
                elif not name.endswith((".c", ".pyx", ".pxd", ".pxi")):
                    archive.extract(name, home / "site-packages")
        notices.append((wheel["name"], wheel["license"], wheel["home"], "moteur/python/site-packages"))
    for library in pinned["embedded"]:
        if "text" in library:
            shutil.copy2(fetch(library, "text"), texts(library) / "LICENSE.txt")
        notices.append((library["name"], library["license"], library["home"],
                        "moteur/python/site-packages/pyproj.libs/" + library["file"]))
    return notices


def bundle_linux_libraries(program):
    """Copie à côté du moteur tout ce qu'il charge, sauf la bibliothèque C."""
    libraries = {}
    for line in run("ldd", program, capture=True).splitlines():
        found = re.match(r"\s*(\S+) => (/\S+)", line)
        if found and not SYSTEM.match(found[1]):
            libraries[found[1]] = Path(found[2]).resolve()
        elif "not found" in line:
            sys.exit(f"bibliothèque manquante : {line.strip()}")
    if not any(name.startswith("libipopt") for name in libraries):
        sys.exit("le moteur n'est pas lié à IPOPT")
    packages = {}
    for name, path in libraries.items():
        shutil.copy2(path, ENGINE / name)
        run("patchelf", "--set-rpath", "$ORIGIN", ENGINE / name)
        owner = None
        for candidate in (path, Path(str(path).removeprefix("/usr"))):
            found = subprocess.run(["dpkg", "-S", str(candidate)], text=True, capture_output=True)
            if found.returncode == 0:
                owner = found.stdout.split(":")[0]
                break
        if owner is None:
            sys.exit(f"paquet d'origine inconnu : {path}")
        packages.setdefault(owner, []).append(name)
    run("patchelf", "--set-rpath", "$ORIGIN", program)
    notices = []
    for package, names in sorted(packages.items()):
        folder = LICENSES / "moteur" / package
        folder.mkdir(parents=True)
        shutil.copy2(f"/usr/share/doc/{package}/copyright", folder / "copyright")
        version, source = run("dpkg-query", "-W", "-f", "${Version} ${source:Package}", package, capture=True).split()
        notices.append((f"{package} {version}", f"voir moteur/{package}/copyright",
                        f"https://launchpad.net/ubuntu/+source/{source}", "moteur/" + ", ".join(sorted(names))))
    # Les notices Debian renvoient à ces textes communs.
    common = LICENSES / "moteur" / "textes-communs"
    common.mkdir()
    for name in ("Apache-2.0", "GPL-2", "GPL-3", "LGPL-2.1", "LGPL-3"):
        shutil.copy2(f"/usr/share/common-licenses/{name}", common / name)
    return notices


def license_texts(folder):
    pattern = re.compile(r"^(licen[sc]e|copying|notice|copyright|unlicense)", re.I)
    return [path for path in sorted(folder.iterdir()) if path.is_file() and pattern.match(path.name)]


def write_components(path, components):
    """Regroupe les notices, chaque texte n'apparaissant qu'une fois."""
    texts = {}
    with path.open("w", encoding="utf-8", newline="\n") as out:
        for (name, version), (license_id, home, folder) in sorted(components.items()):
            numbers = []
            for source in license_texts(folder):
                text = source.read_text("utf-8", errors="replace").strip()
                numbers.append(str(texts.setdefault(text, len(texts) + 1)))
            out.write(f"{name} {version}\n  Licence : {license_id}\n  Source : {home}\n")
            if numbers:
                out.write(f"  Textes : {', '.join(numbers)}\n")
        for text, number in texts.items():
            out.write(f"\n{'=' * 78}\nTexte {number}\n{'=' * 78}\n{text}\n")


def rust_components():
    components = {}
    triple = re.search(r"host: (\S+)", run("rustc", "-vV", capture=True))[1]
    for manifest, options in ((ROOT / "back" / "Cargo.toml", ["--features", "gazflow-server/nlp-ipopt"]),
                              (ROOT / "desktop" / "Cargo.toml", [])):
        data = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", triple,
                              "--manifest-path", manifest, *options, capture=True))
        for package in data["packages"]:
            if package["source"] is None:
                continue
            components[package["name"], package["version"]] = (
                package["license"] or package["license_file"] or "voir le texte",
                package["repository"] or f"https://crates.io/crates/{package['name']}",
                Path(package["manifest_path"]).parent)
    return components


def javascript_components():
    front = ROOT / "front"
    components = {}
    for key, entry in json.loads((front / "package-lock.json").read_text("utf-8"))["packages"].items():
        folder = front / key
        if not key or entry.get("dev") or not folder.is_dir():
            continue
        name = key.split("node_modules/")[-1]
        components[name, entry["version"]] = (entry.get("license", "voir le texte"),
                                              f"https://www.npmjs.com/package/{name}", folder)
    return components


def write_summary(native):
    lines = ["Composants tiers de GazFlow pour le bureau", "",
             "GazFlow est distribué sous les conditions de LICENSE. Les composants ci-dessous",
             "restent sous leurs propres licences, dont les textes accompagnent ce fichier.", "",
             "Bibliothèques du moteur de calcul",
             "Elles sont redistribuées sans modification de leur code. Le code source est disponible à",
             "l'adresse indiquée. Chacune est un fichier séparé, remplaçable par une version compatible.", ""]
    for name, license_id, home, files in native:
        lines += [name, f"  Licence : {license_id}", f"  Source : {home}", f"  Fichiers : {files}", ""]
    lines += ["Autres composants", "  rust.txt        bibliothèques Rust du moteur et de la fenêtre",
              "  javascript.txt  bibliothèques de l'interface", "",
              "Réseau d'exemple GasLib-11",
              "  Licence : CC BY 3.0, https://creativecommons.org/licenses/by/3.0/",
              "  © 2013 FAU Erlangen-Nuremberg, HU Berlin, LU Hannover, TU Darmstadt,",
              "  University Duisburg-Essen, WIAS Berlin, Zuse Institute Berlin.",
              "  Schmidt et al., GasLib, A Library of Gas Network Instances, Data 2(4), 40, 2017.",
              "  https://gaslib.zib.de/", ""]
    (LICENSES / "LISEZMOI.txt").write_text("\n".join(lines), "utf-8")


def assemble(work):
    shutil.rmtree(RESOURCES, ignore_errors=True)
    for folder in (ENGINE, LICENSES, RESOURCES / "exemples"):
        folder.mkdir(parents=True)
    env = {**ENGINE_TOOLCHAIN, "GAZFLOW_BUILD_REVISION": os.environ.get("GAZFLOW_BUILD_REVISION", "")}
    if WINDOWS:
        prefix, native = bundle_windows_ipopt(work)
        native += fetch_windows_python(work)
        env["GAZFLOW_IPOPT_DIR"] = str(prefix)
        # Aucune bibliothèque Microsoft à installer sur le poste.
        env["RUSTFLAGS"] = "-C target-feature=+crt-static"

    front = ROOT / "front"
    run("npm", "ci", "--no-audit", "--no-fund", cwd=front)
    run("npx", "quasar", "build", cwd=front)
    shutil.copytree(front / "dist" / "spa-build", RESOURCES / "interface")

    back = ROOT / "back"
    run("cargo", "build", "--release", "--locked", "-p", "gazflow-server", "--features", "nlp-ipopt",
        "--bin", "gazflow-back", cwd=back, env=env)
    name = "gazflow-back.exe" if WINDOWS else "gazflow-back"
    program = ENGINE / name
    shutil.copy2(target_dir(back / "Cargo.toml") / "release" / name, program)
    if not WINDOWS:
        native = bundle_linux_libraries(program)

    fetch_example(work)
    write_components(LICENSES / "rust.txt", rust_components())
    write_components(LICENSES / "javascript.txt", javascript_components())
    write_summary(native)
    shutil.copy2(ROOT / "LICENSE", LICENSES / "LICENSE")


def check_engine():
    """Refuse un paquet dont le moteur ne vérifie pas une nomination avec IPOPT."""
    env = {key: value for key, value in os.environ.items() if key != "LD_LIBRARY_PATH"}
    env["GAZFLOW_DATA_DIR"] = str(RESOURCES / "exemples")
    if WINDOWS:
        env["PATH"] = str(Path(os.environ["SystemRoot"]) / "System32")
    done = subprocess.run([ENGINE / ("gazflow-back.exe" if WINDOWS else "gazflow-back"), "run",
                           ROOT / "docs" / "testing" / "calcul-pointe.json"],
                          env=env, capture_output=True, text=True, encoding="utf-8")
    if done.returncode != 0:
        sys.exit(f"contrôle IPOPT en échec, code {done.returncode}\n{done.stderr}")
    print("Contrôle IPOPT réussi, nomination de pointe vérifiée par rejeu.")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--assemble-only", action="store_true", help="préparer desktop/resources sans installateur")
    args = parser.parse_args()
    # Limit the engine, window and Tauri packaging builds on a workstation.
    os.environ.setdefault("CARGO_BUILD_JOBS", "1")
    work = Path(os.environ.get("GAZFLOW_DESKTOP_WORK", ROOT / "desktop" / "work"))
    work.mkdir(parents=True, exist_ok=True)
    assemble(work)
    check_engine()
    if args.assemble_only:
        return
    run("cargo", "test", "--release", "--locked", cwd=ROOT / "desktop")
    bundles = "nsis" if WINDOWS else "deb,appimage"
    run("npx", "-y", TAURI_CLI, "build", "--bundles", bundles, "--", "--locked", cwd=ROOT / "desktop")
    out = ROOT / "desktop" / "dist"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir()
    built = target_dir(ROOT / "desktop" / "Cargo.toml") / "release" / "bundle"
    for pattern in ("nsis/*.exe", "deb/*.deb", "appimage/*.AppImage"):
        for path in built.glob(pattern):
            shutil.copy2(path, out / path.name)
            print(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}")


if __name__ == "__main__":
    main()
