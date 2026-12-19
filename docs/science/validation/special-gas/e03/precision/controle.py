"""Reconstruct the normal hydrogen E03 density checks from immutable local evidence."""
import argparse
import ast
from collections import Counter
import csv
from decimal import Decimal
from hashlib import sha256
from html.parser import HTMLParser
from itertools import product
import json
from math import ceil, exp, fsum, isfinite
from pathlib import Path
import re
import tarfile

import os

E03 = Path(__file__).resolve().parents[1]
ROOT = E03.parents[4]
ARTICLE = Path(os.environ.get("E03_HTML", "h2.html"))
LOG = Path(os.environ.get("E03_LOG", "e03.log"))
CSV, GRID = E03/"h2.csv", E03/"grid.json"
SHA = {
    ARTICLE: "ea366625eb9cfb98cffaa24221f5e0d0ffcc73b7cc164dc8687441f84abe45ae",
    CSV: "fef9e600f66eaf19aae06d94bbeeccd37deac849681a3bf1f4b6ca99b3521742",
    GRID: "711cc2b02ca82b0e11cbd7c94322a1cf172fe8c153d8959175b9807606ec9c52",
}
CRATE_SHA = "6b23f2dc2a9f68008dc6519f23d917d72a6a41f8a84111c0a4291531c682709d"
HEADER = "temperature_k,pressure_mpa,density_kg_m3,u_relative_percent"
LIMIT = .005


def need(ok,why):
    if not ok:
        raise ValueError(why)


def default_crate():
    if "E03_CRATE" in os.environ:
        return Path(os.environ["E03_CRATE"])
    found = list((Path.home()/".cargo/registry/cache").glob("*/aga8-0.6.1.crate"))
    need(len(found)==1,"Indiquer le chemin de l’archive locale aga8 0.6.1")
    return found[0]


def read_coefficients(crate):
    """Use only the locked coefficient data. No external executable or Rust code is loaded."""
    need(sha256(crate.read_bytes()).hexdigest()==CRATE_SHA,"Archive aga8 incompatible")
    lock = (ROOT/"back/Cargo.lock").read_text()
    need(re.search('name = "aga8"\nversion = "0.6.1"\nsource = "[^"]+"\nchecksum = "'+CRATE_SHA+'"',lock),
         "Dépendance différente")
    with tarfile.open(crate) as src:
        text = src.extractfile("aga8-0.6.1/src/gerg2008const.rs").read().decode()

    def table(name):
        block = text.split("const "+name+":")[1].split(" = ",1)[1].split(";")[0]
        return ast.literal_eval(re.sub("//.*","",block))
    return table


def pure_parameters(table,index):
    mass,tc,dc = (table(k)[index] for k in ("MMI_GERG","TC","DC"))
    need(table("GTIJ")[index][index]==tc and table("GVIJ")[index][index]==1/dc
         and all(table(k)[index][index]==1. for k in ("BVIJ","BTIJ")), "Réduction du corps pur")
    n = table("KPOL")[index]+table("KEXP")[index]
    coeff = list(zip(*(table(k)[index][1:n+1] for k in ("NOIK","DOIK","TOIK","COIK")),strict=True))
    return mass,tc,dc,coeff


def bisect_density(pressure,p,hi):
    lo = 0.
    need(pressure(lo) <= p <= pressure(hi),"Racine hors encadrement")
    # Independent bisection in mass density and SI. No GERG library is invoked.
    for _ in range(54):
        mid = (lo+hi)/2
        if pressure(mid) < p:
            lo = mid
        else:
            hi = mid
    return (lo+hi)/2


def read_equation(crate):
    table = read_coefficients(crate)
    mass,tc,dc,coeff = pure_parameters(table,15)
    need((mass,tc,dc)==(2.01588,33.19,14.94),"Index de H2")
    r = table("RGERG")/(mass/1000.)  # J/(kg K)
    rho_reducing = dc*mass          # mol/L times g/mol, numerically kg/m³
    need(len(coeff)==14 and sum(c==0 for *_,c in coeff)==5,"Termes du modèle")

    def density(t,p):
        need(250 <= t <= 400 and 1e5 <= p <= 21e6,"État hors plage E03")
        terms = [(a*(tc/t)**e,d,c) for a,d,e,c in coeff]

        def pressure(rho):
            delta = rho/rho_reducing
            def contribution(a,d,c):
                k = delta**c if c else 0.
                return a * delta**d * exp(-k) * (d-c*k)
            z = 1.+fsum(contribution(*s) for s in terms)
            return rho*r*t*z

        return bisect_density(pressure,p,p/(r*t))
    return density


class Table(HTMLParser):
    def __init__(self):
        super().__init__()
        self.active = self.reading = False
        self.rows = []

    def handle_starttag(self,tag,attrs):
        if tag=="section" and dict(attrs).get("id")=="Tab6":
            self.active = True
        if not self.active:
            return
        if tag=="tr":
            self.row = []
        if tag in ("td","th"):
            self.cell = ""
            self.reading = True

    def handle_data(self,data):
        if self.reading:
            self.cell += data

    def handle_endtag(self,tag):
        if not self.active:
            return
        if tag in ("td","th"):
            self.reading = False
            self.row.append(" ".join(self.cell.split()))
        if tag=="tr":
            self.rows.append(self.row)
        if tag=="table":
            self.active = False


def table6(text):
    parser = Table()
    parser.feed(text)
    rows = parser.rows
    need(len(rows)==153 and rows[0]==["T/K","p/MPa","ρexp/(kg · m−3)","102Uc(ρexp)/ρexp",
                                     "102(ρexp−ρEOS)/ρEOS"], "Colonnes et unités de la table 6")
    need(rows[102]==["2024 data with new sinker calibration"],"Campagne non identifiée")
    data = [("2026",*row) for row in rows[1:102]]+[("2024",*row) for row in rows[103:]]
    need(all(len(row)==6 for row in data),"Lignes de la table 6 incomplètes")
    return data


def check_csv(rows,raw):
    need(raw.splitlines()[0]==HEADER,"En-tête CSV incompatible")
    for number,(source,target) in enumerate(zip(rows,csv.reader(raw.splitlines()[1:]),strict=True),1):
        need(list(source[1:5])==target,f"Écart de transcription à la mesure {number}")


def mpa_pa(p):
    pressure = Decimal(p)*1_000_000
    need(pressure.is_finite() and pressure==int(pressure) and pressure>0,"Précision de pression inattendue")
    return int(pressure)


def expanded(rho,u):
    return rho*u/100.


def outside(value,rho,u):
    return abs(value-rho)>expanded(rho,u)


def leachman_error(d):
    # Table 6 gives 100*(exp-EOS)/EOS, E03 uses 100*(EOS-exp)/exp.
    return -d/(1+d/100.)


def stats(errors,count):
    ordered = sorted(map(abs,errors))
    n = len(errors)
    return dict(n=n,bias=fsum(errors)/n,p95=ordered[ceil(n*.95)-1],max=ordered[-1],outside_U=count)


def confirm(label,s,log):
    expected = (f"E03 {label} n={s['n']} bias={s['bias']:.9f} p95={s['p95']:.9f} "
                f"max={s['max']:.9f} outside_U={s['outside_U']}")
    need(sum(l.endswith(expected) for l in log.splitlines())==1,"Agrégat Rust différent, attendu "+expected)


def item(eq,i,source):
    campaign,temp,pressure,measured,u,d = source
    t,p,rho,u = float(temp),mpa_pa(pressure),float(measured),float(u)
    need(33.145<t and 1_296_400<p,"État non couvert")
    need(all(isfinite(x) and x>0 for x in (t,p,rho,u)), "Mesure ou incertitude invalide")
    calculated = eq(t,p)
    relative = (calculated-rho)/rho
    published = float(d.replace("−","-"))
    other = leachman_error(published)
    other_corners = [abs(leachman_error(published+dd))>u+du
                     for dd,du in product((-.0005,.0005),repeat=2)]
    return dict(observation=i,csv_line=i+1,campaign=campaign,temperature_k=t,pressure_pa_abs=p,
                phase="supercritical",density_kg_m3=rho,expanded_percent=u,expanded_kg_m3=expanded(rho,u),
                reconstructed_gerg_kg_m3=calculated,error_percent=100*relative,
                ratio_to_U=abs(calculated-rho)/expanded(rho,u),outside_U=outside(calculated,rho,u),
                threshold_pass=abs(relative)<=LIMIT,leachman_error_percent=other,
                leachman_outside_U=abs(other)>u,
                leachman_display_sensitive=any(other_corners) and not all(other_corners))


def display_sensitivity(eq,row):
    # Decimal display corners only, not a new uncertainty or an acceptance margin.
    t,p = row["temperature_k"],row["pressure_pa_abs"]
    rho,u = row["density_kg_m3"],row["expanded_percent"]
    values = [eq(t+dt,p+dp) for dt,dp in product((-.0005,.0005),(-50.,50.))]
    return sum(outside(v,rho+dr,u+du)
               for v,dr,du in product(values,(-.0005,.0005),(-.0005,.0005)))


def audit(eq, article=ARTICLE, journal=LOG):
    hashes = {article:SHA[ARTICLE],CSV:SHA[CSV],GRID:SHA[GRID]}
    for path,sha in hashes.items():
        need(sha256(path.read_bytes()).hexdigest()==sha,"Empreinte différente pour "+path.name)
    rows = table6(article.read_text())
    check_csv(rows,CSV.read_text())
    raw_log = journal.read_bytes()
    log = raw_log.decode()
    observed = [item(eq,i,row) for i,row in enumerate(rows,1)]
    campaigns = []
    for label,group in ((HEADER,observed),("H2 2026",observed[:101]),
                        ("H2 2024 recalibrated",observed[101:])):
        s = stats([x["error_percent"]/100 for x in group],sum(x["outside_U"] for x in group))
        confirm(label,s,log)
        campaigns.append(dict(label=label,**s))
    grid = json.loads(GRID.read_text())
    checks = []
    for phase in ("supercritical_gas","supercritical"):
        errors = [(eq(g["t_k"],g["p_pa"])-g["density_kg_m3"])/g["density_kg_m3"]
                  for g in grid["points"] if g["fluid"]=="Hydrogen" and g["phase"]==phase]
        result = stats(errors,"n/a")
        confirm("HEOS Hydrogen "+phase+" density",result,log)
        checks.append(dict(phase=phase,**result))
    hits = [x for x in observed if x["outside_U"]]
    for x in hits:
        x["display_corners_outside_of_16"] = display_sensitivity(eq,x)
    high = [x for x in observed if x["pressure_pa_abs"] >= 18_000_000]
    return dict(status="reproduced",evidence_sha256={p.name:s for p,s in hashes.items()}|{"aga8":CRATE_SHA, "rust_log":sha256(raw_log).hexdigest()},
                campaigns=campaigns,grid=checks,limit_relative=LIMIT,observations=observed,
                summary=dict(outside_ids=[x["observation"] for x in hits],
                             unique_p_t=len({(x["pressure_pa_abs"],x["temperature_k"]) for x in observed}),
                             at_least_18_mpa=len(high),outside_at_least_18_mpa=sum(x["outside_U"] for x in high),
                             above_U=sum(x["error_percent"]>0 for x in hits),
                             below_minus_U=sum(x["error_percent"]<0 for x in hits),
                             threshold_failures=sum(not x["threshold_pass"] for x in observed),
                             leachman_outside_U=sum(x["leachman_outside_U"] for x in observed),
                             outside_both=sum(x["leachman_outside_U"] for x in hits),
                             leachman_display_sensitive_ids=[x["observation"] for x in observed if x["leachman_display_sensitive"]],
                             outside_all_display_corners=sum(x["display_corners_outside_of_16"]==16 for x in hits),
                             by_nominal_temperature_k=dict(Counter(round(x["temperature_k"]) for x in hits))))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--crate", type=Path)
    args = parser.parse_args()
    try:
        report = audit(read_equation(args.crate or default_crate()))
        print(json.dumps(report,indent=2,ensure_ascii=False,allow_nan=False))
        return 0
    except (ValueError,TypeError,ArithmeticError,KeyError,OSError,IndexError,tarfile.TarError) as error:
        print(json.dumps(dict(status="incomplete",reason=str(error)),ensure_ascii=False))
        return 2


if __name__=="__main__":
    raise SystemExit(main())
