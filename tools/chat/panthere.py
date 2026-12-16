"""La panthère du Diorama, dessinée : sa tête, son dos, ses pattes, ses rosettes, posés point par point, et chacune de ses
poses (trait.py tient le crayon).

    python tools/chat/panthere.py                      écrit rendu/pet/panthere.webp, que rendu/src/forge/chat.rs lit
    python tools/chat/panthere.py essai.png marche 3   une planche d'essai : marche, course, arret, tourne ou dort
"""

import math
import sys

import cv2
import numpy as np

from trait import *

# le pelage, du sombre au clair ; la crème du ventre ; les pattes de l'autre côté
OR = [0x7E4A20, 0xB0742C, 0xD89C40, 0xF0BE68, 0xFBDD98]
CREME = [0xB08A60, 0xDDBF92, 0xF4E2BC, 0xFDF2D6, 0xFFFBEC]
LOIN = [0x4E2E18, 0x70461E, 0x8E5E28, 0xA87434, 0xB88440]
SEUILS = [0.02, 0.34, 0.66, 0.88]
NOIR = 0x1C1216  # le contour, presque noir, chaud
BRUN = 0x3A2014  # les taches
COEUR = 0xB27028  # le cœur d'une rosette
VERT, VERT_CLAIR, VERT_SOMBRE = 0x35C878, 0xB4FFC4, 0x147A50

CONTOUR = 1.25
INTERIEUR = 0.8


def tourner(p, a, o=(0, 0)):
    p = np.asarray(p, np.float64).reshape(-1, 2) - o
    c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
    return np.stack([p[:, 0] * c - p[:, 1] * s, p[:, 0] * s + p[:, 1] * c], 1) + o


# ---------------------------------------------------------------------------------------------------------------------
# le corps : une échine, et de part et d'autre le dos et le ventre. (le long de 0..1, combien)

DOS = [(0, 5), (0.07, 9.5), (0.2, 14.2), (0.34, 12.6), (0.52, 11.4), (0.7, 12.8), (0.83, 13.2), (0.94, 9.5), (1, 5)]
VENTRE = [(0, 6), (0.08, 14), (0.2, 18.6), (0.36, 17.8), (0.55, 15), (0.72, 11.8), (0.85, 12), (0.95, 9), (1, 5)]


class Echine:
    def __init__(self, pts, souffle=0.0, epaule=0.0):
        self.c = courbe(pts, n=24)
        d = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(self.c, axis=0).T))])
        self.d = d / d[-1]
        self.souffle, self.epaule = souffle, epaule if isinstance(epaule, tuple) else (epaule, 0.0)

    def ou(self, s, t):
        """Le point à `s` le long de l'échine, à `t` au-dessus (1 : le dos, -1 : le ventre)."""
        s, t = np.atleast_1d(np.asarray(s, float)), np.atleast_1d(np.asarray(t, float))
        x, y = np.interp(s, self.d, self.c[:, 0]), np.interp(s, self.d, self.c[:, 1])
        e = 0.02
        dx = np.interp(s + e, self.d, self.c[:, 0]) - np.interp(s - e, self.d, self.c[:, 0])
        dy = np.interp(s + e, self.d, self.c[:, 1]) - np.interp(s - e, self.d, self.c[:, 1])
        n = np.hypot(dx, dy)
        nx, ny = -dy / n, dx / n
        dos = profil(DOS, s) + self.epaule[0] * np.exp(-(((s - 0.2) / 0.06) ** 2)) + self.epaule[1] * np.exp(-(((s - 0.27) / 0.05) ** 2))
        ventre = profil(VENTRE, s) + self.souffle * np.exp(-(((s - 0.45) / 0.22) ** 2))
        k = np.where(t > 0, t * dos, t * ventre)
        return np.stack([x + nx * k, y + ny * k], 1)

    def contour(self):
        s = np.linspace(0, 1, 60)
        return np.vstack([self.ou(s, np.ones(60)), self.ou(s[::-1], -np.ones(60))])


# ---------------------------------------------------------------------------------------------------------------------
# les rosettes : des pétales sombres autour d'un cœur plus fauve. (le long, en travers, taille, tour, pétales)

ROSETTES = [
    (0.30, 0.62, 3.6, 10, 3), (0.42, 0.66, 3.9, 80, 3), (0.545, 0.62, 3.8, 190, 3), (0.665, 0.66, 3.9, 30, 3), (0.79, 0.70, 3.6, 140, 3),
    (0.355, 0.08, 4.0, 200, 3), (0.48, 0.12, 4.2, 330, 3), (0.605, 0.10, 4.0, 110, 3), (0.725, 0.16, 3.6, 250, 3),
    (0.41, -0.42, 3.3, 60, 2), (0.535, -0.40, 3.3, 170, 2), (0.65, -0.42, 2.9, 300, 2),
]
# les taches pleines, sur l'échine et au bord du ventre. (le long, en travers, rayon)
TACHES = [(0.235, 0.86, 1.3), (0.36, 0.92, 1.2), (0.485, 0.93, 1.3), (0.605, 0.93, 1.2), (0.73, 0.94, 1.3), (0.86, 0.9, 1.2),
          (0.34, -0.72, 1.1), (0.47, -0.76, 1.1), (0.6, -0.74, 1.0), (0.70, -0.55, 1.0)]


def rosette(f, o, r, tour, n, k=1.0):
    """Une rosette : le cœur, puis deux ou trois pétales inégaux, jamais un anneau fermé."""
    cx, cy = o
    t = np.linspace(0, 2 * math.pi, 14, endpoint=False)
    cr = np.stack([cx + np.cos(t) * r * 0.66, cy + np.sin(t) * r * 0.56], 1)
    f.teinter(plein(cr), COEUR, 0.7 * k)
    # les pétales : (début, fin, écart du centre, épaisseur), tournés ensemble
    formes = {3: [(8, 112, 1.0, 1.0), (150, 222, 1.06, 1.12), (258, 330, 0.94, 0.9)], 2: [(0, 130, 1.0, 1.0), (178, 300, 1.02, 1.1)]}[n]
    for a0, a1, e, g in formes:
        a = np.radians(np.linspace(a0, a1, 5) + tour)
        p = np.stack([cx + np.cos(a) * r * e, cy + np.sin(a) * r * 0.84 * e], 1)
        f.teinter(trait(p, np.array([0.5, 1.05, 1.15, 0.95, 0.45]) * g), BRUN, k)


def tache(f, o, r, a=0, k=1.0, long=1.5):
    t = np.linspace(0, 2 * math.pi, 10, endpoint=False)
    p = tourner(np.stack([np.cos(t) * r * long, np.sin(t) * r], 1), a) + o
    f.teinter(plein(p), BRUN, k)


# ---------------------------------------------------------------------------------------------------------------------
# les membres


def deux_os(a, b, l1, l2, sens):
    """Le coude (ou le genou) entre `a` et `b` ; `sens` : de quel côté il plie."""
    d = np.subtract(b, a).astype(float)
    n = np.hypot(*d)
    n = min(n, (l1 + l2) * 0.999)
    u = d / max(np.hypot(*d), 1e-6)
    x = (l1 * l1 - l2 * l2 + n * n) / (2 * n)
    h = math.sqrt(max(l1 * l1 - x * x, 0))
    return np.array([a[0] + u[0] * x - u[1] * h * sens, a[1] + u[1] * x + u[0] * h * sens]), np.array(a) + u * n


# la grosse patte, posée à plat, les doigts vers la gauche ; l'origine est la cheville, deux doigts au-dessus du sol
PATTE = [(3.6, 3.0), (4.0, -0.5), (3.4, -3.9), (-2.0, -4.5), (-7.0, -4.4), (-8.6, -2.6), (-7.6, 0.0), (-4.4, 1.6), (-2.6, 3.4)]
DOIGTS = [[(-5.3, -4.3), (-5.5, -2.9), (-4.7, -1.8)], [(-2.3, -4.4), (-2.5, -3.0), (-1.8, -2.0)]]


def membre(pts, rayons, pied, angle, grosseur=1.0):
    """La silhouette d'une patte entière : ses os, son épaisseur, sa patte."""
    return plein(tourner(np.array(PATTE) * grosseur, angle) + pied, m=trait(pts, rayons))


def peindre_membre(f, m, pts, pied, angle, loin, fondu, corps=None, taches=(), grosseur=1.0):
    """Une patte ; celle de ce côté se fond dans le corps au-dessus de `fondu` (y0, y1), son trait s'éteint avec elle."""
    j = jour(relief(m, 6.5), 0.7)
    yy = (SOL - (np.arange(H * S) + 0.5) / S)[:, None] * np.ones((1, L * S), np.float32)
    visible = trace = np.ones_like(yy)
    if not loin:
        dans = cv2.erode(corps, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (3 * S + 1,) * 2))
        visible = 1 - marche_douce(fondu[0], fondu[1], yy) * flou(dans.astype(np.float32) / 255, 0.4)
        trace = 1 - marche_douce(fondu[0], fondu[1], yy) * (corps > 0)
    k = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * int((CONTOUR if loin else 1.0) * S) + 1,) * 2)
    f.poser(cv2.dilate(m, k).astype(np.float32) / 255 * np.minimum(visible, trace), NOIR)
    f.poser(m.astype(np.float32) / 255 * visible, aplats(j - (0.12 if loin else 0), LOIN if loin else OR, SEUILS))
    # le bout des pattes, crème
    if not loin:
        bout = plein(tourner(np.array([(5, -2.6), (-3, -1.8), (-9, 0.5), (-10, -6), (5, -6)]) * grosseur, angle) + pied)
        f.teinter(flou(np.minimum(bout, m).astype(np.float32) / 255, 0.35), 0xFBE6B8, 0.55)
    q = courbe(pts, n=24)
    d = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(q, axis=0).T))])
    d /= d[-1]
    for (s, e, r) in taches:
        tache(f, np.array([np.interp(s, d, q[:, 0]) + e, np.interp(s, d, q[:, 1])]), r, 10, 0.5 if loin else 1.0, 1.35)
    for dt in DOIGTS:
        f.teinter(trait(tourner(np.array(dt) * grosseur, angle) + pied, 0.42), NOIR, 0.5 if loin else 0.8)


# ---------------------------------------------------------------------------------------------------------------------
# la tête, de trois quarts vers la gauche ; l'origine est le milieu du crâne

CRANE = [(-4.5, 12.4), (2.5, 12.8), (8.6, 10.8), (12.6, 6.0), (14.0, 0.4), (13.6, -5.2), (9.6, -9.8), (4.0, -11.6), (-1.4, -12.6), (-6.6, -14.4),
         (-12.4, -14.6), (-15.8, -12.2), (-17.4, -8.4), (-17.2, -4.4), (-14.6, -0.6), (-13.6, 3.6), (-12.2, 8.4), (-9.2, 11.2)]
MUSEAU = [(-14.4, -0.8), (-10.6, -0.6), (-6.4, -2.2), (-3.4, -5.0), (-3.0, -8.6), (-5.2, -11.2), (-9.0, -11.4), (-12.6, -10.6), (-16.2, -10.8), (-17.4, -8.4), (-17.2, -4.4)]
MENTON = [(-14.8, -10.4), (-9.4, -11.0), (-7.4, -12.4), (-8.4, -14.2), (-12.4, -14.6), (-15.4, -12.6)]
JOUE = [(-4.0, -4.4), (0.0, -4.4), (4.0, -5.6), (7.4, -8.2), (6.4, -11.2), (1.0, -12.6), (-6.0, -14.6), (-7.0, -10.0)]
OREILLE = [(4.6, 10.0), (4.4, 14.4), (6.8, 17.6), (10.8, 17.8), (13.6, 14.8), (13.6, 9.6), (11.4, 6.6)]
OREILLE_IN = [(6.4, 11.2), (6.5, 14.2), (8.2, 15.9), (10.6, 15.6), (11.9, 13.2), (11.2, 10.0)]
OREILLE_L = [(-11.4, 8.6), (-12.6, 12.2), (-11.6, 15.6), (-8.6, 16.6), (-5.6, 14.6), (-4.8, 11.4)]
OREILLE_L_IN = [(-10.4, 10.6), (-10.9, 13.0), (-9.7, 14.6), (-7.7, 13.8), (-6.9, 11.8)]


def tete(f, o, angle=0.0, oeil=1.0, oreille=0.0, taille=1.0):
    """La tête au bout du cou. `oeil` : 1 ouvert, 0 fermé ; `oreille` : de combien de degrés l'oreille se couche."""
    P = lambda p: tourner(np.asarray(p, float) * taille, angle) + o
    R = lambda p: tourner(p, -oreille, (9, 8))
    sur = lambda p, m: np.minimum(plein(P(p)), m).astype(np.float32) / 255
    # l'oreille du fond
    ol = plein(P(OREILLE_L))
    f.cerner(ol, CONTOUR, NOIR)
    f.poser(ol, 0x9A6428)
    f.poser(plein(P(OREILLE_L_IN)), 0xD9AE82)
    # l'oreille proche, qui peut frémir : le revers sombre, la conque crème
    crane, om = plein(P(CRANE)), plein(P(R(OREILLE)))
    f.cerner(cv2.max(crane, om), CONTOUR, NOIR)
    f.poser(om, aplats(jour(relief(om, 3), 0.4), OR, SEUILS))
    f.poser(plein(P(R(OREILLE_IN))), 0xF4DAB2)
    f.teinter(plein(P(R([(6.7, 11.0), (7.2, 13.6), (9.0, 13.8), (10.2, 11.0)]))), 0xB07A58, 0.95)
    # le crâne, le museau qui avance, le menton dessous
    h = relief(crane, 10) + flou(relief(plein(P(MUSEAU)), 5) * 0.8, 0.5) + flou(relief(plein(P(MENTON)), 2.4) * 0.5, 0.3)
    j = jour(h, 0.8)
    f.poser(crane, aplats(j, OR, SEUILS))
    clair = aplats(j + 0.16, CREME, SEUILS)
    for z, r in [(JOUE, 0.9), (MUSEAU, 0.25), (MENTON, 0.2), ([(-14.0, 4.2), (-13.4, 7.2), (-11.2, 7.8), (-10.4, 5.4)], 0.3), ([(-6.4, 5.2), (-5.2, 8.2), (-1.4, 8.4), (1.0, 6.0), (-2.4, 5.8)], 0.3)]:
        f.teinter(flou(sur(z, crane), r), clair)
    # l'arête du nez, plus claire, entre les deux yeux
    f.teinter(flou(sur([(-10.6, 8.0), (-7.6, 8.0), (-9.0, 2.0), (-10.2, -2.2), (-14.0, -2.2), (-12.6, 2.6)], crane), 0.8), OR[3], 0.55)
    # les taches du front, en rangs ; les joues en files
    for x, y, r in [(-8.4, 10.4, 0.75), (-5.4, 11.0, 0.85), (-2.2, 11.2, 0.9), (1.4, 11.0, 0.9), (-7.0, 8.6, 0.6), (-4.0, 9.5, 0.65), (-0.6, 9.5, 0.7), (3.0, 8.6, 0.85),
                    (5.4, 5.9, 1.05), (9.6, 5.2, 1.05), (7.2, 2.6, 1.15), (11.6, 1.4, 1.05), (5.2, -0.6, 1.0), (9.0, -1.2, 1.15), (6.6, -4.2, 0.95), (11.4, -4.6, 1.0)]:
        tache(f, P((x, y))[0], r * taille, angle + 18, 1.0, 1.3)
    # le pinceau sombre du coin de l'œil vers la joue, la larme vers la gueule
    f.teinter(trait(P([(-0.2, 2.4), (2.0, 1.6), (3.6, 0.2)]), [0.75, 0.6, 0.3]), BRUN)
    f.teinter(trait(P([(-7.0, 0.8), (-7.6, -1.4), (-6.8, -3.4)]), [0.8, 0.65, 0.3]), BRUN)
    # les yeux : une amande en biais, cernée, l'iris émeraude, la paupière droite et sévère
    for (cx, cy, lx, ly, pa) in [(-3.5, 2.5, 3.6, 2.2, -0.9), (-12.3, 2.5, 1.5, 2.0, -0.35)]:
        if oeil > 0.15:
            e = oeil
            am = [(cx - lx, cy - 1.0 * e), (cx - lx * 0.4, cy + ly * 0.62 * e), (cx + lx * 0.35, cy + ly * 0.95 * e), (cx + lx, cy + 0.9 * e), (cx + lx * 0.5, cy - ly * 0.7 * e), (cx - lx * 0.35, cy - ly * 0.95 * e)]
            a = plein(P(am))
            f.cerner(a, 0.8, NOIR)
            f.poser(a, VERT)
            dans = lambda m, c: f.poser(np.minimum(a, m), c)
            dans(plein(P([(cx - lx, cy + 0.2), (cx + lx, cy + 1.1), (cx + lx, cy + 4), (cx - lx, cy + 4)]), False), VERT_SOMBRE)
            dans(plein(P([(cx - lx, cy - 0.9), (cx + lx, cy - 0.5), (cx + lx, cy - 4), (cx - lx, cy - 4)]), False), 0x86F4A8)
            dans(trait(P([(cx + pa, cy + ly), (cx + pa, cy - ly)]), 0.7 * taille), 0x0C0A0E)
            dans(trait(P([(cx + pa + 1.15, cy + 0.75)]* 2 + np.array([[0, 0], [0.1, 0]])), 0.5 * taille), 0xFFFFFF)
        else:
            f.teinter(trait(P([(cx - lx, cy - 0.2), (cx - lx * 0.1, cy - 1.1), (cx + lx, cy + 0.3)]), 0.62), NOIR)
    # la truffe large, le sillon, la gueule
    f.poser(plein(P([(-17.3, -2.9), (-15.6, -1.5), (-12.4, -1.5), (-11.2, -2.6), (-12.6, -4.4), (-14.2, -5.3), (-16.2, -4.7)])), 0x8A4640)
    f.teinter(trait(P([(-16.4, -2.4), (-15.0, -1.9), (-12.6, -2.0)]), 0.35), 0xC98478)
    f.teinter(trait(P([(-14.2, -5.2), (-14.1, -7.8)]), 0.42), NOIR)
    f.teinter(trait(P([(-16.8, -9.6), (-15.6, -9.7), (-14.1, -7.9), (-12.2, -10.0), (-8.8, -10.6), (-5.6, -9.4), (-4.0, -7.6)]), [0.45, 0.55, 0.5, 0.6, 0.55, 0.5, 0.3]), NOIR)
    for x, y in [(-10.6, -5.0), (-8.2, -5.6), (-9.8, -7.0), (-7.0, -7.4)]:
        tache(f, P((x, y))[0], 0.4, 0, 0.75, 1)


# la tête de face, le temps d'un demi-tour : une moitié, l'autre est son miroir

FACE = [(0, 12.8), (5.5, 12.4), (10.6, 9.4), (13.8, 4.0), (14.4, -1.6), (12.4, -6.8), (8.0, -10.8), (5.0, -13.6), (0, -14.6)]
FACE_MUSEAU = [(0, 0.4), (3.6, -0.6), (6.8, -4.0), (7.2, -8.2), (4.8, -10.8), (0, -10.4)]
FACE_OREILLE = [(6.0, 10.0), (7.2, 14.6), (10.4, 17.2), (14.2, 16.0), (15.6, 12.0), (14.0, 6.8), (10.4, 6.6)]
FACE_OREILLE_IN = [(8.0, 11.0), (9.0, 14.0), (11.2, 15.2), (13.4, 14.0), (13.8, 11.2), (12.2, 9.0)]


def tete_face(f, o, oeil=1.0):
    miroir = lambda p: [(-x, y) for x, y in p]
    entier = lambda p: np.array(p + miroir(p)[-2:0:-1]) + o
    cotes = lambda p: [np.array(p, float) + o, np.array(miroir(p), float) + o]
    crane = plein(entier(FACE))
    om = vide()
    for q in cotes(FACE_OREILLE):
        plein(q, m=om)
    f.cerner(cv2.max(crane, om), CONTOUR, NOIR)
    f.poser(om, aplats(jour(relief(om, 3), 0.4), OR, SEUILS))
    for q in cotes(FACE_OREILLE_IN):
        f.poser(plein(q), 0xF4DAB2)
    for q in cotes([(8.4, 10.8), (9.4, 13.0), (11.4, 13.2), (12.2, 10.8)]):
        f.teinter(plein(q), 0xB07A58, 0.95)
    mus = plein(entier(FACE_MUSEAU))
    j = jour(relief(crane, 10) + flou(relief(mus, 5) * 0.8, 0.5), 0.8)
    f.poser(crane, aplats(j, OR, SEUILS))
    clair = aplats(j + 0.16, CREME, SEUILS)
    f.teinter(flou(np.minimum(plein(np.array([(-10, -5), (0, -3), (10, -5), (8, -14), (0, -16), (-8, -14)]) + o), crane).astype(np.float32) / 255, 0.9), clair)
    f.teinter(mus, clair)
    for q in cotes([(2.6, 5.4), (4.4, 8.4), (8.0, 8.0), (9.2, 5.6), (6.0, 5.8)]):
        f.teinter(flou(plein(q).astype(np.float32) / 255, 0.3), clair)
    for x, y, r in [(2.0, 10.8, 0.85), (5.4, 10.4, 0.85), (3.6, 9.0, 0.65), (0.0, 9.2, 0.65), (11.4, 4.6, 1.0), (11.8, 0.8, 1.1), (10.6, -3.0, 1.0)]:
        for k in ([1, -1] if x else [1]):
            tache(f, (o[0] + k * x, o[1] + y), r, 20 * k, 1.0, 1.2)
    for k in (1, -1):
        K = lambda p: np.array([(k * x, y) for x, y in p]) + o
        f.teinter(trait(K([(9.0, 1.6), (11.0, 0.4)]), [0.7, 0.3]), BRUN)
        f.teinter(trait(K([(3.0, 0.6), (3.2, -1.6), (4.6, -3.4)]), [0.8, 0.65, 0.3]), BRUN)
        cx, cy, lx, ly = 5.8, 2.3, 3.1, 2.1
        a = plein(K([(cx - lx, cy - 1.0), (cx - lx * 0.35, cy + ly * 0.7), (cx + lx * 0.4, cy + ly), (cx + lx, cy + 0.9), (cx + lx * 0.45, cy - ly * 0.75), (cx - lx * 0.35, cy - ly * 0.95)]))
        f.cerner(a, 0.8, NOIR)
        f.poser(a, VERT)
        f.poser(np.minimum(a, plein(K([(cx - lx, cy + 0.2), (cx + lx, cy + 1.1), (cx + lx, cy + 4), (cx - lx, cy + 4)]), False)), VERT_SOMBRE)
        f.poser(np.minimum(a, plein(K([(cx - lx, cy - 0.9), (cx + lx, cy - 0.5), (cx + lx, cy - 4), (cx - lx, cy - 4)]), False)), 0x86F4A8)
        f.poser(np.minimum(a, trait(K([(cx - 0.2, cy + ly), (cx - 0.2, cy - ly)]), 0.7)), 0x0C0A0E)
        e = np.array([(k * (cx - 0.2) + 1.1, cy + 0.75)]) + o
        f.poser(np.minimum(a, trait(np.vstack([e, e + 0.05]), 0.5)), 0xFFFFFF)
        f.teinter(trait(K([(0, -6.4), (1.6, -8.6), (4.4, -8.8), (6.0, -7.2)]), [0.5, 0.6, 0.55, 0.3]), NOIR)
        for x, y in [(3.6, -4.4), (5.2, -5.8), (3.4, -6.4)]:
            tache(f, K([(x, y)])[0], 0.4, 0, 0.75, 1)
    f.poser(plein(entier([(0, -1.2), (2.4, -1.4), (2.9, -2.6), (1.4, -4.2), (0, -4.8)])), 0x8A4640)
    f.teinter(trait(np.array([(-1.5, -2.0), (1.5, -2.0)]) + o, 0.35), 0xC98478)
    f.teinter(trait(np.array([(0, -4.6), (0, -6.6)]) + o, 0.42), NOIR)


# ---------------------------------------------------------------------------------------------------------------------
# l'animal entier

DEBOUT = dict(
    echine=[(33, 48), (52, 47.5), (74, 48), (98, 48.5), (123, 48.5)],
    tete=(20, 53), tete_a=0.0,
    av=((41, 4.6), 0), av_l=((51, 4.6), 0), ar=((117, 4.6), 0), ar_l=((107, 4.6), 0),
    queue=[(119, 54), (131, 49), (137, 34), (142, 17), (152, 9), (163, 12), (168, 20)],
)


def dessiner(p):
    f = Feuille()
    e = Echine(p["echine"], p.get("souffle", 0.0), p.get("epaule", 0.0))
    # la queue, longue et épaisse, d'égale grosseur, le bout noir
    q = p["queue"]
    m = trait(q, [(0, 4.6), (0.2, 3.7), (0.8, 3.4), (0.95, 3.3), (1, 2.8)])
    f.cerner(m, CONTOUR, NOIR)
    f.poser(m, aplats(jour(relief(m, 3.4), 0.5) - 0.05, OR, SEUILS))
    c = courbe(q, n=24)
    d = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(c, axis=0).T))])
    d /= d[-1]
    T = lambda s: np.array([np.interp(s, d, c[:, 0]), np.interp(s, d, c[:, 1])])
    def travers(s):
        u = T(s + 0.02) - T(s - 0.02)
        u /= np.hypot(*u)
        return np.array([-u[1], u[0]])
    for s, n0, r in [(0.09, 1.2, 1.25), (0.155, -1.6, 1.05), (0.225, 1.4, 1.35), (0.3, -1.5, 1.15), (0.365, 1.5, 1.4), (0.44, -1.5, 1.2), (0.5, 1.4, 1.45), (0.575, -1.4, 1.25)]:
        n, u = travers(s), T(s + 0.02) - T(s - 0.02)
        u /= np.hypot(*u)
        f.teinter(np.minimum(m, trait([T(s) + n * n0 - u * 1.0, T(s) + n * n0 * 1.15 + u * 1.0], r)), BRUN)
    for s, r in [(0.655, 1.2), (0.745, 1.4), (0.835, 1.6)]:
        n = travers(s)
        f.teinter(np.minimum(m, trait([T(s) - n * 5, T(s) + n * 5], r)), BRUN)
    f.teinter(np.minimum(m, trait([T(v) for v in np.linspace(0.925, 1, 4)], 4.5)), BRUN)

    epaule, hanche = e.ou(0.16, -0.05)[0], e.ou(0.86, 0.05)[0]

    def devant(pied, a, loin):
        ch = np.array(pied, float)
        o = epaule + ((8, -3) if loin else (0, 0))
        o = o + (0.36 * (ch[0] + 7 - o[0]), 0)  # l'omoplate glisse avec la patte
        coude, _ = deux_os(o, ch + (1.2, 6), 15.5, 24.5, -1)
        poignet = ch + (1.6, 6.5)
        pts = [o, (o + coude) / 2 + (0.5, 0), coude, (coude + poignet) / 2 + (-0.3, 0), poignet, ch + (0.4, 1.0)]
        return membre(pts, [8.6, 8.2, 6.4, 5.0, 4.2, 4.0], ch, a), pts, ch, a, loin, (26, 40), None, [(0.42, -2, 1.2), (0.5, 2.2, 1.2), (0.6, -1.6, 1.1), (0.7, 1.6, 1.1), (0.8, -1.2, 0.9)]

    def derriere(pied, a, loin):
        ch = np.array(pied, float)
        o = hanche + ((-5, -1) if loin else (0, 0))
        o = o + (0.12 * (ch[0] - 6 - o[0]), 0)
        jarret = ch + tourner((5.5, 14.0), a * 0.6)[0]
        genou, _ = deux_os(o, jarret, 19, 18.5, -1)
        pts = [o, (o + genou) / 2 + (2.6, 0), genou + (2.0, 0), (genou + jarret) / 2 + (0.6, 0.6), jarret, (jarret + ch) / 2 + (-0.4, 0.5), ch + (0.6, 1.0)]
        return membre(pts, [10.0, 10.0, 7.6, 5.2, 3.9, 3.7, 3.9] if loin else [12.0, 12.0, 8.8, 5.6, 4.0, 3.8, 4.0], ch, a), pts, ch, a, loin, (24, 40), None, [(0.56, -1.4, 1.1), (0.66, 0.6, 1.1), (0.76, -0.2, 1.0), (0.87, 0.4, 0.9)]

    for g in (derriere(*p["ar_l"], True), devant(*p["av_l"], True)):
        peindre_membre(f, *g)
    ar, av = derriere(*p["ar"], False), devant(*p["av"], False)

    # le corps et le cou, d'une pièce
    corps = plein(e.contour(), False)
    to = np.array(p["tete"], float)
    nuque = e.ou(0.15, 0.25)[0]
    cou = [nuque, (nuque + to) / 2 + (1, 0.5), to + (4, -1)]
    corps = trait(cou, [14.5, 12.4, 10.5], m=corps)
    f.cerner(corps, CONTOUR, NOIR)
    # modelé avec ses deux pattes de ce côté : l'épaule et la cuisse n'ont pas d'ombre en travers
    proches = cv2.max(av[0], ar[0])
    j = jour(relief(cv2.max(corps, proches), 14), 1.6)
    f.poser(corps, aplats(j, OR, SEUILS))
    s = np.linspace(0, 1, 40)
    ventre = np.vstack([e.ou(s, -0.62 + 0.12 * np.sin(s * 9)), e.ou(s[::-1], -1.4 * np.ones(40))])
    v = np.minimum(plein(ventre, False), corps)
    v = trait([to + (2, -10), (to + nuque) / 2 + (-4, -12), e.ou(0.04, -0.7)[0]], [4, 4.5, 5], m=v)
    v = np.minimum(v, corps).astype(np.float32) / 255
    v = flou(v, 1.1) * (1 - flou(proches.astype(np.float32) / 255, 0.6))
    f.teinter(v, aplats(j + 0.25, CREME, SEUILS))

    for (a, b, r, tour, n) in ROSETTES:
        rosette(f, e.ou(a, b)[0], r, tour, n)
    for (a, b, r) in TACHES:
        tache(f, e.ou(a, b)[0], r, 5)
    # les taches du cou
    for k, n, r in [(0.2, 6, 1.5), (0.45, 8.5, 1.3), (0.62, 3, 1.4), (0.35, 0, 1.6), (0.75, 8, 1.1), (0.55, -3.5, 1.2), (0.1, -5, 1.5)]:
        tache(f, nuque * (1 - k) + to * k + (0, n), r, 25)

    for g in (ar, av):
        peindre_membre(f, *g[:6], corps, g[7])
    # les rosettes de l'épaule et de la cuisse, par-dessus
    for dx, dy, r, tour, n in [(2, 6, 3.4, 60, 3), (-5, -1, 3.0, 200, 2), (4, -4.5, 3.2, 320, 3)]:
        rosette(f, epaule + (dx, dy), r, tour, n)
    for dx, dy, r, tour, n in [(1, 4.5, 3.8, 20, 3), (-7, -5, 3.5, 140, 3), (4, -6.5, 3.4, 260, 3)]:
        rosette(f, hanche + (dx, dy), r, tour, n)
    if p.get("de_face"):
        tete_face(f, to)
    else:
        tete(f, to, p["tete_a"], p.get("oeil", 1.0), p.get("oreille", 0.0))
    return f


def pas(t, appui, course, leve, orteil):
    """Un pied au fil de son tour : posé de `t` = 0 à `appui`, il recule avec le sol ; puis il se lève et revient devant.
    Rend (en travers du repos, hauteur, angle de la patte : les doigts vers le bas)."""
    t = t % 1.0
    a = course * appui / 2
    if t < appui:
        u = t / appui
        talon = marche_douce(0.62, 1.0, u)
        return -a + 2 * a * u, 0.0, orteil * talon
    u = (t - appui) / (1 - appui)
    e = u * u * (3 - 2 * u)
    return a - 2 * a * e, leve * math.sin(math.pi * u ** 0.8), orteil * (1 - marche_douce(0.0, 0.75, u)) - 10 * math.sin(math.pi * u) * u


def poser_pied(x0, t, appui, course, leve, orteil):
    dx, dy, a = pas(t, appui, course, leve, orteil)
    # le talon se lève autour des doigts, qui restent au sol
    r = tourner((7.0, 4.6), a)[0] if a > 0 else np.array([7.0, 4.6])
    return (x0 + dx - 7.0 + r[0], dy + r[1]), a


FOULEE = 72.0  # huit tics d'une colonne de neuf pixels


def marche(k, n=8):
    """Le pas du félin : postérieur, antérieur du même côté, puis l'autre côté, un quart de tour entre chaque."""
    p = k / n
    onde = lambda d, f=1: math.sin(2 * math.pi * (f * p + d))
    ap, tour = 0.62, FOULEE
    av = poser_pied(41, p - 0.25, ap, tour, 6.5, 42)
    av_l = poser_pied(50, p - 0.75, ap, tour, 6.0, 42)
    ar = poser_pied(117, p, ap, tour, 4.5, 34)
    ar_l = poser_pied(110, p - 0.5, ap, tour, 4.5, 34)
    # le garrot monte sur la patte qui porte (le milieu de son appui), chaque épaule à son tour
    e1 = 2.6 * max(math.cos(2 * math.pi * (p - 0.25 - ap / 2)), -0.6)
    e2 = 2.6 * max(math.cos(2 * math.pi * (p - 0.75 - ap / 2)), -0.6)
    b = 0.7 * onde(0.05, 2)
    h = 0.8 * onde(0.10)
    return dict(
        echine=[(33, 46.6 + b * 0.6), (52, 46.4 + b), (74, 46.6), (98, 47.4 - b), (123, 47.4 - b * 0.8 + h)],
        epaule=(e1, e2),
        tete=(19.5 + 0.5 * onde(0.3, 2), 51.6 + 0.5 * onde(0.0, 2)), tete_a=0.0,
        av=av, av_l=av_l, ar=ar, ar_l=ar_l,
        queue=[(119, 52.6 + h), (131, 47.5 + h), (138 + 0.6 * onde(0.1), 33), (143.5 + 1.6 * onde(-0.05), 17), (153.5 + 2.2 * onde(-0.15), 8.6), (164.5 + 2.6 * onde(-0.25), 11.5 + 1.4 * onde(-0.3)), (169.5 + 2.6 * onde(-0.32), 19.5 + 2.2 * onde(-0.36))],
    )


def arret(k, oeil=1.0, oreille=0.0):
    """Debout, elle ne bouge pas : le flanc se soulève, le bout de la queue se balance (seize temps)."""
    o = lambda d: math.sin(2 * math.pi * (k / 16 + d))
    p = dict(DEBOUT)
    s = o(0)
    p.update(souffle=0.9 + 0.9 * s, oeil=oeil, oreille=oreille,
             echine=[(x, y + 0.35 * s) for x, y in DEBOUT["echine"]], tete=(20, 53 + 0.5 * o(-0.08)),
             queue=DEBOUT["queue"][:3] + [(142 + 0.6 * o(0.2), 17), (152 + 1.4 * o(0.12), 9 - 0.3 * o(0.1)), (163 + 2.4 * o(0.02), 12 + 1.6 * o(0.0)), (167.5 + 3.4 * o(-0.06), 20 + 2.4 * o(-0.1))])
    return p


# Le demi-tour : elle se ramasse et te regarde, passe de face, puis l'image retournée de la première.
TOURNE = dict(
    echine=[(50, 46), (62, 46), (76, 46.5), (90, 47), (106, 47)], epaule=1.5, de_face=True,
    tete=(43, 51.5), tete_a=0, av=((52, 4.6), 0), av_l=((63, 5.6), 10), ar=((103, 4.6), 0), ar_l=((92, 4.6), 0),
    queue=[(103, 52), (115, 49), (122, 36), (126, 20), (134, 11), (143, 13), (147, 20)],
)


def de_face():
    """Le milieu du demi-tour : le poitrail, deux pattes devant, la croupe derrière."""
    f = Feuille()
    x = 78
    q = [(x + 10, 44), (x + 24, 42), (x + 31, 28), (x + 33, 15), (x + 41, 8.5), (x + 49, 12)]
    m = trait(q, [4.4, 3.8, 3.5, 3.4, 3.3, 2.8])
    f.cerner(m, CONTOUR, NOIR)
    f.poser(m, aplats(jour(relief(m, 3.4), 0.5) - 0.12, OR, SEUILS))
    c = courbe(q, n=24)
    for k in (30, 48, 66):
        tache(f, c[k], 1.6, 60)
    for k in range(82, 97, 7):
        n = np.subtract(c[min(k + 2, len(c) - 1)], c[k - 2])
        n = np.array([-n[1], n[0]]) / np.hypot(*n)
        f.teinter(np.minimum(m, trait([c[k] - n * 5, c[k] + n * 5], 1.3)), BRUN)
    f.teinter(np.minimum(m, trait(c[-14:], 4.5, False)), BRUN)
    # les postérieurs et la croupe, dans l'ombre
    for k in (-1, 1):
        m = plein([(x + k * 6, 30), (x + k * 19, 34), (x + k * 21, 22), (x + k * 17, 12), (x + k * 18.5, 3), (x + k * 14, 0.6), (x + k * 8, 1), (x + k * 8, 12)])
        f.cerner(m, CONTOUR, NOIR)
        f.poser(m, aplats(jour(relief(m, 6), 0.7) - 0.1, LOIN, SEUILS))
    m = plein([(x - 19, 34), (x - 20, 46), (x - 14, 56), (x, 60), (x + 14, 56), (x + 20, 46), (x + 19, 34), (x + 12, 27), (x, 25), (x - 12, 27)])
    f.cerner(m, CONTOUR, NOIR)
    f.poser(m, aplats(jour(relief(m, 13), 1.4) - 0.04, OR, SEUILS))
    for dx, dy, r, t, n in [(-13, 50, 3.2, 30, 3), (13.5, 49, 3.2, 200, 3), (-15.5, 40, 3.0, 120, 3), (15.5, 39, 3.0, 300, 3)]:
        rosette(f, (x + dx, dy), r, t, n)
    # le poitrail et les deux pattes de devant
    for k in (-1, 1):
        ch = x + k * 8
        m = trait([(ch + k * 1.5, 38), (ch + k * 1.0, 26), (ch, 14), (ch, 5)], [8.0, 6.4, 4.8, 4.8])
        plein([(ch - 6, 3.2), (ch - 5, 6.2), (ch, 7.4), (ch + 5, 6.2), (ch + 6, 3.2), (ch + 5, 0.2), (ch, -0.1), (ch - 5, 0.2)], m=m)
        yy = (SOL - (np.arange(H * S) + 0.5) / S)[:, None] * np.ones((1, L * S), np.float32)
        v = 1 - marche_douce(27, 38, yy)
        f.poser(cv2.dilate(m, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * S + 1,) * 2)).astype(np.float32) / 255 * v, NOIR)
        f.poser(m.astype(np.float32) / 255 * v, aplats(jour(relief(m, 6.5), 0.7), OR, SEUILS))
        bout = np.minimum(plein([(ch - 8, 4.2), (ch, 5.4), (ch + 8, 4.2), (ch + 8, -2), (ch - 8, -2)], False), m)
        f.teinter(flou(bout.astype(np.float32) / 255, 0.4), 0xFBE6B8, 0.6)
        for d in (-1.9, 1.9):
            f.teinter(trait([(ch + d, 0.2), (ch + d * 0.95, 2.4)], 0.42), NOIR, 0.8)
        for dx, y in [(-2, 27), (2.2, 23), (-1.4, 18.5), (1.6, 14)]:
            tache(f, (ch + dx * k, y), 1.15, 10, 1, 1.3)
    poitrail = plein([(x - 7, 42), (x, 44), (x + 7, 42), (x + 6, 32), (x, 26.5), (x - 6, 32)])
    f.teinter(flou(poitrail.astype(np.float32) / 255, 1.0), 0xF4E2BC, 0.95)
    tete_face(f, np.array([x, 52.0]))
    return f


def dort(k, n=10, oreille=0.0):
    """Roulée en boule : le flanc monte et descend, la queue fait le tour et passe sous le menton."""
    s = 0.5 - 0.5 * math.cos(2 * math.pi * k / n)
    f = Feuille()
    g = lambda x, y: (x, y * (1 + 0.055 * s))
    boule = plein([g(*q) for q in [(22, 1), (14, 12), (22, 28), (38, 38), (57, 42), (76, 40.5), (92, 33), (101, 20), (100, 7), (90, 0.4), (56, 0)]])
    f.cerner(boule, CONTOUR, NOIR)
    cuisse = plein([g(*q) for q in [(60, 4), (60, 17), (67, 28), (79, 32), (92, 27), (98, 15), (95, 3), (78, 0.6)]])
    epaule = plein([g(*q) for q in [(26, 4), (27, 18), (34, 27), (45, 27), (51, 17), (50, 6), (40, 1)]])
    h = relief(boule, 17) + flou(relief(cuisse, 9) * 0.55, 0.8) + flou(relief(epaule, 7) * 0.4, 1.0)
    j = jour(h, 1.4)
    f.poser(boule, aplats(j, OR, SEUILS))
    for x, y, r, t, m in [(44, 33.5, 3.6, 20, 3), (55.5, 36.5, 3.7, 130, 3), (67, 36.5, 3.7, 250, 3), (78.5, 35, 3.5, 60, 3), (36, 25.5, 3.4, 300, 3), (48, 26, 3.7, 190, 3), (58, 27.5, 3.4, 80, 3), (45, 15.5, 3.3, 220, 2),
                          (70, 21.5, 3.6, 10, 3), (81.5, 25, 3.7, 150, 3), (91, 18.5, 3.3, 270, 3), (77, 12.5, 3.4, 330, 3), (66.5, 11, 2.9, 100, 2), (88, 9.5, 2.9, 200, 2), (54, 17, 2.8, 20, 2)]:
        rosette(f, g(x, y), r, t, m)
    for x, y in [(50, 40), (61, 41), (72, 40.2), (84, 36.4), (94, 28.5), (38, 35.6)]:
        tache(f, g(x, y), 1.2, 0)
    # la cuisse repliée : une ligne qui s'éteint en montant
    f.teinter(trait([g(*q) for q in [(60.5, 7), (60, 15), (64, 24), (71, 29.5)]], [0.6, 0.55, 0.45, 0.15]), NOIR, 0.85)
    # le pied arrière, glissé sous la cuisse
    m = plein([(48, 6.6), (46.4, 9.2), (48.6, 11.6), (54, 12.2), (62, 11.4), (66, 8.6), (62, 6), (52, 5.4)])
    f.cerner(m, 0.9, NOIR)
    f.poser(m, aplats(jour(relief(m, 3.4), 0.5), OR, SEUILS))
    f.teinter(np.minimum(m, plein([(44, 4), (44, 13), (51, 13), (51, 4)], False)), 0xFBE6B8, 0.55)
    # les deux pattes de devant, sous le menton
    for x0, y0 in [(9, 0), (2, -0.6)]:
        m = plein(np.array([(3.6, 1), (1.4, 3.6), (3.4, 6.8), (10, 8), (24, 8), (27, 4), (22, 0.8), (10, 0.6)]) + (x0, y0))
        f.cerner(m, 0.9, NOIR)
        f.poser(m, aplats(jour(relief(m, 3.4), 0.5), OR, SEUILS))
        f.teinter(np.minimum(m, plein(np.array([(0, 0), (0, 9), (7.5, 9), (7.5, 0)]) + (x0, y0), False)), 0xFBE6B8, 0.55)
        for d in (3.4, 5.4):
            f.teinter(trait(np.array([(1.8, d), (4.4, d + 0.1)]) + (x0, y0), 0.4), NOIR, 0.75)
    # la queue, qui fait le tour
    q = [(97, 17), (101, 8), (92, 3.6), (76, 3.4), (58, 3.2), (44, 3.4), (35, 5.0)]
    m = trait(q, [(0, 3.4), (0.2, 3.7), (0.8, 3.5), (1, 2.9)])
    f.cerner(m, CONTOUR * 0.9, NOIR)
    f.poser(m, aplats(jour(relief(m, 3.4), 0.5), OR, SEUILS))
    c = courbe(q, n=24)
    for i, e in [(34, 1.2), (44, -1.2), (54, 1.3), (64, -1.2), (74, 1.3), (84, -1.1)]:
        tache(f, c[i] + (0, e), 1.25, 0, 1, 1.4)
    for i in (95, 105, 115):
        f.teinter(np.minimum(m, trait([c[i] + (0, -5), c[i] + (-0.6, 5)], 1.35)), BRUN)
    f.teinter(np.minimum(m, trait(c[126:], 4.5, False)), BRUN)
    tete(f, np.array([23.0, 19.5 + 0.5 * s]), 6, 0.0, oreille)
    return f


# La course : six images, deux suspensions, l'échine qui s'ouvre et se referme. (x, y de la cheville, angle de la patte)
COURSE = [
    # l'envol étendu : tout s'allonge
    dict(echine=[(24, 48), (45, 50), (74, 50), (103, 51), (130, 52)], tete=(9, 56), tete_a=5, av=((-6, 27), -28), av_l=((4, 18), -18),
         ar=((166, 24), 100), ar_l=((160, 17), 100), queue=[(126, 57), (141, 62), (157, 62), (171, 57), (184, 56)]),
    # les antérieurs reçoivent
    dict(echine=[(28, 44), (49, 46.5), (75, 49), (101, 51.5), (127, 53)], tete=(12, 51), tete_a=0, av=((37, 4.6), 0), av_l=((21, 4.6), 0),
         ar=((153, 27), 108), ar_l=((139, 22), 88), queue=[(123, 58), (137, 65), (153, 68), (168, 64), (181, 60)]),
    # ils poussent, les postérieurs passent sous le ventre
    dict(echine=[(33, 45), (52, 48), (75, 51.5), (98, 53), (119, 50)], tete=(16, 52), tete_a=-3, av=((50.1, 8.1), 42), av_l=((39, 4.6), 0),
         ar=((108, 17), 45), ar_l=((97, 12), 25), queue=[(115, 56), (129, 64), (145, 68), (160, 65), (174, 59)]),
    # l'envol ramassé : le dos rond, les quatre pattes dessous
    dict(echine=[(37, 48), (55, 53), (76, 57), (96, 55), (112, 47)], tete=(20, 54), tete_a=-6, av=((66, 19), 70), av_l=((57, 13), 55),
         ar=((76, 12), -12), ar_l=((64, 9), -12), queue=[(109, 52), (124, 57), (140, 60), (155, 60), (169, 56)]),
    # les postérieurs reçoivent loin devant, les antérieurs se relèvent
    dict(echine=[(34, 52), (53, 55), (76, 55), (97, 51), (116, 46)], tete=(17, 59), tete_a=-2, av=((32, 25), 40), av_l=((42, 18), 50),
         ar=((72, 4.6), 0), ar_l=((86, 4.6), 0), queue=[(113, 50), (128, 50), (144, 50), (159, 50), (173, 52)]),
    # et détendent
    dict(echine=[(28, 53), (49, 54), (75, 51.5), (101, 48.5), (125, 47)], tete=(12, 61), tete_a=5, av=((4, 33), -5), av_l=((15, 24), 8),
         ar=((87.8, 6.9), 22), ar_l=((97.7, 8.4), 52), queue=[(121, 52), (136, 52), (152, 49), (167, 48), (181, 51)]),
]


# toutes les images, dans l'ordre de la planche : (rangée, image, comment la dessiner)
def images():
    v = [("marche", marche, (k,)) for k in range(8)] + [("course", dict, (c,)) for c in COURSE]
    v += [("arret", arret, (k,)) for k in range(16)]
    # l'œil se ferme et se rouvre ; l'oreille frémit, deux fois
    v += [("arret", arret, (5, 0.5)), ("arret", arret, (6, 0.0)), ("arret", arret, (7, 0.5)), ("arret", arret, (12, 1.0, 26.0)), ("arret", arret, (13, 1.0, 8.0)), ("arret", arret, (14, 1.0, 22.0))]
    v += [("tourne", dict, (TOURNE,)), ("tourne", de_face, ())]
    v += [("dort", dort, (k,)) for k in range(10)] + [("dort", dort, (0, 10, 24.0)), ("dort", dort, (1, 10, 10.0))]
    return v


def rendre(v, taille=None):
    _, f, a = v
    p = f(*a)
    return (dessiner(p) if isinstance(p, dict) else p).reduire(taille)


def voir(images, sortie, zoom=4, fond=(58, 52, 60), taille=None):
    """Une planche d'essai : chaque image à la taille réelle, puis grandie."""
    from PIL import Image
    w, h, n = max(i.shape[1] for i in images), max(i.shape[0] for i in images), len(images)
    col = 1 if n == 1 else max(1, 1200 // (w * zoom))
    lig = -(-n // col)
    o = Image.new("RGB", (max(w * min(n, 8), w * zoom * col), h * -(-n // 8) + h * zoom * lig), fond)
    for k, i in enumerate(images):
        im = Image.fromarray(i, "RGBA")
        o.paste(im, (w * (k % 8), h * (k // 8)), im)
        g = im.resize((i.shape[1] * zoom, i.shape[0] * zoom), 0)
        o.paste(g, (k % col * w * zoom, h * -(-n // 8) + k // col * h * zoom), g)
    o.save(sortie)


COLONNES, DOUBLE = 8, 2  # la planche : huit cases de front, à deux fois la taille d'écran d'une cellule de 9 × 20


def grande(v):
    return rendre(v, (L * DOUBLE, H * DOUBLE))


def planche(sortie):
    """La planche que chat.rs lit : une case par image, dans l'ordre de `images`."""
    from multiprocessing import Pool
    from PIL import Image
    v = images()
    with Pool(8) as b:
        cases = b.map(grande, v, 1)
    w, h = L * DOUBLE, H * DOUBLE
    o = np.zeros((h * -(-len(v) // COLONNES), w * COLONNES, 4), np.uint8)
    for k, i in enumerate(cases):
        o[k // COLONNES * h:(k // COLONNES + 1) * h, k % COLONNES * w:(k % COLONNES + 1) * w] = i
    o[o[..., 3] < 8] = 0
    Image.fromarray(o, "RGBA").save(sortie, lossless=True, quality=100, method=6)
    print(len(v), "images,", o.shape[1], "x", o.shape[0])


if __name__ == "__main__":
    from multiprocessing import Pool
    from pathlib import Path
    if len(sys.argv) < 2:
        planche(Path(__file__).resolve().parents[2] / "rendu" / "pet" / "panthere.webp")
        sys.exit()
    with Pool(6) as b:
        voir(b.map(rendre, [v for v in images() if v[0] == sys.argv[2]]), sys.argv[1], int(sys.argv[3]) if len(sys.argv) > 3 else 4)
