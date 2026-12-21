"""Premier saut de pression du tube de William-Louis et al. (1998), unités SI."""

from math import sqrt

P, RHO, G = 100000.0, 1.23, 1.4
C = sqrt(G * P / RHO)
ECART = 15000.0


def racine(f, a, b):
    """Résidu croissant en pression sur la branche retenue."""
    if not f(a) <= 0 <= f(b):
        raise ValueError("Onde hors de la branche supposée")
    for _ in range(60):
        p = (a + b) / 2
        if f(p) < 0:
            a = p
        else:
            b = p
    return (a + b) / 2


def choc(p):
    """Vitesse du gaz, densité aval, vitesse du choc dans le gaz BP au repos."""
    vitesse = sqrt(((G + 1) * p + (G - 1) * P) / (2 * RHO))
    u = (p - P) / (RHO * vitesse)
    return u, RHO * vitesse / (vitesse - u), vitesse


def detente(p, amont, c):
    return 2 * c / (G - 1) * (1 - (p / amont)**((G - 1) / (2 * G)))


def enthalpie(p, rho, u):
    return G * p / ((G - 1) * rho) + u**2 / 2


def jonction(sorties, ecart=ECART):
    if sorties not in (2, 3) or ecart <= 0:
        raise ValueError("Cas inconnu")
    hp = P + ecart
    # Température initiale commune, donc même célérité HP et BP.
    incident = racine(lambda p: choc(p)[0] - detente(p, hp, C), P, hp)
    ui, ri, vi = choc(incident)
    ci = sqrt(G * incident / ri)

    def etats(p):
        # Entrée après la détente réfléchie, puis sortie avant le contact.
        ue = ui + detente(p, incident, ci)
        re = ri * (p / incident)**(1 / G)
        us, _, _ = choc(p)
        rs = G * p / ((G - 1) * (enthalpie(p, re, ue) - us**2 / 2))
        return ue, re, us, rs

    def residu(p):
        ue, re, us, rs = etats(p)
        return sorties * rs * us - re * ue

    p = racine(residu, P, incident)
    ue, re, us, rs = etats(p)
    he, hs = enthalpie(p, re, ue), enthalpie(p, rs, us)
    if not (0 < us < ue < sqrt(G * p / re) and 0 < rs < re):
        raise ValueError("État inadmissible au nœud")
    return dict(incident_pa=incident-P, transmis_pa=p-P, reflechi_pa=p-incident,
                transmission=(p-P)/(incident-P), reflexion=(p-incident)/(incident-P),
                vitesse_incidente_m_s=vi, vitesse_transmise_m_s=choc(p)[2],
                defaut_masse=abs(residu(p))/(re*ue),
                defaut_energie=abs(re*ue*he-sorties*rs*us*hs)/(re*ue*he))


if __name__ == "__main__":
    for n in (2, 3):
        print(f"{n} sorties, acoustique, en Pa", ECART/2, ECART/(n+1), ECART/(n+1)-ECART/2)
        print(jonction(n))
