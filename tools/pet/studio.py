"""Les planches de Scorpheus et de Galadriel dessinées par Nano Banana 3 (Image Studio, 10-12-2026), mises au format du jeu.

python tools/pet/studio.py <dossier>   → rendu/pet/<planche>.webp pour chaque planche dont <dossier> tient toutes
                                          les sources, et dans tools/pet/studio/ un aperçu, un GIF par rangée, le rapport

<dossier> tient les planches qu'il a rendues, en PNG transparent (ou sur un magenta franc) : pet1 à pet4, marche,
forge1, forge2 (Scorpheus : scorpheus.webp, forge.webp), gala1 à gala3 (Galadriel : galadriel.webp) ; chacune une rangée par animation, dans l'ordre de RANGEES ci-dessous, les images de gauche à
droite ; et les calques d'accessoires, <accessoire>_<source>.png (ACCESSOIRES). Les prompts : nano_banana/20261210,
hors git.

Chaque image devient une case de CASE, découpée par taches (une pose est une tache d'un seul tenant), à une seule
échelle par planche (ses rangées debout ramenées à leur taille), le haut du corps sur la verticale de PIED, le sol de sa
rangée sur celui de la case : le saut décolle, le pas monte et descend. Ce que pet.rs lit (CASE, PIED, HAUTEUR_CASE)
doit rester égal à ce qu'écrit ce script.
"""
import os
import sys
from statistics import median

import numpy as np
from PIL import Image
from scipy import ndimage

for _f in (sys.stdout, sys.stderr):
    try:
        _f.reconfigure(encoding='utf-8')
    except (AttributeError, ValueError):
        pass

ICI = os.path.dirname(os.path.abspath(__file__))
PET = os.path.join(ICI, '..', '..', 'rendu', 'pet')
SORTIE = os.path.join(ICI, 'studio')  # ignoré par git

# le personnage à 396 px de haut, deux fois sa taille à l'écran pour une cellule de 19 px : le jeu le réduit toujours,
# ne l'agrandit jamais (user, 11-12 : « je veux que ça soit beau, donc passe les images à la bonne taille ») ; une
# case : l'épée de la trempe tendue à 264 px à gauche du corps, le marteau de la frappe (retournée) à 216 à droite,
# 412 de haut (balai, sommeil), la joie de Galadriel plus haut ; pet.rs : CASE, PIED, HAUTEUR_CASE
CASE = (504, 440)
PIED = (276, 430)
HAUTEUR = 396
COLONNES = 8

# la taille qu'une rangée donne au personnage, pour régler l'échelle de sa planche : debout, la crête à HAUTEUR ; en
# marche, un peu plus bas (sur pet1, la marche faisait 94 % du repos) ; None : ne compte pas (assis, sauté, penché)
DEBOUT, MARCHE = HAUTEUR, round(HAUTEUR * 0.945)

# planche du jeu, puis ses sources : (fichier rendu, [(source, [(animation, images, [(rangée, miroir)], taille)])])
# miroir : toute la rangée retournée (True), ou les seules images dont l'ensemble donne le rang ; une animation sans rangée est découpée (pour le compte) mais pas posée : remplacée par une autre source
RANGEES = {
    'scorpheus': [
        ('pet1', [('repos', 6, [(0, False)], DEBOUT), ('marche', 8, [], None), ('salut', 4, [(3, False)], DEBOUT),
                  ('saut', 5, [(4, False)], None)]),
        # la marche refaite seule, ses deux pas nommés (user, 10-12 : « pas sûr que les pas… soient bons »)
        ('marche', [('marche', 8, [(1, False), (2, True)], MARCHE)]),
        ('pet2', [('echec', 8, [(5, False)], None), ('attente', 6, [(6, False)], DEBOUT),
                  ('travail', 6, [(7, False)], DEBOUT), ('relecture', 6, [(8, False)], DEBOUT)]),
        ('pet3', [('assis', 4, [(9, False)], None), ('the', 4, [(10, False)], None), ('pain', 4, [(11, False)], None),
                  # ses trois premières images portent le balai sur l'autre épaule : retournées, la paille reste
                  # derrière lui tout le cycle
                  ('balai_marche', 8, [(12, {0, 1, 2}), (13, {3, 4, 5, 6, 7})], MARCHE)]),
        ('pet4', [('reflexion', 6, [(14, False)], DEBOUT), ('baillement', 4, [(15, False)], None),
                  ('gratte', 4, [(16, False)], DEBOUT), ('gourde', 4, [(17, False)], DEBOUT)]),
    ],
    # les gestes que Nano Banana a tournés vers la cour alors que l'outil va à gauche (l'enclume est à sa gauche) :
    # retournés (user, 10-12 : « lorsque le loup tape sur l'enclume, il n'est pas dans le bon sens »)
    'forge': [
        ('forge1', [('frappe', 4, [(0, True)], None), ('soufflet', 2, [(1, False)], DEBOUT),
                    ('trempe', 2, [(2, False)], DEBOUT)]),
        ('forge2', [('envoi', 7, [(3, False)], DEBOUT), ('balai', 5, [(4, False)], DEBOUT),
                    ('sommeil', 2, [(5, False)], None)]),
    ],
    # Galadriel, du capuchon à l'ourlet qui flotte (user, 10-12 : « il faudra faire pareil pour Galadriel et
    # l'améliorer aussi ») ; ses neuf premières rangées dans l'ordre de celles de Scorpheus
    'galadriel': [
        ('gala1', [('repos', 6, [(0, False)], DEBOUT), ('glisse', 8, [(1, False), (2, True)], None),
                   ('salut', 4, [(3, False)], None), ('joie', 5, [(4, False)], None)]),
        ('gala2', [('echec', 8, [(5, False)], None), ('attente', 6, [(6, False)], DEBOUT),
                   ('travail', 6, [(7, False)], None), ('relecture', 6, [(8, False)], DEBOUT)]),
        ('gala3', [('reflexion', 6, [(9, False)], DEBOUT), ('sommeil', 4, [(10, False)], None),
                   ('benediction', 6, [(11, False)], None), ('rangement', 6, [(12, False)], None)]),
    ],
}
NB_RANGEES = {'scorpheus': 18, 'forge': 6, 'galadriel': 13}

# les accessoires, chacun un calque par source : <accessoire>_<source>.png, de la taille de la source, l'accessoire
# seul à la place qu'il a sur le personnage (Nano Banana 3 les sort ainsi). Un accessoire n'entre dans le jeu
# (rendu/pet/<accessoire>_<planche>.webp) que quand toutes ses sources ont leur calque : sinon il apparaîtrait et
# disparaîtrait d'un moment à l'autre ; en attendant, son aperçu seul.
ACCESSOIRES = ['lunettes', 'bandeau', 'tablier', 'cire']


class Rapport:
    def __init__(self):
        self.lignes, self.alertes = [], 0

    def dit(self, s):
        self.lignes.append(s)
        print(s)

    def alerte(self, s):
        self.alertes += 1
        self.dit('  ALERTE : ' + s)


def rose(px):
    """Le magenta et ses voisins : plus de rouge et de bleu que de vert, ce que ni la fourrure, ni la cape, ni la
    crête n'ont."""
    return np.minimum(px[..., 0], px[..., 2]).astype(np.int32) - px[..., 1] > 40


def detourer(im, rap):
    """Le personnage seul, chaque pixel plein ou vide. Une vraie transparence est gardée ; un fond magenta franc est
    retiré par un remplissage depuis le bord, qui s'arrête au contour du personnage ; tout autre fond (un damier
    dessiné, un gris) est refusé : ses gris sont ceux de la fourrure."""
    px = np.array(im.convert('RGBA'))
    a = px[..., 3]
    bord = np.concatenate([a[:3].ravel(), a[-3:].ravel(), a[:, :3].ravel(), a[:, -3:].ravel()])
    if (bord < 128).mean() > 0.8:
        fond = a < 128
    else:
        cadre = np.concatenate([px[:3, :, :3].reshape(-1, 3), px[-3:, :, :3].reshape(-1, 3),
                                px[:, :3, :3].reshape(-1, 3), px[:, -3:, :3].reshape(-1, 3)])
        if rose(cadre).mean() < 0.6:
            rap.alerte('ni transparence ni magenta franc au bord : refusé')
            return None
        lab, _ = ndimage.label(rose(px))
        bordure = np.unique(np.concatenate([lab[0], lab[-1], lab[:, 0], lab[:, -1]]))
        fond = np.isin(lab, bordure[bordure > 0]) | rose(px)
    plein = ndimage.binary_opening(~fond & ~rose(px), np.ones((3, 3), bool))
    px[..., 3] = np.where(plein, 255, 0)
    px[~plein, :3] = 0
    return Image.fromarray(px, 'RGBA')


def poses(im, rap):
    """Ses poses, rangée par rangée, de gauche à droite : chaque grande tache est une pose ; une petite (une étincelle,
    la vapeur, un outil détaché) rejoint la pose dont la boîte la contient, ou s'en va. Chaque pose garde son bas
    dans la planche (`info['bas']`)."""
    a = np.asarray(im)[..., 3] > 127
    lab, n = ndimage.label(a, np.ones((3, 3), bool))
    if not n:
        return []
    boites = ndimage.find_objects(lab)
    tailles = ndimage.sum(a, lab, range(1, n + 1))
    grandes = [i for i in range(n) if tailles[i] >= 0.15 * tailles.max()]
    groupes = {i: [i] for i in grandes}
    for i in range(n):
        if i in groupes:
            continue
        ys, xs = boites[i]
        cy, cx = (ys.start + ys.stop) / 2, (xs.start + xs.stop) / 2
        hote = [g for g in grandes if boites[g][0].start <= cy <= boites[g][0].stop
                and boites[g][1].start - 20 <= cx <= boites[g][1].stop + 20]
        if hote:
            groupes[hote[0]].append(i)
    out = []
    for membres in groupes.values():
        y0, y1 = min(boites[m][0].start for m in membres), max(boites[m][0].stop for m in membres)
        x0, x1 = min(boites[m][1].start for m in membres), max(boites[m][1].stop for m in membres)
        px = np.array(im)[y0:y1, x0:x1]
        px[~np.isin(lab[y0:y1, x0:x1], [m + 1 for m in membres])] = 0
        p = Image.fromarray(px, 'RGBA')
        p.info['bas'] = y1
        p.info['boite'] = (x0, y0, x1, y1)
        out.append(((y0 + y1) / 2, x0, p))
    hm = median(p.height for _, _, p in out)
    if any(p.height > 1.6 * hm for _, _, p in out):
        rap.alerte('une tache deux fois plus haute qu\'une pose : deux poses soudées d\'une rangée à l\'autre')
    rangees, courante, y_prec = [], [], None
    for cy, x0, p in sorted(out, key=lambda e: e[0]):
        if y_prec is not None and cy - y_prec > 0.5 * hm:
            rangees.append(courante)
            courante = []
        courante.append((x0, p))
        y_prec = cy
    rangees.append(courante)
    return [[p for _, p in sorted(r, key=lambda e: e[0])] for r in rangees]


def reduire(p, k):
    """À l'échelle `k`, en alpha prémultiplié (pas de liseré sombre), puis chaque pixel plein ou vide."""
    w, h = max(1, round(p.width * k)), max(1, round(p.height * k))
    px = np.array(p.convert('RGBa').resize((w, h), Image.LANCZOS).convert('RGBA'))
    plein = (px[..., 3] > 127) & ~rose(px)
    px[..., 3] = np.where(plein, 255, 0)
    px[~plein, :3] = 0
    return Image.fromarray(px, 'RGBA')


def centre_torse(p):
    """Le milieu horizontal du haut du corps (60 % du haut) : ce qui reste en place quand les pattes, la queue ou un
    outil bougent."""
    a = np.asarray(p)[..., 3] > 127
    ys, xs = np.nonzero(a)
    haut = ys < ys.min() + 0.6 * (ys.max() - ys.min())
    return float(xs[haut].mean())


def placer(p, k, sol, miroir):
    """Où la pose `p` se met dans sa case : réduite (et retournée), le haut du corps sur la verticale de PIED, le sol
    de sa rangée sur celui de la case. Rend l'image réduite et son coin."""
    leve = round((sol - p.info['bas']) * k)
    s = reduire(p.transpose(Image.FLIP_LEFT_RIGHT) if miroir else p, k)
    return s, round(PIED[0] - centre_torse(s)), PIED[1] + 1 - s.height - leve


def caser(s, x, y, rap=None, nom=''):
    trop = max(-x, -y, x + s.width - CASE[0], y + s.height - CASE[1], 0)
    if trop and rap:
        rap.alerte(f'{nom} déborde de sa case de {trop} px : rognée')
    case = Image.new('RGBA', CASE, (0, 0, 0, 0))
    case.alpha_composite(s, (max(0, x), max(0, y)), (max(0, -x), max(0, -y)))
    return case


def calque_de(calque, p, k, miroir, taille, x, y):
    """Le calque d'un accessoire pour la pose `p` : le même rectangle de la source, à la même échelle, au même
    coin, à la même taille que la pose réduite."""
    c = calque.crop(p.info['boite'])
    if miroir:
        c = c.transpose(Image.FLIP_LEFT_RIGHT)
    c = reduire(c, k)
    if c.size != taille:
        c = c.resize(taille, Image.NEAREST)
    return caser(c, x, y)


def gif(cases, chemin):
    images = [Image.alpha_composite(Image.new('RGBA', CASE, (70, 66, 72, 255)), c).convert('P', palette=Image.ADAPTIVE)
              for c in cases]
    images[0].save(chemin, save_all=True, append_images=images[1:], duration=110, loop=0)


def ranger_calques(dossier, rap):
    """Les calques d'accessoires du dossier, chacun rendu à sa source : <accessoire>_<source>.png, ou n'importe quel
    <accessoire>_*.png (une génération en lot les nomme comme elle veut), reconnu à ce que ses pixels tombent sur le
    personnage d'une seule source, à 85 % au moins."""
    import glob
    sources = [s for planches in RANGEES.values() for s, _ in planches if os.path.exists(os.path.join(dossier, s + '.png'))]
    alphas = {}

    def alpha(src):
        if src not in alphas:
            im = Image.open(os.path.join(dossier, src + '.png'))
            alphas[src] = np.asarray(im.convert('RGBA').reduce(8))[..., 3] > 127
        return alphas[src]

    rangés = {}
    for acc in ACCESSOIRES:
        for chemin in sorted(glob.glob(os.path.join(dossier, acc + '_*.png'))):
            im = Image.open(chemin).convert('RGBA')
            nom = os.path.basename(chemin)
            a = np.asarray(im.reduce(8))[..., 3] > 127
            scores = {src: (a & alpha(src)).sum() / max(1, a.sum()) for src in sources if alpha(src).shape == a.shape}
            if not scores:
                rap.alerte(f'{nom} : {im.size}, la taille d\'aucune source : ignoré')
                continue
            src = max(scores, key=scores.get)
            if scores[src] < 0.85:
                rap.alerte(f'{nom} : ne tombe sur aucun personnage (au mieux {scores[src]:.0%} sur {src}) : ignoré')
            elif (acc, src) in rangés:
                rap.alerte(f'{nom} : {src} a déjà son calque de {acc} ({os.path.basename(rangés[acc, src])}) : ignoré')
            else:
                rangés[acc, src] = chemin
                rap.dit(f'{nom} → calque de {acc} pour {src} ({scores[src]:.0%} sur le personnage)')
    return rangés


def faire(dossier):
    os.makedirs(SORTIE, exist_ok=True)
    rap = Rapport()
    rangés = ranger_calques(dossier, rap)
    for fichier, sources in RANGEES.items():
        absentes = [s for s, _ in sources if not os.path.exists(os.path.join(dossier, s + '.png'))]
        if absentes:
            rap.dit(f'{fichier} : pas dans ce dossier ({", ".join(a + ".png" for a in absentes)}), laissée telle quelle')
            continue
        taille = (COLONNES * CASE[0], NB_RANGEES[fichier] * CASE[1])
        out = Image.new('RGBA', taille, (0, 0, 0, 0))
        calques = {acc: Image.new('RGBA', taille, (0, 0, 0, 0)) for acc in ACCESSOIRES}
        manque = {acc: [] for acc in ACCESSOIRES}
        for source, anims in sources:
            brut = Image.open(os.path.join(dossier, source + '.png'))
            rap.dit(f'{source}.png : {brut.format}, {brut.size[0]} × {brut.size[1]}, {brut.mode}')
            propre = detourer(brut, rap)
            if propre is None:
                sys.exit(1)
            rangees = poses(propre, rap)
            compte, voulu = [len(r) for r in rangees], [a[1] for a in anims]
            rap.dit(f'  rangées {compte}, attendu {voulu}')
            if compte != voulu:
                rap.alerte(f'{source} : pas le compte attendu, rien d\'écrit')
                sys.exit(1)
            ks = [t / median(p.height for p in r) for (_, _, _, t), r in zip(anims, rangees) if t]
            k = median(ks)
            rap.dit(f'  échelle {k:.3f}')
            mes_calques = {}
            for acc in ACCESSOIRES:
                if (acc, source) in rangés:
                    mes_calques[acc] = Image.open(rangés[acc, source]).convert('RGBA')
                if acc not in mes_calques and any(lignes for _, _, lignes, _ in anims):
                    manque[acc].append(source)
            for (nom, _, lignes, _), rangee in zip(anims, rangees):
                sol = max(p.info['bas'] for p in rangee)
                for rr, miroir in lignes:
                    n = nom + (f' {rr}' if len(lignes) > 1 else '')
                    cases = []
                    for i, p in enumerate(rangee):
                        retourne = i in miroir if isinstance(miroir, set) else miroir
                        s, x, y = placer(p, k, sol, retourne)
                        case = caser(s, x, y, rap, f'{n} n° {i + 1}')
                        out.paste(case, (i * CASE[0], rr * CASE[1]))
                        vue = case.copy()
                        for acc, c in mes_calques.items():
                            cc = calque_de(c, p, k, retourne, s.size, x, y)
                            calques[acc].paste(cc, (i * CASE[0], rr * CASE[1]))
                            vue.alpha_composite(cc)
                        cases.append(vue)
                    gif(cases, os.path.join(SORTIE, f'{fichier}_{rr}_{n.replace(" ", "_")}.gif'))
        out.save(os.path.join(PET, fichier + '.webp'), lossless=True, quality=100, method=6)
        apercu(out, os.path.join(SORTIE, f'apercu_{fichier}.png'))
        rap.dit(f'écrit : rendu/pet/{fichier}.webp ({out.size[0]} × {out.size[1]})')
        for acc, c in calques.items():
            if not any(a == acc for a, _ in rangés):
                continue
            if c.getbbox() is None:
                rap.dit(f'  {acc} : il manque {", ".join(f"{acc}_{m}.png" for m in manque[acc])}')
                continue
            vu = out.copy()
            vu.alpha_composite(c)
            apercu(vu, os.path.join(SORTIE, f'apercu_{fichier}_{acc}.png'))
            if manque[acc]:
                rap.dit(f'  {acc} : aperçu seul, il manque {", ".join(f"{acc}_{m}.png" for m in manque[acc])}')
            else:
                c.save(os.path.join(PET, f'{acc}_{fichier}.webp'), lossless=True, quality=100, method=6)
                rap.dit(f'écrit : rendu/pet/{acc}_{fichier}.webp')
    rap.dit(f'{rap.alertes} alerte(s) ; aperçus et GIF : {SORTIE}')
    with open(os.path.join(SORTIE, 'rapport.txt'), 'w', encoding='utf-8') as f:
        f.write('\n'.join(rap.lignes) + '\n')


def apercu(im, chemin):
    vue = Image.new('RGBA', im.size, (70, 66, 72, 255))
    vue.alpha_composite(im)
    vue.convert('RGB').save(chemin)


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    faire(sys.argv[1])
