"""Le crayon de la panthère : des courbes passées par des points posés à la main, remplies, modelées par une lumière en
aplats, cernées. Tout se dessine à S fois la taille, en pixels d'écran d'une cellule de 9 × 20, l'animal tourné vers la
gauche, y vers le haut et le sol à 0. panthere.py dit ce qu'on dessine."""

import os

import cv2
import numpy as np

cv2.setNumThreads(1)
S = int(os.environ.get("FINESSE", 8))  # points de dessin par pixel d'écran
L, H = 224, 100  # la feuille, en pixels d'écran
AVANT = 26  # la marge devant l'animal : la course s'allonge
SOL = 92  # le rang du sol sur la feuille


def hexa(c):
    return np.array([(c >> 16) & 255, (c >> 8) & 255, c & 255], np.float32)


def vers(p):
    """Des points du dessin aux points de la feuille."""
    p = np.asarray(p, np.float32).reshape(-1, 2)
    return np.stack([(p[:, 0] + AVANT) * S, (SOL - p[:, 1]) * S], 1)


def courbe(pts, ferme=False, n=12):
    """Une courbe de Catmull-Rom (centripète) par les points."""
    p = np.asarray(pts, np.float64)
    m = len(p)
    if ferme:
        q = np.vstack([p[-1], p, p[0], p[1]])
        seg = m
    else:
        q = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
        seg = m - 1
    out = []
    for i in range(seg):
        p0, p1, p2, p3 = q[i], q[i + 1], q[i + 2], q[i + 3]
        t0 = 0.0
        t1 = t0 + max(np.hypot(*(p1 - p0)), 1e-6) ** 0.5
        t2 = t1 + max(np.hypot(*(p2 - p1)), 1e-6) ** 0.5
        t3 = t2 + max(np.hypot(*(p3 - p2)), 1e-6) ** 0.5
        t = np.linspace(t1, t2, n, endpoint=False)[:, None]
        a1 = (t1 - t) / (t1 - t0) * p0 + (t - t0) / (t1 - t0) * p1
        a2 = (t2 - t) / (t2 - t1) * p1 + (t - t1) / (t2 - t1) * p2
        a3 = (t3 - t) / (t3 - t2) * p2 + (t - t2) / (t3 - t2) * p3
        b1 = (t2 - t) / (t2 - t0) * a1 + (t - t0) / (t2 - t0) * a2
        b2 = (t3 - t) / (t3 - t1) * a2 + (t - t1) / (t3 - t1) * a3
        out.append((t2 - t) / (t2 - t1) * b1 + (t - t1) / (t2 - t1) * b2)
    out = np.vstack(out)
    return out if ferme else np.vstack([out, p[-1]])


def vide():
    return np.zeros((H * S, L * S), np.uint8)


def plein(pts, lisse=True, m=None):
    """L'intérieur d'un contour fermé."""
    m = vide() if m is None else m
    c = courbe(pts, True) if lisse else np.asarray(pts)
    cv2.fillPoly(m, [np.round(vers(c) * 16).astype(np.int32)], 255, cv2.LINE_8, 4)
    return m


def trait(pts, larges, lisse=True, m=None):
    """Un trait plein, de largeur variable (les rayons, aux points ou répartis le long)."""
    m = vide() if m is None else m
    c = courbe(pts, False, 24) if lisse else np.asarray(pts, np.float64)
    d = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(c, axis=0).T))])
    k = max(int(d[-1] * 4), 2)
    t = np.linspace(0, d[-1], k)
    x, y = np.interp(t, d, c[:, 0]), np.interp(t, d, c[:, 1])
    r = profil(larges, t / d[-1])
    q = vers(np.stack([x, y], 1))
    for (a, b), e in zip(q, r):
        cv2.circle(m, (int(round(a * 16)), int(round(b * 16))), max(int(round(e * S * 16)), 1), 255, -1, cv2.LINE_8, 4)
    return m


def profil(v, t):
    """Une grandeur donnée le long de 0..1 : une liste à pas égal, ou des couples (où, combien)."""
    if np.isscalar(v):
        return np.full_like(np.asarray(t, np.float64), v)
    v = list(v)
    if np.isscalar(v[0]):
        xs, ys = np.linspace(0, 1, len(v)), np.array(v, float)
    else:
        xs, ys = np.array([a for a, _ in v], float), np.array([b for _, b in v], float)
    # une interpolation douce, sans dépasser (cosinus)
    t = np.asarray(t, np.float64)
    i = np.clip(np.searchsorted(xs, t, side="right") - 1, 0, len(xs) - 2)
    f = np.clip((t - xs[i]) / (xs[i + 1] - xs[i]), 0, 1)
    f = f * f * (3 - 2 * f)
    return ys[i] * (1 - f) + ys[i + 1] * f


def flou(a, r):
    """Un flou de r pixels d'écran."""
    return cv2.GaussianBlur(a, (0, 0), max(r * S, 0.01)) if r > 0 else a


def marche_douce(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


LUMIERE = np.array([-0.38, 0.78, 0.50])
LUMIERE /= np.linalg.norm(LUMIERE)


def relief(m, rond):
    """La hauteur d'une forme gonflée : `rond`, où la pente s'arrête, en pixels d'écran."""
    d = cv2.distanceTransform(m, cv2.DIST_L2, 5) / S
    t = np.clip(d / rond, 0, 1)
    return np.sqrt(np.clip(1 - (1 - t) ** 2, 0, 1)) * rond


def jour(h, doux=0.8):
    """La lumière reçue par un relief, de -1 à 1."""
    h = flou(h.astype(np.float32), doux)
    gx = cv2.Sobel(h, cv2.CV_32F, 1, 0, ksize=3) / 8 * S
    gy = cv2.Sobel(h, cv2.CV_32F, 0, 1, ksize=3) / 8 * S
    n = 1 / np.sqrt(gx * gx + gy * gy + 1)
    return (-gx * LUMIERE[0] + gy * LUMIERE[1] + LUMIERE[2]) * n


def aplats(j, gamme, seuils, bord=0.05):
    """La lumière en aplats : une gamme de couleurs du sombre au clair, changée à chaque seuil."""
    c = np.empty(j.shape + (3,), np.float32)
    c[:] = hexa(gamme[0])
    for s, g in zip(seuils, gamme[1:]):
        k = marche_douce(s - bord, s + bord, j)[..., None]
        c = c * (1 - k) + hexa(g) * k
    return c


class Feuille:
    """Ce qui est déjà peint : la couleur et la couverture."""

    def __init__(self):
        self.c = np.zeros((H * S, L * S, 3), np.float32)
        self.a = np.zeros((H * S, L * S), np.float32)

    def poser(self, m, c, k=1.0):
        """Peint `c` (une couleur ou une image) où `m` (0..255 ou 0..1) couvre."""
        m = m.astype(np.float32) / 255 if m.dtype == np.uint8 else m
        m = np.clip(m * k, 0, 1)
        if isinstance(c, (int, np.integer)):
            c = hexa(c)
        self.c = self.c * (1 - m[..., None]) + c * m[..., None]
        self.a = np.maximum(self.a, m)

    def teinter(self, m, c, k=1.0):
        """Change la couleur de ce qui est déjà peint, sans rien ajouter à la silhouette."""
        m = m.astype(np.float32) / 255 if m.dtype == np.uint8 else m
        m = np.clip(m * k, 0, 1) * (self.a > 0.5)
        if isinstance(c, (int, np.integer)):
            c = hexa(c)
        self.c = self.c * (1 - m[..., None]) + c * m[..., None]

    def cerner(self, m, large, c):
        """Le contour d'une forme, hors d'elle."""
        k = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * int(large * S) + 1,) * 2)
        self.poser(cv2.dilate(m, k), c)

    def reduire(self, taille=None):
        """L'image finale, RGBA : à la taille d'écran, ou à une autre."""
        w, h = taille or (L, H)
        a = cv2.resize(self.a, (w, h), interpolation=cv2.INTER_AREA)
        c = cv2.resize(self.c * self.a[..., None], (w, h), interpolation=cv2.INTER_AREA)
        c = c / np.maximum(a, 1e-4)[..., None]
        return np.dstack([np.clip(c + 0.5, 0, 255), np.clip(a * 255 + 0.5, 0, 255)]).astype(np.uint8)
