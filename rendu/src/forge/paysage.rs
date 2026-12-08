//! La cour au pixel fin (user, 03-11 : « pour le décor, oui, on peut faire avec des pixels plus fins. Mais toujours
//! garder quand même du stylisé… comme tu as fait avec la route du Rhum… on peut se permettre de donner de la vie, de
//! la lumière, de l'animation… plus d'animation, plus de profondeur »). Les mêmes choses que cour.rs, aux mêmes places
//! (son `Plan`), peintes au vrai pixel sous les cellules que la cour laisse transparentes, comme la baie de la Route
//! du Rhum : trois chaînes de montagnes de plus en plus bleues au loin, leurs versants au soleil ou à l'ombre selon
//! l'heure ; des cascades qui coulent ; deux rangées de sapins devant la forêt ; l'herbe, ses touffes, le chemin pavé ;
//! l'arbre et ses grappes de feuilles qui se balancent et tombent ; le puits et son seau qui descend de temps en temps ;
//! la roue qui tourne sous son bief, son étang, ses roseaux ; des oiseaux qui passent, des étoiles qui scintillent,
//! des lucioles l'été. La pluie et la neige restent celles des cellules, par-dessus.

use std::f32::consts::PI;

use super::baie::Cadre;
use super::trace::{calque, fin_suivi, marquer, meler, suivre, TUILE_SUIVIE};
use super::cour::{self, Plan};
use super::monde::{Monde, Rarete, Saison};
use super::pixels::hasard;
use super::trace::{fois, hex, mix, mul, pack, palier, paliers, smooth, unpack, Rgb, Toile};

/// La sortie du rat rod : son parcours, la voiture en couches, ses traces et ses particules (SORTIE_RAT_ROD_20261208.md).
mod sortie;

/// Le rôdeur noir et blanc à l'écharpe rouge, hommage à Frank Miller (user, 08-12-2026).
mod rodeur;
#[cfg(test)]
pub use rodeur::tic as rodeur_tic;

/// Le pixel d'art de la cour fine, en pixels d'écran : 2 × 2 (1 pixel d'art = 4 vrais pixels), sans tramage.
pub const GRAIN: usize = 2;
const PALIERS: u8 = 3;

const SOL: f32 = 28.0;
const HORIZON: f32 = 25.0;

/// `v` (de 0 à 1) arrondi à `n` paliers : les dégradés du pixel art en aplats, sans trame (user, 03-11 : « j'aime pas
/// du tout l'effet tramé… le dithering » ; la trame de Bayer est retirée).
fn trame(v: f32, n: f32, _x: usize, _y: usize) -> f32 {
    ((v.clamp(0.0, 1.0) * n).round() / n).clamp(0.0, 1.0)
}

fn h(n: i64) -> f32 {
    hasard(n) as f32
}

fn roule(x: f32, graine: i64) -> f32 {
    cour::roll(x as f64, graine) as f32
}

/// Le ciel de l'image (celui de cour.rs, que la lumière des acteurs suit aussi), en f32.
#[derive(Clone, Copy)]
struct Ciel {
    haut: Rgb,
    bas: Rgb,
    amb: Rgb,
    spill: f32,
    nuit: bool,
    soir: bool,
    orage: bool,
    arc: bool,
    /// d'où vient le soleil : −1 de gauche (le matin), 1 de droite (l'après-midi)
    cote: f32,
}

impl Ciel {
    fn de(w: &Monde) -> Ciel {
        let c = cour::ciel(w);
        let f = |a: [f64; 3]| [a[0] as f32, a[1] as f32, a[2] as f32];
        let heure = w.heure_ciel() as f32;
        Ciel { haut: f(c.top), bas: f(c.low), amb: f(c.amb), spill: c.spill as f32, nuit: c.night, soir: c.dusk, orage: c.storm, arc: c.arc, cote: ((heure - 12.5) / 3.5).clamp(-1.0, 1.0) }
    }

    /// Une couleur sous la lumière de l'heure, pâlie de `loin` vers le bas du ciel.
    fn lit(&self, c: Rgb, loin: f32) -> Rgb {
        mix(mul(c, self.amb), self.bas, loin)
    }
}

// les trois chaînes, en rangées de forge : la lointaine (nouvelle), la haute et la proche de cour.rs, et leur grain
fn lointaine_lisse(u: f32) -> f32 {
    // des pics isolés plutôt qu'un mur : la hauteur suit le bruit à la puissance 1,8, les cols descendent bas et
    // laissent passer le ciel (user, 13-11 : « ça fait toujours assez massif »)
    11.5 - 6.8 * roule(u / 11.0, 41).powf(1.8) - roule(u / 4.5, 42) * 1.3
}
fn haute_lisse(u: f32) -> f32 {
    8.0 + roule(u / 9.0, 1) * 6.0 + roule(u / 4.0, 2) * 2.0
}
fn proche_lisse(u: f32) -> f32 {
    15.0 + roule(u / 6.0, 3) * 5.0
}
fn lointaine(u: f32) -> f32 {
    lointaine_lisse(u) + roule(u / 1.4, 43) * 0.5
}
fn haute(u: f32) -> f32 {
    haute_lisse(u) + roule(u / 1.2, 44) * 0.5
}
fn proche(u: f32) -> f32 {
    proche_lisse(u) + roule(u / 1.7, 45) * 0.45
}

/// La demi-largeur d'un sapin à `d` sous sa pointe, `haut` de haut : trois étages, chacun s'évasant.
fn sapin(d: f32, haut: f32) -> f32 {
    if d < 0.0 {
        return -1.0;
    }
    let l = haut / 3.0;
    let t = (d / l).min(2.999);
    (t.floor() * 0.5 + t.fract() * 0.9 + 0.08) * l * 0.45
}

/// Une chaîne : sa crête par colonne de pixels, ses couleurs, sa distance.
struct Chaine {
    cretes: Vec<f32>,
    /// la même sans son grain : ses versants
    lisses: Vec<f32>,
    roche: [Rgb; 3],
    neige: f32,
    loin: f32,
    boisee: bool,
}

/// Ce que la cour fine garde d'une image à l'autre : le fond immobile, ce qu'il laisse voir du ciel, et la clé qui dit
/// quand le refaire.
/// Le côté des tuiles suivies du calque `haut` (`trace::TUILE_SUIVIE`).
#[allow(dead_code)]
pub const TUILE_COUR: usize = TUILE_SUIVIE;

#[derive(Default)]
pub struct Paysage {
    /// la sortie du rat rod (paysage/sortie.rs) : où en est l'horloge lisse au-delà du tic peint (en tics), pour placer la
    /// voiture entre deux tics ; sa voiture roule (ou ce qu'elle a soulevé retombe) ; ses courses rejouées, gardées
    pub decalage: f32,
    pub vive: bool,
    sorties_vues: Vec<(Vec<i64>, sortie::Course)>,
    /// le pied de ce qui se tient dans la cour, colonne par colonne (la plus basse rangée marquée 255 dans `bois`, sous la
    /// ligne du sol) : la voiture plus au fond que lui passe derrière (user, 08-12 : « on est de biais… à gérer par
    /// rapport à là où c'est dessiné ») ; ce qui ne touche pas le sol ne cache rien
    pieds: Vec<i32>,
    /// les tuiles de `haut` touchées au dernier tic (`trace::suivre`) : ailleurs il est déjà vide
    haut_touchees: Option<(usize, Vec<bool>)>,
    /// le tic où chaque tuile de `haut` a pu changer, et le tic en cours (CHANTIER_DIORAMA_GPU.md, étape 3) : Völund ne
    /// compare que les tuiles plus jeunes que son dernier envoi
    pub haut_tics: Vec<u64>,
    pub haut_tic: u64,
    pub haut_tx: usize,
    /// pour l'essai : vider et comparer tout `haut` à chaque tic, comme avant le suivi
    pub tout_refaire: bool,
    cle: Option<Vec<i64>>,
    fond: Vec<u32>,
    /// la part de ciel de chaque pixel du fond (255 : ciel seul) : les nuages et les étoiles passent derrière les monts
    ciel: Vec<u8>,
    /// la part de forêt de chaque pixel du fond : les cascades passent derrière les sapins
    bois: Vec<u8>,
    buf: Vec<u32>,
    /// ce que la roue du moulin sait de chaque pixel de son carré (`PixelRoue`)
    roue: TableRoue,
    /// le pixel d'art, en pixels d'écran (0 : `GRAIN`)
    pub grain: usize,
    /// où se pose `buf`, la cour à la résolution d'art, après la dernière image (la couche de Völund, §15.144)
    pub place: Option<super::PlaceArt>,
    /// la dernière image a été coupée pour le GPU (§15.144, étape 5) : `buf` n'a que ce qui passe derrière l'arbre,
    /// `arbre` sa forme au repos (refaite quand sa clé change, `arbre_version` en avance alors), `haut` ce qui passe
    /// devant (prémultiplié, transparent ailleurs), `balance` son balancement
    pub coupee: bool,
    pub arbre: Vec<u32>,
    pub arbre_version: u64,
    arbre_cle: Option<(Vec<i64>, i32, u64)>,
    pub haut: Vec<u32>,
    pub balance: ArbreGpu,
    /// la roue du moulin, que le GPU fait tourner
    pub roue_gpu: RoueSortie,
    /// le fond immobile pour le GPU (§15.144, étape 5) : sa version (avance quand il est refait), et ses deux masques
    /// par pixel, la part de ciel (octet bas) et celle de forêt (l'octet d'après)
    pub fond_version: u64,
    pub masques: Vec<u32>,
    /// le ciel et les cascades, que le GPU peint sur le fond
    pub ciel_gpu: CielGpu,
    pub cascades_gpu: Vec<CascadeGpu>,
    /// les oiseaux, sur leur calque, et ce qui en a changé (l'emprise d'avant et celle d'à présent)
    pub derriere: Vec<u32>,
    pub derriere_sales: Vec<(i32, i32, i32, i32)>,
    derriere_emprise: Option<(i32, i32, i32, i32)>,
    /// la cabine du téléphérique sur le calque des oiseaux : sa place et son enveloppe la dernière fois, et sa boîte
    cabine_vue: Option<((i32, i32, i32), (i32, i32, i32, i32))>,
    /// pour le banc des shaders : les calques que le processeur aurait peints à leur place (ciel, cascades, roue)
    pub reference: bool,
    pub references: Vec<(&'static str, Vec<u32>)>,
}

impl Paysage {
    /// Peint la cour fine sous les cellules transparentes du rectangle `c` de `pixels` ; rend ce rectangle.
    #[allow(clippy::too_many_arguments)]
    pub fn peindre(&mut self, pixels: &mut [u32], pw: usize, ph: usize, c: Cadre, w: &Monde, plan: &Plan, travail: bool) -> Option<(i32, i32, i32, i32)> {
        self.coupee = false;
        self.peindre_en(Some(pixels), pw, ph, c, w, plan, travail)
    }

    /// La cour en couche (§15.144) : faite à la résolution d'art dans `buf` (`art`), sans rien poser à l'écran.
    #[allow(clippy::too_many_arguments)]
    /// Avec `couper`, l'arbre et ce qui passe devant lui à part, pour le GPU.
    #[allow(clippy::too_many_arguments)]
    pub fn composer(&mut self, couper: bool, pw: usize, ph: usize, c: Cadre, w: &Monde, plan: &Plan, travail: bool) -> Option<(i32, i32, i32, i32)> {
        self.coupee = couper;
        let z = self.peindre_en(None, pw, ph, c, w, plan, travail);
        self.coupee &= self.place.is_some();
        z
    }

    /// Le balancement pris à l'horloge lisse, `frac` tic après l'horloge entière de l'image, et sa vitesse pour des tics
    /// de `tic` secondes (§15.144, étape 7).
    pub fn balance_lisse(&mut self, frac: f32, tic: f32) {
        let b = &mut self.balance;
        if b.rythme > 0.0 {
            b.phase = (b.phase + frac / b.rythme).rem_euclid(std::f32::consts::TAU);
            b.vitesse = 1.0 / (b.rythme * tic);
        }
    }

    /// La cour à la résolution d'art, telle que la dernière image l'a faite.
    pub fn art(&self) -> &[u32] {
        if self.coupee {
            &self.fond
        } else {
            &self.buf
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn peindre_en(&mut self, pixels: Option<&mut [u32]>, pw: usize, ph: usize, c: Cadre, w: &Monde, plan: &Plan, travail: bool) -> Option<(i32, i32, i32, i32)> {
        self.place = None;
        if c.w == 0 || c.h == 0 {
            return None;
        }
        // peinte en petit, un pixel d'art pour `n` × `n` pixels d'écran, puis agrandie sans lissage
        let n = if self.grain == 0 { GRAIN } else { self.grain };
        let ecran = c;
        let c = Cadre { left: 0, w: c.w.div_ceil(n), h: c.h.div_ceil(n), cw: c.cw / n as f32, demi: c.demi / n as f32, from: c.from, to: c.to };
        paliers(PALIERS);
        let sky = Ciel::de(w);
        let se = w.saison();
        let gala = w.galadriel();
        let cle = vec![
            c.w as i64,
            c.h as i64,
            (c.cw * 100.0) as i64,
            (c.demi * 100.0) as i64,
            c.from as i64,
            c.to as i64,
            se as i64,
            sky.nuit as i64,
            sky.soir as i64,
            sky.orage as i64,
            sky.arc as i64,
            (w.heure_ciel() * 10.0) as i64,
            gala as i64,
            (sky.amb[0] * 100.0) as i64,
            n as i64,
        ];
        if self.cle.as_ref() != Some(&cle) {
            self.fond = vec![0; c.w * c.h];
            self.ciel = vec![0; c.w * c.h];
            self.bois = vec![0; c.w * c.h];
            fond(&mut self.fond, &mut self.ciel, &mut self.bois, &c, &sky, w, se, plan, gala);
            let ligne = (SOL * c.demi).ceil() as usize;
            self.pieds = (0..c.w).map(|x| (ligne..c.h).rev().find(|&y| self.bois[y * c.w + x] == 255).map_or(i32::MIN, |y| y as i32 + 1)).collect();
            self.cle = Some(cle);
            self.fond_version += 1;
            self.masques.clear();
        }
        let t = w.clock as f32;
        // les sorties du rat rod, rejouées une fois pour l'image : ses traces, la voiture, les bêtes qui détalent
        let courses = sortie::courses(&c, plan, w, &mut self.sorties_vues, self.decalage);
        self.vive = courses.iter().any(|co| co.age >= 0.0 && co.age < co.duree() + 3.5);
        let alerte = courses.iter().filter(|co| co.age >= 0.0).map(|co| w.clock - (co.age / super::TIC).round() as i64).max();
        let mut buf = std::mem::take(&mut self.buf);
        buf.clear();
        let coupee = self.coupee;
        if !coupee {
            buf.extend_from_slice(&self.fond);
        }
        if !coupee {
            self.roue_gpu.roue = None;
        }
        if coupee {
            // la forme de l'arbre au repos, refaite quand la cour ou la saison changent
            let cle_arbre = (cle_complete(&self.cle), plan.tree.0, plan.tree.1.to_bits());
            if self.arbre_cle.as_ref() != Some(&cle_arbre) || self.arbre.len() != c.w * c.h {
                self.arbre = vec![0; c.w * c.h];
                calque(true);
                arbre(&mut Toile { px: &mut self.arbre, w: c.w, h: c.h }, &c, &sky, plan, se, t, Partie::Repos);
                calque(false);
                self.arbre_cle = Some(cle_arbre);
                self.arbre_version += 1;
            }
            let _z = super::profil("cour:balance");
            self.balance = arbre_gpu(&c, &sky, plan, t);
            drop(_z);
            let _z = super::profil("cour:haut_vide");
            // vidé là seulement où le dernier tic a posé, par suites de tuiles de chaque rangée
            let (tx, ty) = (c.w.div_ceil(TUILE_SUIVIE), c.h.div_ceil(TUILE_SUIVIE));
            match self.haut_touchees.as_ref().filter(|(n, b)| !self.tout_refaire && self.haut.len() == c.w * c.h && *n == tx && b.len() == tx * ty) {
                Some((_, b)) => {
                    for j in 0..ty {
                        let mut i = 0;
                        while i < tx {
                            if !b[j * tx + i] {
                                i += 1;
                                continue;
                            }
                            let d = i;
                            while i < tx && b[j * tx + i] {
                                i += 1;
                            }
                            let (x0, x1) = (d * TUILE_SUIVIE, (i * TUILE_SUIVIE).min(c.w));
                            for y in j * TUILE_SUIVIE..((j + 1) * TUILE_SUIVIE).min(c.h) {
                                self.haut[y * c.w + x0..y * c.w + x1].fill(0);
                            }
                        }
                    }
                }
                None => {
                    self.haut.clear();
                    self.haut.resize(c.w * c.h, 0);
                    self.haut_touchees = None;
                }
            }
            drop(_z);
            // le fond reste immobile : ses masques pour les shaders, le ciel et les cascades en nombres
            if self.masques.len() != c.w * c.h {
                self.masques = self.ciel.iter().zip(&self.bois).map(|(&v, &b)| v as u32 | (b as u32) << 8).collect();
            }
            let _z = super::profil("cour:ciel");
            let (teintes, a) = nuages_teintes(&sky);
            self.ciel_gpu = CielGpu {
                disques: etoiles_disques(&c, &sky, t).into_iter().map(|(x, y, r, k, a, d)| [x, y, r, a, k[0], k[1], k[2], d]).collect(),
                nuages: nuages_places(&c, &sky, t).into_iter().map(|(g, hh, k)| [g, hh, k as i32]).collect(),
                teintes: teintes.map(hex),
                a,
                paliers: PALIERS as f32,
            };
            drop(_z);
            let _z = super::profil("cour:cascades");
            self.cascades_gpu = cascades_gpu(&c, &sky, plan, se, t);
            drop(_z);
            let _z = super::profil("cour:oiseaux");
            // les oiseaux sur leur calque, effacé à leur emprise d'avant
            if self.derriere.len() != c.w * c.h {
                self.derriere = vec![0; c.w * c.h];
                self.derriere_emprise = Some((0, 0, c.w as i32, c.h as i32));
            }
            self.derriere_sales.clear();
            let (dw, dh) = (c.w, c.h);
            let effacer = |px: &mut [u32], (l, tt, r, b): (i32, i32, i32, i32)| {
                for y in tt.max(0) as usize..(b.max(0) as usize).min(dh) {
                    let (x0, x1) = (l.max(0) as usize, (r.max(0) as usize).min(dw));
                    if x0 < x1 {
                        px[y * dw + x0..y * dw + x1].fill(0);
                    }
                }
            };
            if let Some(e) = self.derriere_emprise.take() {
                effacer(&mut self.derriere, e);
                self.derriere_sales.push(e);
            }
            // la cabine s'ôte le temps de mesurer les oiseaux, sa boîte reste à part
            if let Some((_, e)) = self.cabine_vue {
                effacer(&mut self.derriere, e);
            }
            calque(true);
            oiseaux(&mut Toile { px: &mut self.derriere, w: c.w, h: c.h }, &c, &sky, w, t);
            self.derriere_emprise = emprise(&self.derriere, c.w, c.h);
            self.derriere_sales.extend(self.derriere_emprise);
            // puis se repeint ; elle ne part au GPU que quand elle a bougé
            let cabine = if gala { None } else { cabine(&mut Toile { px: &mut self.derriere, w: c.w, h: c.h }, &c, &sky, w) };
            calque(false);
            if cabine.map(|x| x.0) != self.cabine_vue.map(|x| x.0) {
                self.derriere_sales.extend(self.cabine_vue.map(|x| x.1));
                self.derriere_sales.extend(cabine.map(|x| x.1));
            }
            self.cabine_vue = cabine;
            drop(_z);
            // le banc des shaders : ce que le processeur aurait peint à leur place
            self.references.clear();
            if self.reference {
                calque(true);
                let mut px = vec![0u32; c.w * c.h];
                etoiles(&mut Toile { px: &mut px, w: c.w, h: c.h }, &self.ciel, &c, &sky, t);
                nuages(&mut Toile { px: &mut px, w: c.w, h: c.h }, &self.ciel, &c, &sky, t);
                self.references.push(("ciel", px));
                let mut px = vec![0u32; c.w * c.h];
                cascades(&mut Toile { px: &mut px, w: c.w, h: c.h }, &self.bois, &c, &sky, plan, se, t);
                self.references.push(("cascades", px));
                calque(false);
            }
        }
        {
            let mut toile = Toile { px: &mut buf, w: c.w, h: c.h };
            if !coupee {
                etoiles(&mut toile, &self.ciel, &c, &sky, t);
                nuages(&mut toile, &self.ciel, &c, &sky, t);
                cascades(&mut toile, &self.bois, &c, &sky, plan, se, t);
                oiseaux(&mut toile, &c, &sky, w, t);
                if !gala {
                    cabine(&mut toile, &c, &sky, w);
                }
            }
            let mut haut = std::mem::take(&mut self.haut);
            let mut toile = if coupee {
                // ce qui passe devant l'arbre, sur son calque, ses tuiles touchées suivies
                calque(true);
                suivre(&haut, c.w, c.h);
                Toile { px: &mut haut, w: c.w, h: c.h }
            } else {
                toile
            };
            // les traces des roues, sur le sol nu, sous tout ce qui se tient dans la cour
            if !courses.is_empty() {
                let _z = super::profil("cour:traces");
                sortie::traces(&mut toile, &self.bois, &c, &sky, se, &courses);
            }
            let _z = super::profil("cour:arbre");
            arbre(&mut toile, &c, &sky, plan, se, t, if coupee { Partie::Vivant } else { Partie::Tout });
            drop(_z);
            let _z = super::profil("cour:puits");
            puits(&mut toile, &c, &sky, plan, se, t);
            drop(_z);
            self.roue_gpu.reference = self.reference;
            let _z = super::profil("cour:moulin");
            moulin(&mut toile, &mut self.roue, if coupee { Some(&mut self.roue_gpu) } else { None }, &c, &sky, plan, se, t, travail);
            drop(_z);
            if coupee && self.reference {
                self.references.push(("roue", std::mem::take(&mut self.roue_gpu.ref_px)));
            }
            // la voiture qui roule derrière le pied du bonhomme de neige passe derrière lui : peinte avant
            let derriere = se == Saison::Hiver && courses.iter().any(|co| co.roule() && co.y0 + co.a(co.age).d * sortie::K < c.y(SOL + 2.1));
            if derriere {
                rat_rod(&mut toile, &c, &sky, plan, se, w, t, &courses, &self.bois, &self.pieds);
            }
            let _z = super::profil("cour:meteo");
            meteo_et_menhir(&mut toile, &c, &sky, se, t);
            drop(_z);
            if w.banquet && !gala {
                banquet(&mut toile, &c, &sky, t);
            }
            // la cour est la même pour tous, Galadriel comprise (user, 08-12) : seuls l'avant-toit, le téléphérique,
            // le chemin dallé et la lueur de la porte tiennent à la forge et restent hors de son belvédère
            let _z = super::profil("cour:betes");
            petites_betes(&mut toile, &c, &sky, plan, se, t, alerte);
            dragonnets(&mut toile, &c, &sky, plan, t);
            drop(_z);
            let _z = super::profil("cour:rat_rod");
            if !derriere {
                rat_rod(&mut toile, &c, &sky, plan, se, w, t, &courses, &self.bois, &self.pieds);
            }
            drop(_z);
            let _z = super::profil("cour:rodeur");
            rodeur::rodeur(&mut toile, &c, plan, t, &courses);
            drop(_z);
            let _z = super::profil("cour:lucioles");
            lucioles(&mut toile, &c, &sky, se, t);
            drop(_z);
            if !gala {
                let _z = super::profil("cour:avant_toit");
                avant_toit(&mut toile, &c, &sky, se, t);
                drop(_z);
            }
            calque(false);
            if coupee {
                // les tuiles touchées à ce tic, et celles du tic d'avant (vidées) : elles ont pu changer
                let (tx, bits) = fin_suivi();
                self.haut_tic += 1;
                if self.haut_tics.len() != bits.len() || self.haut_tx != tx {
                    self.haut_tics = vec![self.haut_tic; bits.len()];
                    self.haut_tx = tx;
                }
                let avant = self.haut_touchees.as_ref().map(|(_, b)| b);
                for (k, &b) in bits.iter().enumerate() {
                    if b || self.tout_refaire || avant.is_none_or(|a| a.get(k).copied().unwrap_or(true)) {
                        self.haut_tics[k] = self.haut_tic;
                    }
                }
                self.haut_touchees = Some((tx, bits));
            }
            self.haut = haut;
        }
        paliers(0);
        // agrandie, sous les cellules transparentes seulement : la porte, la pluie, la neige et ce qui se tient dans la
        // cour restent devant
        let (x0, y1) = (ecran.left.max(0) as usize, ecran.h.min(ph));
        let large = ecran.w.min(pw.saturating_sub(x0));
        self.place = Some(super::PlaceArt { aw: c.w, ah: c.h, grain: n, dx: -(x0 as i32), gx: (0, c.w), zone: (x0 as i32, 0, (x0 + large) as i32, y1 as i32) });
        let Some(pixels) = pixels else {
            self.buf = buf;
            return Some((ecran.left, 0, ecran.left + ecran.w as i32, ecran.h as i32));
        };
        for y in 0..y1 {
            let source = &buf[(y / n) * c.w..(y / n + 1) * c.w];
            let ligne = &mut pixels[y * pw + x0..y * pw + x0 + large];
            // par blocs de `n` pixels d'écran, un pixel d'art chacun (Völund 5o : plus de division par pixel) ; au grain
            // de deux, des paires sans branche que le compilateur peut vectoriser, le même choix pixel par pixel
            if n == 2 {
                let (paires, reste) = ligne.split_at_mut(large & !1);
                for (s, p) in source.iter().zip(paires.chunks_exact_mut(2)) {
                    p[0] = if p[0] >> 24 == 0 { *s } else { p[0] };
                    p[1] = if p[1] >> 24 == 0 { *s } else { p[1] };
                }
                if let (Some(d), Some(s)) = (reste.first_mut(), source.get(large / 2)) {
                    if *d >> 24 == 0 {
                        *d = *s;
                    }
                }
                continue;
            }
            for (s, bloc) in source.iter().zip(ligne.chunks_mut(n)) {
                for d in bloc {
                    if *d >> 24 == 0 {
                        *d = *s;
                    }
                }
            }
        }
        self.buf = buf;
        Some((ecran.left, 0, ecran.left + ecran.w as i32, ecran.h as i32))
    }
}

/// La clé du fond, à garder avec la forme de l'arbre.
fn cle_complete(cle: &Option<Vec<i64>>) -> Vec<i64> {
    cle.clone().unwrap_or_default()
}

/// Le fond immobile : le ciel et son astre, l'arc-en-ciel, les trois chaînes et leur neige, la forêt et ses sapins,
/// l'herbe et le chemin, le tronc de l'arbre, le puits sans son seau, le chevalet du bief et l'étang.
#[allow(clippy::too_many_arguments)]
fn fond(px: &mut [u32], voile: &mut [u8], bois: &mut [u8], c: &Cadre, sky: &Ciel, w: &Monde, se: Saison, plan: &Plan, gala: bool) {
    let (wd, hd) = (c.w, c.h);
    let hiver = se == Saison::Hiver;
    let room = c.to - c.from;
    let u_de = |x: usize| c.from + (x as f32 + 0.5) / c.cw;
    // le ciel, rangée après rangée
    for y in 0..hd {
        let v = (y as f32 + 0.5) / c.demi;
        let k = (v / HORIZON).clamp(0.0, 1.0).powf(1.15);
        for x in 0..wd {
            // un dégradé continu : arrondi à sept paliers, il se lisait en bandes (user : pas de « lumière en paliers »)
            px[y * wd + x] = pack(mix(sky.haut, sky.bas, k));
        }
    }
    // l'arc-en-ciel, après une série de réussites
    if sky.arc {
        let (cx, cy) = (c.from + room * 0.5, HORIZON + room * 0.22);
        let (rayon, ep) = (cy - 3.0, 4.5);
        let bandes = [hex(0xff6a5a), hex(0xffae4a), hex(0xfff07a), hex(0x7ee08a), hex(0x6aa8ff), hex(0xa682e8)];
        for y in 0..hd {
            let v = (y as f32 + 0.5) / c.demi;
            for x in 0..wd {
                let d = (u_de(x) - cx).hypot(v - cy);
                let k = (rayon - d) / ep;
                if !(0.0..1.0).contains(&k) {
                    continue;
                }
                let f = k * 5.0;
                let teinte = mix(bandes[f as usize], bandes[(f as usize + 1).min(5)], f.fract());
                let bord = (k * (1.0 - k) * 4.0).sqrt();
                let pied = (1.0 - (v - 4.0) / (HORIZON - 2.0)).clamp(0.0, 1.0).sqrt();
                let i = y * wd + x;
                px[i] = pack(mix(unpack(px[i]), teinte, 0.5 * bord * (0.35 + 0.65 * pied)));
            }
        }
    }
    {
        let mut t = Toile { px, w: wd, h: hd };
        let heure = w.heure_ciel() as f32;
        if !sky.nuit && !sky.orage {
            // le soleil, qui monte de la gauche et descend à droite, rougi le soir, derrière les monts quand il est bas
            let f = ((heure - 6.0) / 15.0).clamp(0.0, 1.0);
            let (u, v) = (c.from + room * (0.1 + 0.8 * f), 3.0 + 15.0 * (1.0 - (PI * f).sin()));
            let (halo, disque) = if sky.soir { (hex(0xffa860), hex(0xffd08a)) } else { (hex(0xfff0c0), hex(0xfffbe8)) };
            // au pixel d'art net : deux anneaux d'une seule teinte chacun plutôt qu'un halo dégradé (l'alpha en
            // paliers y traçait des cernes), puis le disque plein
            let (x, y, r) = (c.x(u).round() + 0.5, c.y(v).round() + 0.5, (1.5 * c.demi).round());
            t.disque(x, y, r + 5.0, halo, 0.16, 0.0);
            t.disque(x, y, r + 2.0, halo, 0.3, 0.0);
            t.disque(x, y, r, disque, 1.0, 0.0);
        } else if sky.nuit && !sky.orage {
            // la lune, un croissant
            let (u, v) = (c.from + room * 0.72, 4.5);
            let (x, y, r) = (c.x(u).round() + 0.5, c.y(v).round() + 0.5, (1.4 * c.demi).round());
            t.disque(x, y, r + 4.0, hex(0x8090c0), 0.12, 0.0);
            t.disque(x, y, r + 2.0, hex(0x8090c0), 0.14, 0.0);
            t.disque(x, y, r, hex(0xeef0f6), 1.0, 0.0);
            let fond_lune = mix(sky.haut, sky.bas, (v / HORIZON).powf(1.15));
            t.disque(x + (0.55 * c.cw).round(), y - (0.35 * c.demi).round(), r - 1.0, fond_lune, 1.0, 0.0);
        }
    }
    let dir = sky.cote;
    let cretes = |f: fn(f32) -> f32| (0..wd).map(|x| f(u_de(x))).collect::<Vec<f32>>();
    let chaines = [
        Chaine { cretes: cretes(lointaine), lisses: cretes(lointaine_lisse), roche: [hex(0x6c7c9e), hex(0x7d8fb0), hex(0x98a8c6)], neige: 0.95, loin: 0.7, boisee: false },
        Chaine { cretes: cretes(haute), lisses: cretes(haute_lisse), roche: [hex(0x48566e), hex(0x5d6e86), hex(0x7d8ea6)], neige: 1.1, loin: 0.42, boisee: false },
        Chaine { cretes: cretes(proche), lisses: cretes(proche_lisse), roche: [hex(0x2c404c), hex(0x3e5560), hex(0x587480)], neige: 0.0, loin: 0.28, boisee: true },
    ];
    // la pente des versants, lue sur une fenêtre large, là où aucun sommet ne domine (près des cols)
    let pas = (2.2 * c.cw).max(1.0) as isize;
    // Les sommets de chaque chaîne (les points hauts de sa crête lisse) : de chacun descendent deux faces, l'une au
    // soleil, l'autre à l'ombre, séparées par une arête qui serpente ; la neige coiffe le sommet et coule le long de
    // l'arête. Lus en colonnes droites, les versants faisaient un mur de glace (user, 12-11) ; c'est ce partage en
    // pyramides qui fait la haute montagne.
    let sommets: Vec<Vec<(f32, f32)>> = chaines
        .iter()
        .map(|ch| {
            let fen = (2.5 * c.cw).max(2.0) as usize;
            let mut s: Vec<(f32, f32)> = Vec::new();
            for x in 0..wd {
                let r = ch.lisses[x];
                let (lo, hi) = (x.saturating_sub(fen), (x + fen).min(wd - 1));
                if (lo..=hi).all(|j| ch.lisses[j] >= r) && s.last().is_none_or(|&(us, _)| u_de(x) - us > 1.5) {
                    s.push((u_de(x), r));
                }
            }
            s
        })
        .collect();
    // le soleil d'un côté ou de l'autre ; à midi, un côté reste un peu plus clair que l'autre
    let (sens, force) = (if dir >= 0.0 { 1.0 } else { -1.0 }, 0.45 + 0.55 * dir.abs());
    // Völund, 01-12 (Scorpheus : « on pousse à mort chaque optimisation ») : le fond se refait sur le fil des fenêtres à
    // chaque changement de lumière, et ces chaînes en faisaient l'essentiel (chaque pixel essayait tous les sommets de
    // sa chaîne, un bruit chacun, en lisant l'image en colonnes). Au pixel près : les rangées se partagent entre les
    // cœurs, lues dans l'ordre de la mémoire ; un pixel n'essaie que les sommets dont le cône peut l'atteindre (|u − us|
    // ≤ dv × 1,4 + 0,8, la plus grande dérive de l'arête) ; ce qui ne dépend que de la colonne se calcule une fois.
    let y_sol = (0..hd).find(|&y| (y as f32 + 0.5) / c.demi >= SOL).unwrap_or(hd);
    // par chaîne et par colonne : le bruit de la neige, et la pente lue sur la fenêtre large
    let par_colonne: Vec<(Vec<f32>, Vec<f32>)> = (0..chaines.len())
        .map(|n| {
            let ch = &chaines[n];
            let neige = (0..wd).map(|x| roule(u_de(x) * 1.3, 50 + n as i64) * 1.2).collect();
            let pente = (0..wd)
                .map(|x| {
                    let xs = x.clamp(pas as usize, wd - 1 - pas as usize);
                    (ch.lisses[xs + pas as usize] - ch.lisses[xs - pas as usize]) / (2.0 * pas as f32 / c.cw)
                })
                .collect();
            (neige, pente)
        })
        .collect();
    // le plus haut sommet de chaque chaîne : sous lui seulement un cône peut tenir un pixel
    let plus_haut: Vec<f32> = sommets.iter().map(|s| s.iter().map(|&(_, ts)| ts).fold(f32::MAX, f32::min)).collect();
    let peindre_rangees = |px: &mut [u32], voile: &mut [u8], y0: usize, indices: &[usize]| {
        for (dy, (ligne, ligne_voile)) in px.chunks_exact_mut(wd).zip(voile.chunks_exact_mut(wd)).enumerate() {
            let y = y0 + dy;
            let v = (y as f32 + 0.5) / c.demi;
            for x in 0..wd {
                let u = u_de(x);
                let mut col = unpack(ligne[x]);
                let mut ciel = ligne_voile[x] as f32 / 255.0;
                for &n in indices {
                    let ch = &chaines[n];
                    let r = ch.cretes[x];
                    let cov = palier(((v - r) * c.demi + 0.5).clamp(0.0, 1.0));
                    if cov <= 0.0 {
                        continue;
                    }
                    let d = (v - r).max(0.0);
                    // le sommet qui tient ce pixel : le plus proche de ceux dont le cône (une pente de 35°) le contient
                    let mut tenu: Option<(f32, f32, f32)> = None;
                    let s = &sommets[n];
                    if v > plus_haut[n] {
                        // une marge d'un centième sur la portée : jamais un sommet écarté que l'ancien calcul gardait
                        let portee = (v - plus_haut[n]) * 1.4 + 0.81;
                        let debut = s.partition_point(|&(us, _)| us < u - portee);
                        for &(us, ts) in s[debut..].iter().take_while(|&&(us, _)| us <= u + portee) {
                            let dv = v - ts;
                            if dv <= 0.0 || (u - us).abs() > dv * 1.4 + 0.81 {
                                continue;
                            }
                            let serpente = roule(dv / 1.6 + us * 0.37, 70 + n as i64) * 0.8 * (dv * 0.35).min(1.0);
                            let du = u - us - serpente;
                            if du.abs() <= dv * 1.4 && tenu.is_none_or(|t| du.abs() < t.0.abs()) {
                                tenu = Some((du, dv, du.abs() / (dv * 1.4)));
                            }
                        }
                    }
                    let face = match tenu {
                        Some((du, _, ecart)) => {
                            // la face au soleil s'éclaire vers l'arête, celle à l'ombre s'y assombrit
                            if du * sens > 0.0 {
                                0.5 + 0.5 * force * (1.0 - ecart * 0.35)
                            } else {
                                0.5 - 0.5 * force * (1.0 - ecart * 0.25)
                            }
                        }
                        None => trame(smooth(-0.3, 0.3, par_colonne[n].1[x] * dir), 2.0, x, y),
                    };
                    let mut roche = if face < 0.5 { mix(ch.roche[0], ch.roche[1], face * 2.0) } else { mix(ch.roche[1], ch.roche[2], face * 2.0 - 1.0) };
                    if ch.boisee && d > 2.0 {
                        roche = mix(roche, mix(hex(0x24402e), hex(0x335a3c), face), trame(smooth(2.0, 4.5, d), 3.0, x, y) * 0.85);
                    }
                    let neige = if hiver { ch.neige + 2.6 + if n == 2 { 1.4 } else { 0.0 } } else { ch.neige } + par_colonne[n].0[x] - 0.5 + (1.0 - face) * 0.6;
                    let neige = neige + if n == 1 { (11.5 - r).max(0.0) * 0.5 } else { 0.0 };
                    // sous un sommet, la neige se mesure depuis lui : elle descend loin le long de l'arête, en coulées
                    // dans les couloirs, et se retire vers le bord des faces
                    let (d, neige) = match tenu {
                        Some((du, dv, ecart)) => {
                            let arete = (1.0 - ecart).max(0.0);
                            let coulee = (roule(du * 2.2 + n as f32 * 3.1, 80 + n as i64) - 0.35).max(0.0) * 1.6;
                            (dv, neige * (0.55 + 1.5 * arete * arete) + coulee * arete)
                        }
                        None => (d, neige),
                    };
                    if (ch.neige > 0.0 || hiver) && d < neige {
                        let blanc = mix(hex(0xb4c4dc), hex(0xf4f7fb), face);
                        roche = mix(roche, blanc, trame(smooth(neige, neige - 0.3, d), 2.0, x, y));
                    }
                    let brume = smooth(r + 2.5, r + 9.0, v) * 0.22;
                    col = mix(col, sky.lit(roche, (ch.loin + brume).min(0.9)), cov);
                    ciel *= 1.0 - cov;
                }
                ligne[x] = pack(col);
                ligne_voile[x] = (ciel * 255.0) as u8;
            }
        }
    };
    let peindre_chaines = |px: &mut [u32], voile: &mut [u8], indices: &[usize]| {
        sur_les_coeurs(&mut px[..y_sol * wd], &mut voile[..y_sol * wd], wd, |px, voile, y0| peindre_rangees(px, voile, y0, indices));
    };
    for v in voile.iter_mut() {
        *v = 255;
    }
    peindre_chaines(px, voile, &[0, 1]);
    // entre la chaîne haute et la proche : silhouette d'un château aux tours pointues (façon Poudlard) et son viaduc
    chateau_et_viaduc(px, voile, c, sky, se);
    peindre_chaines(px, voile, &[2]);
    // la forêt : la rangée de derrière, la masse sombre, puis les sapins de devant (aux places de cour.rs) et ceux d'entre eux
    let teinte_sapin = |du: f32, d: f32, haut: f32, base: [Rgb; 3]| {
        let mut c = if du * dir > 0.05 { base[2] } else if du * dir < -0.05 { base[0] } else { base[1] };
        if hiver && (d / (haut / 3.0)).fract() < 0.3 {
            c = mix(c, if du * dir > 0.0 { hex(0xf2f6fa) } else { hex(0xc4d2e4) }, 0.9);
        }
        c
    };
    // par bandes de rangées sur tous les cœurs, celles de la forêt seulement (Völund, 01-12 : ~10 ms d'un seul fil, la
    // moitié du fond) ; au pixel près comme avant
    let y_haut = ((16.0 * c.demi).floor() as usize).saturating_sub(1).min(hd);
    let y_bas = ((SOL * c.demi).ceil() as usize + 1).clamp(y_haut, hd);
    sur_les_coeurs(&mut px[y_haut * wd..y_bas * wd], &mut bois[y_haut * wd..y_bas * wd], wd, |px, bois, y0| {
    let rangees = px.len() / wd;
    for x in 0..wd {
        let u = u_de(x);
        let masse = 25.4 + roule(u / 2.0, 60) * 0.6;
        for yl in 0..rangees {
            let y = y_haut + y0 + yl;
            let v = (y as f32 + 0.5) / c.demi;
            if v < 16.0 {
                continue;
            }
            if v >= SOL {
                break;
            }
            let i = yl * wd + x;
            let mut col = unpack(px[i]);
            let mut couvert = 0.0f32;
            // derrière : petits, serrés, bleuis
            let k = (u / 2.6).floor() as i64;
            for j in k - 1..=k + 1 {
                let cx = (j as f32 + 0.5 + (h(j * 3 + 1) - 0.5) * 0.9) * 2.6;
                let haut = 2.6 + h(j * 5 + 2) * 3.0;
                let d = v - (26.0 + (h(j * 5 + 9) - 0.5) * 0.8 - haut);
                let cov = palier(((sapin(d, haut) * (0.8 + h(j * 5 + 10) * 0.4) - (u - cx).abs()) * c.cw + 0.5).clamp(0.0, 1.0) * (d * c.demi + 0.5).clamp(0.0, 1.0));
                if cov > 0.0 {
                    col = mix(col, sky.lit(teinte_sapin(u - cx, d, haut, [hex(0x203c30), hex(0x2a4a3a), hex(0x3a5e48)]), 0.2), cov);
                    couvert = couvert.max(cov);
                }
            }
            let cov = palier(((v - masse) * c.demi + 0.5).clamp(0.0, 1.0));
            col = mix(col, sky.lit(hex(0x1c3626), 0.08), cov);
            couvert = couvert.max(cov);
            // entre ceux de devant, un peu plus petits
            let k = ((u - 2.5) / 5.0).round() as i64;
            for j in k - 1..=k + 1 {
                if h(j * 7 + 14) < 0.25 {
                    continue; // une clairière
                }
                let cx = j as f32 * 5.0 + 2.5 + (h(j * 7 + 11) - 0.5) * 2.2;
                let haut = 3.4 + h(j * 7 + 3) * 2.6;
                let d = v - (27.0 + (h(j * 7 + 12) - 0.5) * 0.8 - haut);
                let cov = palier(((sapin(d, haut) * (0.8 + h(j * 7 + 13) * 0.4) - (u - cx).abs()) * c.cw + 0.5).clamp(0.0, 1.0) * (d * c.demi + 0.5).clamp(0.0, 1.0));
                if cov > 0.0 {
                    let ton = 0.88 + h(j * 7 + 19) * 0.24;
                    let teinte = fois(teinte_sapin(u - cx, d, haut, [hex(0x1c3426), hex(0x264430), hex(0x365c3e)]), ton);
                    col = mix(col, sky.lit(teinte, 0.1), cov);
                    couvert = couvert.max(cov);
                }
            }
            let k = (u / 5.0).round() as i64;
            for j in k - 1..=k + 1 {
                if h(j * 5 + 14) < 0.1 {
                    continue;
                }
                let cx = j as f32 * 5.0 + (h(j * 5 + 11) - 0.5) * 2.4;
                let pointe = 22.0 - (h(j * 5) * 4.0).floor() - if h(j * 5 + 12) > 0.8 { 1.5 } else { 0.0 };
                let haut = 27.9 + (h(j * 5 + 13) - 0.5) * 0.6 - pointe;
                let d = v - pointe;
                let cov = palier(((sapin(d, haut) * (0.82 + h(j * 5 + 15) * 0.36) - (u - cx).abs()) * c.cw + 0.5).clamp(0.0, 1.0) * (d * c.demi + 0.5).clamp(0.0, 1.0));
                if cov > 0.0 {
                    // chaque sapin de devant de son ton, un peu plus clair ou plus sombre : une rangée de triangles
                    // tous pareils faisait un peigne
                    let ton = 0.86 + h(j * 5 + 17) * 0.28;
                    let teinte = fois(teinte_sapin(u - cx, d, haut, [hex(0x182e20), hex(0x23402c), hex(0x34583a)]), ton);
                    col = mix(col, sky.lit(teinte, 0.03), cov);
                    couvert = couvert.max(cov);
                }
            }
            px[i] = pack(col);
            // 255 reste aux choses qui se tiennent dans la cour (le puits, le menhir, le tronc : `pieds`)
            bois[i] = (couvert * 254.0) as u8;
        }
    }
    });
    // le sol : l'herbe de la saison en petites touches, le chemin pavé depuis la porte
    let (herbe, touffe, sombre) = match se {
        Saison::Automne => (hex(0x6f6f30), hex(0x8a7a34), hex(0x5a5a28)),
        Saison::Printemps => (hex(0x4f8a36), hex(0x6fb04a), hex(0x3e7028)),
        Saison::Ete => (hex(0x4c7a34), hex(0x62903e), hex(0x3c6a2a)),
        Saison::Hiver => (hex(0xeaf0f7), hex(0xf6f9fc), hex(0xc9d6e6)),
    };
    let y_sol = (SOL * c.demi) as usize;
    for y in y_sol.min(hd)..hd {
        let v = (y as f32 + 0.5) / c.demi;
        for x in 0..wd {
            let u = u_de(x);
            // de grandes plaques d'herbe plus claire ou plus sombre, et la lumière qui baisse vers nous
            let plaque = roule(u / 4.0, 63) * 0.6 + roule(u / 1.5 + v * 0.7, 64) * 0.4;
            let plaque = trame(plaque, 3.0, x, y);
            let mut col = if plaque > 0.55 { mix(herbe, touffe, (plaque - 0.55) * 1.6) } else { mix(sombre, herbe, plaque / 0.55 * 0.7 + 0.3) };
            col = fois(col, 1.0 - (v - SOL) * 0.03);
            if hiver {
                col = mix(col, hex(0xc9d6e6), roule(u / 3.0 + v, 62) * 0.35);
            }
            // le chemin dallé irrégulier aux joints moussus ; l'hiver, la neige n'en laisse que le seuil
            let long = if hiver { 6.0 } else { 14.2 - roule(v * 1.3, 61) * 2.8 };
            if !gala && u - c.from < long {
                let rang = ((v - SOL) / 0.95).floor();
                let decale = (rang as i64 % 2) as f32 * 0.85 + (h(rang as i64 * 19 + 3) - 0.5) * 0.35;
                let (fu, fv) = (((u - c.from + decale) / 2.1).fract(), ((v - SOL) / 0.95).fract());
                let pave = ((u - c.from + decale) / 2.1).floor() as i64;
                let joint = fu < 0.08 || fu > 0.92 || fv < 0.11 || fv > 0.89 || ((fu - 0.5).abs() > 0.39 && (fv - 0.5).abs() > 0.34);
                col = if joint {
                    if !hiver && h(pave * 31 + rang as i64 * 17 + x as i64) > 0.45 {
                        hex(0x3b5c2e)
                    } else {
                        hex(0x463d46)
                    }
                } else {
                    let base = [hex(0x7c737c), hex(0x6b6370), hex(0x887e88), hex(0x746c72)][(h(pave * 13 + rang as i64 * 5) * 4.0) as usize % 4];
                    if fv < 0.28 {
                        mix(base, hex(0xa89ea8), 0.38)
                    } else if fv > 0.76 {
                        fois(base, 0.86)
                    } else {
                        base
                    }
                };
            }
            // au fond de la cour, l'herbe se fond un peu dans la brume
            let loin = (1.0 - (v - SOL) / 2.5).clamp(0.0, 1.0) * 0.12;
            px[y * wd + x] = pack(sky.lit(col, loin));
        }
    }
    let mut t = Toile { px, w: wd, h: hd };
    // des brins d'herbe ; l'automne des feuilles tombées, au printemps des fleurs, l'été quelques boutons d'or
    if !hiver {
        for i in 0..(room * 9.0) as i64 {
            let u = c.from + h(i * 7 + 3) * room;
            if !gala && u - c.from < 13.0 {
                continue;
            }
            let v = SOL + 0.3 + h(i * 7 + 4) * 3.7;
            let haut = (0.3 + h(i * 7 + 5) * 0.35) * (0.7 + (v - SOL) * 0.12);
            let teinte = if h(i * 7 + 6) > 0.5 { touffe } else { sombre };
            let penche = (h(i * 7 + 8) - 0.5) * 0.3;
            t.trait_((c.x(u), c.y(v)), (c.x(u + penche), c.y(v - haut)), 1.3, sky.lit(teinte, 0.0), 0.9);
        }
        let (n, couleurs): (f32, &[u32]) = match se {
            Saison::Automne => (2.0, &[0xd06a22, 0xe3a63c, 0xb84818]),
            Saison::Printemps => (1.2, &[0xf6b8d0, 0xfff6e0, 0xffd75e]),
            _ => (0.4, &[0xfff0a0]),
        };
        for i in 0..(room * n) as i64 {
            let u = c.from + h(i * 11 + 1) * room;
            if !gala && u - c.from < 13.0 {
                continue;
            }
            let v = SOL + 0.4 + h(i * 11 + 2) * 3.5;
            let k = couleurs[(h(i * 11 + 3) * couleurs.len() as f32) as usize % couleurs.len()];
            let (x, y) = (c.x(u), c.y(v));
            if se == Saison::Automne {
                let a = h(i * 11 + 4) * PI;
                t.trait_((x - a.cos() * 2.0, y - a.sin() * 1.0), (x + a.cos() * 2.0, y + a.sin() * 1.0), 2.0, sky.lit(hex(k), 0.0), 1.0);
            } else {
                t.disque(x, y, 1.3, sky.lit(hex(k), 0.0), 1.0, 0.0);
            }
        }
    }
    // ce qui suit se tient devant les cascades (user, 03-11 : « des cascades qui passent par-dessus le toit du puits ») :
    // ce que ça peint entre dans le masque `bois`
    let avant = t.px.to_vec();
    // menhir runique ancien au bord du chemin dallé (ses runes s'éveillent d'une lueur pâle la nuit dans `meteo_et_menhir`) ;
    // chez Galadriel aussi : la cour est la même pour tous, seul l'intérieur change (user, 08-12)
    if room >= 20.0 {
        let um = c.from + 15.2;
        let lit_m = |k: u32| sky.lit(hex(k), 0.0);
        // ombre au pied et mousse
        t.poly(
            &[(c.x(um - 1.5), c.y(SOL + 0.9)), (c.x(um + 1.8), c.y(SOL + 0.9)), (c.x(um + 1.4), c.y(SOL + 1.35)), (c.x(um - 1.2), c.y(SOL + 1.35))],
            lit_m(0x283224),
            0.7,
        );
        // fût de granit taillé en pointe asymétrique
        let pierre_m = [
            (c.x(um - 1.15), c.y(SOL + 1.0)),
            (c.x(um - 0.95), c.y(SOL - 3.3)),
            (c.x(um - 0.25), c.y(SOL - 4.7)),
            (c.x(um + 0.55), c.y(SOL - 4.2)),
            (c.x(um + 1.05), c.y(SOL - 2.4)),
            (c.x(um + 1.2), c.y(SOL + 1.0)),
        ];
        t.poly(&pierre_m, lit_m(0x646070), 1.0);
        let cote_clair = if dir > 0.0 { um + 0.72 } else { um - 0.78 };
        t.trait_((c.x(cote_clair), c.y(SOL - 4.1)), (c.x(cote_clair), c.y(SOL + 0.7)), 1.5, lit_m(0x9490a4), 0.85);
        t.trait_((c.x(um - 0.2), c.y(SOL - 4.6)), (c.x(um + 0.5), c.y(SOL - 4.1)), 1.3, lit_m(0xa8a4b8), 0.85);
        // entaille runique gravée dans la pierre (sombre le jour)
        for k in 0..4 {
            let rv = SOL - 3.4 + k as f32 * 0.95;
            t.trait_((c.x(um - 0.05), c.y(rv)), (c.x(um - 0.05), c.y(rv + 0.65)), 1.1, lit_m(0x363242), 0.9);
            let br = if k % 2 == 0 { 0.35 } else { -0.35 };
            t.trait_((c.x(um - 0.05), c.y(rv + 0.2)), (c.x(um - 0.05 + br), c.y(rv + 0.5)), 1.0, lit_m(0x363242), 0.9);
        }
        if hiver {
            t.poly(&[(c.x(um - 0.8), c.y(SOL - 3.6)), (c.x(um - 0.25), c.y(SOL - 4.75)), (c.x(um + 0.6), c.y(SOL - 4.15)), (c.x(um + 0.1), c.y(SOL - 3.7))], lit_m(0xf2f6fc), 1.0);
        } else {
            for (du, dv, r_m) in [(-0.85, 0.75, 0.45), (-0.35, 0.88, 0.38), (0.65, 0.82, 0.42), (-0.7, -0.9, 0.28)] {
                t.disque(c.x(um + du), c.y(SOL + dv), r_m * c.demi, lit_m(0x3d6c32), 0.95, 0.1);
            }
        }
    }
    // grand Mallorn / chêne féerique : racines noueuses moussues, écorce argent-doré, creux elfique et champignons au pied
    let (tx, r) = (plan.tree.0 as f32 + 0.5, plan.tree.1 as f32);
    let ty = r + 0.5;
    {
        let (haut, bas) = (ty + 3.0, SOL + 1.6);
        let ecorce = if se == Saison::Automne { 0x62503c } else { 0x564230 };
        let ecorce_claire = if se == Saison::Automne { 0x968268 } else { 0x7e644a };
        let pts = [
            (tx - 0.65, haut),
            (tx + 0.65, haut),
            (tx + 0.95, bas - 2.2),
            (tx + 1.55, bas - 0.9),
            (tx + 2.75, bas + 0.15),
            (tx + 1.15, bas + 0.1),
            (tx + 0.35, bas - 0.25),
            (tx - 0.45, bas + 0.15),
            (tx - 1.35, bas + 0.05),
            (tx - 2.65, bas + 0.15),
            (tx - 1.5, bas - 0.95),
            (tx - 0.95, bas - 2.2),
        ];
        let pts: Vec<(f32, f32)> = pts.iter().map(|&(u, v)| (c.x(u), c.y(v))).collect();
        t.poly(&pts, sky.lit(hex(ecorce), 0.0), 1.0);
        let clair = if dir > 0.0 { 0.32 } else { -0.48 };
        t.trait_((c.x(tx + clair), c.y(haut)), (c.x(tx + clair * 1.45), c.y(bas - 0.5)), 0.42 * c.cw, sky.lit(hex(ecorce_claire), 0.0), 0.9);
        // nervures des racines noueuses et mousse
        for (u0, v0, u1, v1) in [
            (tx - 0.7, bas - 1.8, tx - 2.45, bas + 0.08),
            (tx - 0.15, bas - 1.4, tx - 0.55, bas + 0.12),
            (tx + 0.65, bas - 1.8, tx + 2.55, bas + 0.08),
        ] {
            t.trait_((c.x(u0), c.y(v0)), (c.x(u1), c.y(v1)), 0.28 * c.cw, sky.lit(hex(ecorce_claire), 0.0), 0.75);
            if !hiver {
                t.trait_((c.x((u0 + u1) * 0.5), c.y((v0 + v1) * 0.5 + 0.15)), (c.x(u1), c.y(v1)), 1.3, sky.lit(hex(0x3d6e32), 0.0), 0.75);
            }
        }
        // petit creux arqué au cœur du tronc
        t.poly(
            &[(c.x(tx - 0.28), c.y(bas - 2.2)), (c.x(tx), c.y(bas - 2.85)), (c.x(tx + 0.28), c.y(bas - 2.2)), (c.x(tx + 0.24), c.y(bas - 1.3)), (c.x(tx - 0.24), c.y(bas - 1.3))],
            sky.lit(hex(0x22140c), 0.0),
            0.95,
        );
        for k in 0..4 {
            let du = (h(k * 9 + 4) - 0.5) * 0.9;
            let (v0, v1) = (haut + 1.0 + h(k * 9 + 5) * 5.5, haut + 2.0 + h(k * 9 + 6) * 8.0);
            t.trait_((c.x(tx + du), c.y(v0)), (c.x(tx + du * 1.1), c.y(v1.min(bas - 2.9))), 1.0, sky.lit(hex(0x2e1c10), 0.0), 0.8);
        }
        // champignons féeriques au pied des racines (luminescents au crépuscule et la nuit)
        if !hiver {
            for (du, dv, or_champi) in [(-2.1, 0.05, false), (-1.65, 0.22, true), (1.55, 0.18, false), (2.05, 0.05, true), (2.4, 0.26, false)] {
                let (mu, mv) = (tx + du, bas + dv);
                t.trait_((c.x(mu), c.y(mv)), (c.x(mu), c.y(mv - 0.42)), 1.2, sky.lit(hex(0xe8dec8), 0.0), 1.0);
                let chapeau = if sky.nuit || sky.soir {
                    if or_champi { hex(0xffd86b) } else { hex(0x66f0ff) }
                } else if or_champi {
                    hex(0xdca044)
                } else {
                    hex(0x6aa8b8)
                };
                if sky.nuit || sky.soir {
                    t.disque(c.x(mu), c.y(mv - 0.48), 0.9 * c.demi, chapeau, 0.26, 1.0);
                    t.poly(&[(c.x(mu - 0.35), c.y(mv - 0.38)), (c.x(mu), c.y(mv - 0.72)), (c.x(mu + 0.35), c.y(mv - 0.38))], chapeau, 1.0);
                } else {
                    t.poly(&[(c.x(mu - 0.35), c.y(mv - 0.38)), (c.x(mu), c.y(mv - 0.72)), (c.x(mu + 0.35), c.y(mv - 0.38))], sky.lit(chapeau, 0.0), 1.0);
                }
            }
        }
    }
    // le puits médiéval : margelle de pierre moussue, montants à ferrures, toit pointu d'ardoise à épi de fer forgé
    if let Some(p) = plan.well {
        let p = p as f32;
        let lit = |c: u32, ombre: bool| sky.lit(fois(hex(c), if ombre { 0.8 } else { 1.04 }), 0.0);
        // les montants de chêne et leurs consoles
        for (a, b) in [(p + 1.0, p + 1.85), (p + 7.15, p + 8.0)] {
            t.poly(&[(c.x(a), c.y(17.8)), (c.x(b), c.y(17.8)), (c.x(b), c.y(24.2)), (c.x(a), c.y(24.2))], lit(0x4e321a, a > p + 5.0), 1.0);
            let bord = if dir > 0.0 { b - 0.2 } else { a + 0.2 };
            t.trait_((c.x(bord), c.y(18.0)), (c.x(bord), c.y(24.0)), 1.5, lit(0x78502e, false), 0.85);
            let sens = if a < p + 4.0 { 1.0 } else { -1.0 };
            t.trait_((c.x((a + b) * 0.5), c.y(19.2)), (c.x((a + b) * 0.5 + sens * 1.1), c.y(18.1)), 1.4, lit(0x3e2614, false), 1.0);
        }
        // le treuil bagué de fer
        t.poly(&[(c.x(p + 1.8), c.y(19.5)), (c.x(p + 7.2), c.y(19.5)), (c.x(p + 7.2), c.y(20.5)), (c.x(p + 1.8), c.y(20.5))], lit(0x744622, false), 1.0);
        t.trait_((c.x(p + 1.8), c.y(19.7)), (c.x(p + 7.2), c.y(19.7)), 1.2, lit(0x9e6e3c, false), 0.85);
        for u_fer in [p + 2.2, p + 6.8] {
            t.trait_((c.x(u_fer), c.y(19.45)), (c.x(u_fer), c.y(20.55)), 1.4, lit(0x4a4e5c, false), 1.0);
        }
        // le toit pointu d'ardoise (chapeau de sorcière / tourelle médiévale) et son épi en fer forgé
        let sommet = (p + 4.5, 13.5);
        let gauche_ombre = dir > 0.0;
        t.poly(
            &[(c.x(p - 0.8), c.y(18.55)), (c.x(p + 4.5), c.y(18.55)), (c.x(sommet.0), c.y(sommet.1)), (c.x(p + 1.2), c.y(16.3))],
            lit(0x4d5268, gauche_ombre),
            1.0,
        );
        t.poly(
            &[(c.x(p + 4.5), c.y(18.55)), (c.x(p + 9.8), c.y(18.55)), (c.x(p + 7.8), c.y(16.3)), (c.x(sommet.0), c.y(sommet.1))],
            lit(0x5c627a, !gauche_ombre),
            1.0,
        );
        // rangs d'ardoises écaillées et sablière de bois
        for v_ard in [15.1, 16.3, 17.4] {
            let k = (v_ard - sommet.1) / (18.55 - sommet.1);
            let demi = 0.4 + k * 4.8;
            t.trait_((c.x(p + 4.5 - demi), c.y(v_ard)), (c.x(p + 4.5 + demi), c.y(v_ard)), 1.1, lit(0x323646, false), 0.85);
        }
        t.trait_((c.x(p - 0.85), c.y(18.55)), (c.x(p + 9.85), c.y(18.55)), 0.28 * c.demi, lit(0x3a2416, false), 1.0);
        // épi de faîtage en fer forgé et étoile d'or terni
        t.trait_((c.x(sommet.0), c.y(sommet.1 + 0.1)), (c.x(sommet.0), c.y(sommet.1 - 1.15)), 1.4, lit(0x3a3e4c, false), 1.0);
        t.trait_((c.x(sommet.0 - 0.45), c.y(sommet.1 - 0.65)), (c.x(sommet.0 + 0.45), c.y(sommet.1 - 0.65)), 1.1, lit(0xc8a24e, false), 1.0);
        if hiver {
            t.poly(
                &[(c.x(p - 0.5), c.y(18.35)), (c.x(p + 2.4), c.y(18.1)), (c.x(sommet.0), c.y(sommet.1)), (c.x(p + 6.8), c.y(18.1)), (c.x(p + 9.5), c.y(18.35)), (c.x(p + 7.5), c.y(16.1)), (c.x(sommet.0), c.y(sommet.1 - 0.1)), (c.x(p + 1.5), c.y(16.1))],
                lit(0xeef4fa, false),
                0.92,
            );
        } else {
            for du in [-0.2, 1.6, 6.9, 8.6] {
                t.disque(c.x(p + du), c.y(18.25), 0.32 * c.demi, lit(0x467436, false), 0.9, 0.1);
            }
        }
        // la margelle de pierre taillée et ses touches de mousse
        let (gauche, droite) = (p + 0.3, p + 8.7);
        t.poly(&[(c.x(gauche), c.y(24.0)), (c.x(droite), c.y(24.0)), (c.x(droite), c.y(30.0)), (c.x(gauche), c.y(30.0))], lit(0x464250, false), 1.0);
        for rang in 0..6 {
            let v0 = 24.0 + rang as f32;
            let decale = if rang % 2 == 0 { 0.0 } else { 0.9 };
            let mut a = gauche + 0.08 - decale;
            let mut k = 0;
            while a < droite {
                let b = (a + 1.8).min(droite - 0.08);
                let a2 = a.max(gauche + 0.08);
                if b > a2 + 0.2 {
                    let ombre = (a2 + b) * 0.5 - p > 5.0 && dir <= 0.0 || (a2 + b) * 0.5 - p < 4.0 && dir > 0.0;
                    let base = [0x888294, 0x767082, 0x948ea2][(h(rang * 17 + k * 5 + p as i64) * 3.0) as usize % 3];
                    t.poly(&[(c.x(a2), c.y(v0 + 0.1)), (c.x(b), c.y(v0 + 0.1)), (c.x(b), c.y(v0 + 0.92)), (c.x(a2), c.y(v0 + 0.92))], lit(base, ombre), 1.0);
                    t.trait_((c.x(a2 + 0.1), c.y(v0 + 0.22)), (c.x(b - 0.1), c.y(v0 + 0.22)), 1.2, lit(0xb4aec2, ombre), 0.6);
                    if !hiver && h(rang * 31 + k * 13) > 0.72 {
                        t.trait_((c.x(a2 + 0.15), c.y(v0 + 0.88)), (c.x((a2 + b) * 0.5), c.y(v0 + 0.88)), 1.2, lit(0x3f6e34, ombre), 0.85);
                    }
                }
                a += 1.8;
                k += 1;
            }
        }
        t.poly(&[(c.x(gauche - 0.3), c.y(23.55)), (c.x(droite + 0.3), c.y(23.55)), (c.x(droite + 0.3), c.y(24.3)), (c.x(gauche - 0.3), c.y(24.3))], lit(if hiver { 0xeef2f8 } else { 0xa8a2b6 }, false), 1.0);
    }
    // la roue : son étang, sa rive, le ruisseau qui vient vers nous ; et l'aqueduc de pierre moussue à arches et lierre
    if let Some(cx) = plan.wheel {
        let cx = cx as f32 + 0.5;
        let etang = etang(cx, c.to);
        let rive: Vec<(f32, f32)> = etang.iter().map(|&(u, v)| (c.x(u + if u < cx - 4.0 { -0.6 } else { 0.0 }), c.y(v - 0.35))).collect();
        t.poly(&rive, sky.lit(if hiver { hex(0xdde6f0) } else { hex(0x3c5a2a) }, 0.0), 1.0);
        let pts: Vec<(f32, f32)> = etang.iter().map(|&(u, v)| (c.x(u), c.y(v))).collect();
        t.poly(&pts, sky.lit(if hiver { hex(0xd8ecf6) } else { hex(0x4f9ccc) }, 0.0), 1.0);
        for k in 0..7 {
            let (u, v) = (cx - 15.0 + h(k * 5 + 1) * 8.0, 29.0 + h(k * 5 + 2) * 3.0);
            t.disque(c.x(u), c.y(v), 0.3 * c.demi, sky.lit(hex(0x8a8494), 0.0), 1.0, 0.1);
        }
        // piles et arches de l'aqueduc de pierre sous le bief (de derrière la roue jusqu'au bord droit)
        let lit_aq = |k: u32| sky.lit(hex(k), 0.0);
        let p0 = cx + 4.2;
        let pas_arche = 5.4;
        let mut up = p0;
        let mut idx = 0i64;
        while up < c.to + 3.0 {
            // pile de pierre taillée et sa base élargie dans l'étang
            if up > cx + 2.5 {
                t.poly(&[(c.x(up - 0.75), c.y(11.8)), (c.x(up + 0.75), c.y(11.8)), (c.x(up + 0.9), c.y(27.6)), (c.x(up - 0.9), c.y(27.6))], lit_aq(0x6c6678), 1.0);
                let bord = if dir > 0.0 { up + 0.55 } else { up - 0.55 };
                t.trait_((c.x(bord), c.y(12.0)), (c.x(bord), c.y(27.3)), 1.4, lit_aq(0x9690a4), 0.8);
                t.poly(&[(c.x(up - 1.15), c.y(26.4)), (c.x(up + 1.15), c.y(26.4)), (c.x(up + 1.25), c.y(27.8)), (c.x(up - 1.25), c.y(27.8))], lit_aq(0x585264), 1.0);
            }
            // écoinçon d'arche entre cette pile et la suivante
            let u_suiv = up + pas_arche;
            let n_seg = 10;
            for s in 0..n_seg {
                let f0 = s as f32 / n_seg as f32;
                let f1 = (s + 1) as f32 / n_seg as f32;
                let ua = up + 0.65 + f0 * (pas_arche - 1.3);
                let ub = up + 0.65 + f1 * (pas_arche - 1.3);
                let va = 15.6 - (f0 * PI).sin() * 2.7;
                let vb = 15.6 - (f1 * PI).sin() * 2.7;
                t.poly(&[(c.x(ua), c.y(11.8)), (c.x(ub), c.y(11.8)), (c.x(ub), c.y(vb)), (c.x(ua), c.y(va))], lit_aq(0x625c6e), 1.0);
                t.trait_((c.x(ua), c.y(va)), (c.x(ub), c.y(vb)), 1.3, lit_aq(0x8e889c), 0.85);
            }
            // lierre grimpant et pendant sous l'arche
            if !hiver {
                for l in 0..4 {
                    let ul = up + 0.4 + h(idx * 17 + l * 5) * (pas_arche - 0.8);
                    let long_l = 1.6 + h(idx * 23 + l * 7) * 3.2;
                    t.trait_((c.x(ul), c.y(12.2)), (c.x(ul + (h(l * 11) - 0.5) * 0.5), c.y(12.2 + long_l)), 1.5, lit_aq(0x2f5e2c), 0.9);
                    t.disque(c.x(ul), c.y(12.4 + long_l * 0.5), 0.28 * c.demi, lit_aq(0x48823c), 0.9, 0.0);
                }
            }
            up = u_suiv;
            idx += 1;
        }
    }
    for (i, (p, a)) in t.px.iter().zip(&avant).enumerate() {
        if p != a {
            bois[i] = 255;
        }
    }
    // le câble du téléphérique, de la poutre de l'avant-toit à la tour ouest du château (ENRICHIR 8) : il passe devant
    // les monts et la forêt, et les nuages passent derrière lui
    if !gala {
        if let Some(p) = telepherique(c) {
            let avant = t.px.to_vec();
            let fil = sky.lit(hex(0x2a2d33), 0.0);
            let n = ((p[2].0 - p[0].0).abs() + (p[2].1 - p[0].1).abs()) as i32 * 3 + 8;
            for i in 0..=n {
                let (x, y) = bezier(&p, i as f32 / n as f32);
                t.poser(x.round() as i32, y.round() as i32, fil, 1.0);
            }
            for (i, (&q, &a)) in t.px.iter().zip(&avant).enumerate() {
                if q != a {
                    voile[i] = 0;
                }
            }
        }
    }
    // la lueur de la forge par la porte, le soir et la nuit
    if sky.spill > 0.0 && !gala {
        for y in (22.0 * c.demi) as usize..hd {
            let v = (y as f32 + 0.5) / c.demi;
            for x in 0..wd {
                let u = u_de(x);
                let d = ((u - c.from) / 1.6).hypot((v - 31.0) * 1.4);
                let f = (1.0 - d / 14.0).max(0.0).powi(2) * sky.spill;
                if f > 0.0 {
                    let i = y * wd + x;
                    let p = unpack(t.px[i]);
                    t.px[i] = pack([p[0] + 230.0 * f, p[1] + 135.0 * f, p[2] + 63.0 * f]);
                }
            }
        }
    }
}

/// L'étang sous la roue et le ruisseau qui en sort vers nous (les rangées mouillées de cour.rs, adoucies).
fn etang(cx: f32, to: f32) -> Vec<(f32, f32)> {
    vec![
        (cx - 8.3, 27.15),
        (to + 1.0, 27.15),
        (to + 1.0, 29.0),
        (cx - 7.4, 29.0),
        (cx - 9.2, 30.0),
        (cx - 10.4, 31.0),
        (cx - 10.8, 32.6),
        (cx - 17.6, 32.6),
        (cx - 15.6, 31.0),
        (cx - 13.6, 30.0),
        (cx - 10.8, 29.0),
        (cx - 10.4, 28.0),
    ]
}

/// Silhouette lointaine d'un château aux tours pointues (façon Poudlard) juché sur un éperon de la chaîne haute,
/// prolongé d'un viaduc de pierre à arches au-dessus de la vallée brumeuse ; fenêtres dorées le soir et la nuit.
/// La place du château (`uc`, `vc`) : au creux de la chaîne haute, dans le premier tiers de la cour ; rien dans une
/// cour trop étroite.
fn place_chateau(c: &Cadre) -> Option<(f32, f32)> {
    let room = c.to - c.from;
    if room < 16.0 {
        return None;
    }
    let u_min = c.from + 7.5;
    let u_max = c.from + (room * 0.42).clamp(11.0, 40.0);
    let mut uc = (u_min + u_max) * 0.5;
    let mut vc = haute_lisse(uc);
    let mut u_scan = u_min;
    while u_scan <= u_max {
        let v_cand = haute_lisse(u_scan);
        if v_cand < vc {
            vc = v_cand;
            uc = u_scan;
        }
        u_scan += 0.5;
    }
    Some((uc, vc.clamp(7.8, 13.2)))
}

fn chateau_et_viaduc(px: &mut [u32], voile: &mut [u8], c: &Cadre, sky: &Ciel, se: Saison) {
    let room = c.to - c.from;
    let Some((uc, vc)) = place_chateau(c) else { return };
    let hiver = se == Saison::Hiver;
    let avant = px.to_vec();
    let loin_ch = 0.34;
    let dir = sky.cote;
    let lit = |k: u32| sky.lit(hex(k), loin_ch);
    let pierre_ombre = lit(0x3b3d54);
    let pierre_base = lit(0x525672);
    let pierre_clair = lit(0x727898);
    let toit_ombre = lit(if hiver { 0x7e8ca8 } else { 0x26293c });
    let toit_clair = lit(if hiver { 0xd8e2f2 } else { 0x3e4460 });

    let mut t = Toile { px, w: c.w, h: c.h };

    // viaduc à arches reliant l'éperon vers la droite au-dessus de la brume, jusqu'à un pilier de roche coiffé d'une
    // tour de garde
    let mut bout_viaduc: Option<(f32, f32)> = None;
    if room >= 25.0 {
        let v_tab = vc + 0.55;
        let u0 = uc + 2.7;
        let u1 = (uc + 13.2).min(c.to - 1.5);
        if u1 > u0 + 3.5 {
            bout_viaduc = Some((u1, v_tab));
            t.poly(
                &[(c.x(u0), c.y(v_tab)), (c.x(u1), c.y(v_tab)), (c.x(u1), c.y(v_tab + 0.65)), (c.x(u0), c.y(v_tab + 0.65))],
                pierre_base,
                1.0,
            );
            t.trait_((c.x(u0), c.y(v_tab)), (c.x(u1), c.y(v_tab)), 1.2, if hiver { lit(0xe8eef8) } else { pierre_clair }, 0.95);
            let pas = 2.1;
            let mut up = u0 + 0.35;
            while up < u1 - 0.5 {
                // les piles descendent jusque derrière la chaîne proche, peinte après : jamais coupées dans le vide
                let h_pile = 14.0;
                t.poly(
                    &[
                        (c.x(up - 0.28), c.y(v_tab + 0.5)),
                        (c.x(up + 0.28), c.y(v_tab + 0.5)),
                        (c.x(up + 0.36), c.y(v_tab + h_pile)),
                        (c.x(up - 0.36), c.y(v_tab + h_pile)),
                    ],
                    pierre_ombre,
                    1.0,
                );
                let bord = if dir > 0.0 { up + 0.2 } else { up - 0.2 };
                t.trait_((c.x(bord), c.y(v_tab + 0.6)), (c.x(bord), c.y(v_tab + h_pile - 0.2)), 1.0, pierre_clair, 0.75);
                if up + pas < u1 + 0.2 {
                    for s in 0..6 {
                        let f0 = s as f32 / 6.0;
                        let f1 = (s + 1) as f32 / 6.0;
                        let ua = up + 0.24 + f0 * (pas - 0.48);
                        let ub = up + 0.24 + f1 * (pas - 0.48);
                        let va = v_tab + 1.55 - (f0 * PI).sin() * 0.85;
                        let vb = v_tab + 1.55 - (f1 * PI).sin() * 0.85;
                        t.poly(
                            &[(c.x(ua), c.y(v_tab + 0.55)), (c.x(ub), c.y(v_tab + 0.55)), (c.x(ub), c.y(vb)), (c.x(ua), c.y(va))],
                            pierre_base,
                            1.0,
                        );
                    }
                }
                up += pas;
            }
        }
    }

    // l'éperon rocheux qui porte le château (et le pilier où finit le viaduc) : un rocher d'un seul tenant qui sort de la
    // chaîne haute et s'élargit vers le bas jusque derrière la chaîne proche ; sans lui, le château flottait sur une
    // dalle. Ses bords ondulent d'un bruit lisse, ses strates penchent d'un trait d'un bord à l'autre, ombrées dessous et
    // éclairées dessus, la lumière vient du côté du soleil ; l'hiver, la neige tient sur le rebord des strates. Scorpheus,
    // 01-12 : les assises tirées au hasard, qui ressortaient chacune d'un coup avec un grain à elle, faisaient des pans de
    // mur décalés.
    let eperon = |t: &mut Toile, g0: f32, d0: f32, v_haut: f32, graine: i64| {
        let roche = [lit(0x343e52), lit(0x46526a), lit(0x5c6a84), lit(0x74849e)];
        let neige = lit(0xf2f6fa);
        let (y_a, y_b) = (c.y(v_haut).floor() as i32, c.y(v_haut + 14.0).ceil() as i32);
        // les bords : la masse s'élargit vers le bas, ondulée d'un bruit lent et d'un plus fin, sans saut
        let bords = |v: f32| -> (f32, f32) {
            let creux = |k: i64| (roule(v / 2.6, graine + k) - 0.5) * 1.0 + (roule(v / 0.9, graine + k + 5) - 0.5) * 0.3;
            (c.x(g0 - v * 0.45 + creux(0)), c.x(d0 + v * 0.4 + creux(1)))
        };
        // les strates : une rangée tous les 2,4 rangs, qui penche du côté opposé au soleil et ondule à peine
        let pas = 2.4;
        let strate = |x: i32, v: f32| -> f32 {
            let u = (x as f32 + 0.5) / c.cw;
            (v - (u - g0) * 0.16 * dir.signum() + (roule(u / 1.7, graine + 2) - 0.5) * 0.45) / pas
        };
        let dv = 1.0 / c.demi;
        for y in y_a.max(0)..y_b.min(t.h as i32) {
            let v = (y as f32 + 0.5) / c.demi - v_haut;
            let (g, d) = bords(v);
            let (xa, xb) = (g.round() as i32, d.round() as i32);
            for x in xa..xb {
                let f = (x - xa) as f32 / (xb - xa).max(1) as f32;
                let cote = if dir >= 0.0 { f } else { 1.0 - f };
                let s = strate(x, v);
                let dans = s.rem_euclid(1.0);
                // le dessus d'une strate (son premier pixel), et son dessous (le dernier, sous le rebord de la suivante)
                let dessus = s.floor() != strate(x, v - dv).floor();
                let dessous = s.floor() != strate(x, v + dv).floor();
                // la lumière : le côté du soleil, le haut de chaque strate plus clair que son pied, un grain lisse qui
                // court sur toute la paroi (le même d'une strate à l'autre)
                let grain = roule((x as f32 + 0.5) / (1.5 * c.cw) + v * 0.25, graine + 3);
                let k = (cote * 2.3 + grain * 1.1 + (0.5 - dans) * 0.9 - 0.35).clamp(0.0, 3.0) as usize;
                let mut col = roche[k.min(3)];
                if dessous && y > y_a {
                    col = mix(col, hex(0x1c2030), 0.28);
                }
                if dessus && y > y_a {
                    // l'hiver, la neige sur le rebord, par plaques le long de la strate ; sinon un liseré de lumière
                    // côté soleil
                    let plaque = roule((x as f32 + 0.5) / (0.9 * c.cw), graine + 7 + s.floor() as i64 * 13);
                    if hiver && plaque > 0.5 {
                        col = neige;
                    } else if cote > 0.6 && plaque > 0.4 {
                        col = roche[3];
                    }
                }
                if y == y_a {
                    col = if hiver { neige } else { roche[3] };
                }
                // le flanc à l'ombre s'assombrit au bord ; pas de cerne noir autour
                let ombre = if dir >= 0.0 { x == xa } else { x == xb - 1 };
                if ombre {
                    col = mix(col, hex(0x1c2030), 0.4);
                }
                t.poser(x, y, col, 1.0);
            }
        }
    };
    eperon(&mut t, uc - 3.6, uc + 3.3, vc + 0.6, 71);

    // une tour cylindrique coiffée d'une flèche pointue
    let tour_pointue = |t: &mut Toile, ut: f32, larg: f32, v_base: f32, v_sommet: f32, h_fleche: f32| {
        let g = ut - larg * 0.5;
        let dr = ut + larg * 0.5;
        t.poly(&[(c.x(g), c.y(v_sommet)), (c.x(dr), c.y(v_sommet)), (c.x(dr), c.y(v_base)), (c.x(g), c.y(v_base))], pierre_base, 1.0);
        let (c0, c1) = if dir > 0.0 { (ut, dr) } else { (g, ut) };
        t.poly(&[(c.x(c0), c.y(v_sommet)), (c.x(c1), c.y(v_sommet)), (c.x(c1), c.y(v_base)), (c.x(c0), c.y(v_base))], pierre_clair, 0.55);
        // encorbellement sous la flèche
        t.trait_((c.x(g - 0.18), c.y(v_sommet)), (c.x(dr + 0.18), c.y(v_sommet)), 1.4, pierre_ombre, 1.0);
        // flèche conique élancée à deux versants
        let pointe = (c.x(ut), c.y(v_sommet - h_fleche));
        t.poly(&[(c.x(g - 0.25), c.y(v_sommet)), (c.x(ut), c.y(v_sommet)), pointe], if dir < 0.0 { toit_clair } else { toit_ombre }, 1.0);
        t.poly(&[(c.x(ut), c.y(v_sommet)), (c.x(dr + 0.25), c.y(v_sommet)), pointe], if dir >= 0.0 { toit_clair } else { toit_ombre }, 1.0);
        // épi de faîtage
        t.trait_(pointe, (pointe.0, pointe.1 - 1.5), 1.0, pierre_clair, 0.9);
    };

    if let Some((u1, v_tab)) = bout_viaduc {
        eperon(&mut t, u1 - 0.7, u1 + 0.9, v_tab + 0.65, 83);
        tour_pointue(&mut t, u1 + 0.1, 0.9, v_tab + 0.7, v_tab - 1.6, 1.6);
    }

    // Grande Salle à nef haute et pignon gothique (à gauche du donjon)
    let (gs0, gs1) = (uc - 2.4, uc + 0.25);
    t.poly(&[(c.x(gs0), c.y(vc - 1.3)), (c.x(gs1), c.y(vc - 1.3)), (c.x(gs1), c.y(vc + 1.0)), (c.x(gs0), c.y(vc + 1.0))], pierre_base, 1.0);
    t.poly(
        &[(c.x(gs0 - 0.15), c.y(vc - 1.3)), (c.x(gs1 + 0.1), c.y(vc - 1.3)), (c.x(gs1 - 0.1), c.y(vc - 2.65)), (c.x(gs0 + 0.25), c.y(vc - 2.65))],
        if dir >= 0.0 { toit_clair } else { toit_ombre },
        1.0,
    );
    // pignon pointu ouest et clocheton
    t.poly(&[(c.x(gs0 - 0.15), c.y(vc - 1.3)), (c.x(gs0 + 0.55), c.y(vc - 1.3)), (c.x(gs0 + 0.2), c.y(vc - 2.95))], pierre_clair, 0.85);

    // tour ouest de garde
    tour_pointue(&mut t, uc - 2.95, 1.05, vc + 1.0, vc - 3.1, 2.2);
    // grand donjon d'astronomie central et ses deux échauguettes
    tour_pointue(&mut t, uc + 0.85, 1.45, vc + 1.1, vc - 4.7, 3.1);
    tour_pointue(&mut t, uc + 0.05, 0.62, vc - 1.8, vc - 3.8, 1.5);
    tour_pointue(&mut t, uc + 1.62, 0.62, vc - 2.1, vc - 4.1, 1.5);
    // galerie couverte et tour de la volière à l'est
    t.poly(&[(c.x(uc + 1.5), c.y(vc - 0.6)), (c.x(uc + 2.4), c.y(vc - 0.6)), (c.x(uc + 2.4), c.y(vc + 0.3)), (c.x(uc + 1.5), c.y(vc + 0.3))], pierre_ombre, 1.0);
    tour_pointue(&mut t, uc + 2.55, 0.95, vc + 0.9, vc - 2.7, 2.0);

    // le jour, des baies sombres : le château a des fenêtres même éteint
    if !(sky.nuit || sky.soir) {
        let baie = lit(0x23263a);
        for &(uw, vw) in &[(uc - 2.95, vc - 2.1), (uc + 0.85, vc - 3.7), (uc + 0.72, vc - 2.3), (uc + 2.55, vc - 1.7), (uc - 1.6, vc - 0.65), (uc - 0.6, vc - 0.65)] {
            let (wx, wy) = (c.x(uw).round() as i32, c.y(vw).round() as i32);
            t.poser(wx, wy, baie, 0.9);
            t.poser(wx, wy + 1, baie, 0.9);
        }
    }
    // fenêtres dorées allumées au crépuscule et dans la nuit
    if sky.nuit || sky.soir {
        let or_vif = if sky.nuit { hex(0xffd468) } else { hex(0xffbe52) };
        let or_doux = hex(0xe89232);
        // lancettes de la Grande Salle
        for k in 0..4 {
            let uw = gs0 + 0.45 + k as f32 * 0.55;
            let (wx, wy) = (c.x(uw).round() as i32, c.y(vc - 0.65).round() as i32);
            t.poser(wx, wy, or_vif, 0.95);
            t.poser(wx, wy + 1, or_doux, 0.85);
        }
        // fenêtres des tours
        for &(uw, vw) in &[
            (uc - 2.95, vc - 2.1),
            (uc - 2.95, vc - 0.8),
            (uc + 0.85, vc - 3.7),
            (uc + 0.72, vc - 2.3),
            (uc + 1.05, vc - 1.1),
            (uc + 2.55, vc - 1.7),
        ] {
            t.poser(c.x(uw).round() as i32, c.y(vw).round() as i32, or_vif, 0.92);
        }
    }

    for (i, (&p, &a)) in t.px.iter().zip(&avant).enumerate() {
        if p != a {
            voile[i] = 0;
        }
    }
}

/// Partage les rangées de `px` (et de leur `voile`), de `wd` pixels, entre les cœurs ; `f` reçoit chaque bande et le
/// numéro de sa première rangée. Chaque fil pose les paliers de la cour fine, qui sont propres à chaque fil.
fn sur_les_coeurs<F: Fn(&mut [u32], &mut [u8], usize) + Sync>(px: &mut [u32], voile: &mut [u8], wd: usize, f: F) {
    let rangees = px.len() / wd.max(1);
    let fils = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 16).min(rangees.max(1));
    if fils <= 1 || rangees < 16 {
        f(px, voile, 0);
        return;
    }
    let par = rangees.div_ceil(fils);
    let f = &f;
    std::thread::scope(|s| {
        for (k, (p, v)) in px.chunks_mut(par * wd).zip(voile.chunks_mut(par * wd)).enumerate() {
            s.spawn(move || {
                paliers(PALIERS);
                f(p, v, k * par);
            });
        }
    });
}

/// Un disque vu à travers la part de ciel du fond : derrière les monts, rien.
#[allow(clippy::too_many_arguments)]
fn disque_ciel(t: &mut Toile, voile: &[u8], cx: f32, cy: f32, r: f32, c: Rgb, a: f32, doux: f32) {
    if r <= 0.0 || a <= 0.0 {
        return;
    }
    let (xa, xb) = ((cx - r - 1.0).floor().max(0.0) as i32, ((cx + r + 1.0).ceil() as i32).min(t.w as i32));
    let (ya, yb) = ((cy - r - 1.0).floor().max(0.0) as i32, ((cy + r + 1.0).ceil() as i32).min(t.h as i32));
    for y in ya..yb {
        let dy = y as f32 + 0.5 - cy;
        for x in xa..xb {
            let ciel = voile[y as usize * t.w + x as usize];
            if ciel == 0 {
                continue;
            }
            let dx = x as f32 + 0.5 - cx;
            let d = (dx * dx + dy * dy).sqrt();
            if d >= r + 0.5 {
                continue;
            }
            let net = (r - d + 0.5).min(1.0);
            let f = 1.0 - doux * (d / r).min(1.0);
            t.poser(x, y, c, a * net * f * f * ciel as f32 / 255.0);
        }
    }
}

/// Les étoiles qui scintillent, la nuit claire.
fn etoiles(t: &mut Toile, voile: &[u8], c: &Cadre, sky: &Ciel, temps: f32) {
    for (cx, cy, r, teinte, a, doux) in etoiles_disques(c, sky, temps) {
        disque_ciel(t, voile, cx, cy, r, teinte, a, doux);
    }
}

/// Un disque du ciel : centre, rayon, couleur, opacité, flou du bord (`disque_ciel`).
type Disque = (f32, f32, f32, Rgb, f32, f32);

/// Les disques des étoiles, dans l'ordre où `etoiles` les pose.
fn etoiles_disques(c: &Cadre, sky: &Ciel, temps: f32) -> Vec<Disque> {
    let mut v = Vec::new();
    if !sky.nuit || sky.orage {
        return v;
    }
    let room = c.to - c.from;
    for i in 0..(room * 1.4) as i64 {
        let (u, vv) = (c.from + h(i * 7 + 1) * room, h(i * 13 + 5) * 16.0);
        let eclat = 0.55 + 0.45 * (temps * (0.15 + h(i * 3) * 0.3) + i as f32).sin();
        let grosse = h(i * 11 + 2) > 0.85;
        let teinte = if h(i + 9) > 0.6 { hex(0xfaf5dc) } else { hex(0xaab4dc) };
        v.push((c.x(u), c.y(vv), if grosse { 1.3 } else { 0.7 }, teinte, eclat, 0.3));
        if grosse && eclat > 0.85 {
            for (dx, dy) in [(2.0, 0.0), (-2.0, 0.0), (0.0, 2.0), (0.0, -2.0)] {
                v.push((c.x(u) + dx, c.y(vv) + dy, 0.6, teinte, 0.5, 0.3));
            }
        }
    }
    v
}

/// Les nuages qui passent derrière les monts, de droite à gauche, au pixel d'art net (user, 13-11 : « le ciel peut
/// être mieux, comme les nuages » ; l'étalon du propre, les engrenages) : des bosses rondes sur un ventre plat, un
/// liseré de lumière en haut de chaque bosse, l'ombre dans les jointures et sous le ventre, en aplats francs, sans
/// flou ; plus vite, plus nombreux et plus sombres dans l'orage.
/// Les quatre nuages, dans l'ordre de `nuages_places`.
const NUAGES: [&[&str]; 4] = [&NUAGE_GRAND, &NUAGE_MOYEN, &NUAGE_LONG, &NUAGE_PETIT];

/// Le coin haut-gauche de chaque nuage et son image (dans `NUAGES`), dans l'ordre où `nuages` les pose.
fn nuages_places(c: &Cadre, sky: &Ciel, temps: f32) -> Vec<(i32, i32, usize)> {
    let room = c.to - c.from;
    let n = ((room / 22.0).ceil() as i64).max(1) + if sky.orage { 3 } else { 0 };
    let vitesse = if sky.orage { 0.05 } else { 0.012 };
    let tour = room + 34.0;
    (0..n)
        .map(|i| {
            let depart = h(i * 41 + 3) * tour;
            let u = c.to + 14.0 - (depart + temps * vitesse * (0.7 + 0.6 * h(i * 3))).rem_euclid(tour);
            let k = match ((h(i * 11) * 6.0) as i64, sky.orage) {
                (0 | 1, _) | (2 | 3, true) => 0,
                (2 | 3, false) => 1,
                (4, _) => 2,
                _ => 3,
            };
            let (iw, ih) = (NUAGES[k][0].len() as i32, NUAGES[k].len() as i32);
            (c.x(u).round() as i32 - iw / 2, c.y(3.6 + h(i * 7 + 1) * 4.2).round() as i32 - ih, k)
        })
        .collect()
}

/// Les teintes des nuages (le liseré, le corps, la jointure, l'ombre, le ventre) et leur opacité.
fn nuages_teintes(sky: &Ciel) -> ([u32; 5], f32) {
    let teintes: [u32; 5] = if sky.orage {
        [0x7a7e8c, 0x5e6270, 0x50546a, 0x44485a, 0x34384a]
    } else if sky.nuit {
        [0x4a5680, 0x34406a, 0x2e3962, 0x283258, 0x1c2444]
    } else if sky.soir {
        [0xffe2cc, 0xf6c0aa, 0xdaa2a2, 0xb47e92, 0x8a5a7a]
    } else {
        [0xfbfdff, 0xe8eff8, 0xd0dcea, 0xb8c8dc, 0x9cb0c8]
    };
    (teintes, if sky.nuit { 0.75 } else { 1.0 })
}

/// Les quatre nuages en une image pour le GPU : une rangée de codes par ligne (1 à 5 : W, B, M, S, D ; 0 vide),
/// l'une sous l'autre ; et pour chacun, sa première rangée, sa largeur, sa hauteur.
#[allow(dead_code)]
pub fn atlas_nuages() -> (usize, usize, Vec<u32>, [(i32, i32, i32); 4]) {
    let w = NUAGES.iter().map(|n| n[0].len()).max().unwrap_or(1);
    let h: usize = NUAGES.iter().map(|n| n.len()).sum();
    let mut px = vec![0u32; w * h];
    let mut places = [(0, 0, 0); 4];
    let mut y0 = 0;
    for (k, n) in NUAGES.iter().enumerate() {
        places[k] = (y0 as i32, n[0].len() as i32, n.len() as i32);
        for (j, ligne) in n.iter().enumerate() {
            for (i, l) in ligne.bytes().enumerate() {
                px[(y0 + j) * w + i] = match l {
                    b'W' => 1,
                    b'B' => 2,
                    b'M' => 3,
                    b'S' => 4,
                    b'D' => 5,
                    _ => 0,
                };
            }
        }
        y0 += n.len();
    }
    (w, h, px, places)
}

fn nuages(t: &mut Toile, voile: &[u8], c: &Cadre, sky: &Ciel, temps: f32) {
    let room = c.to - c.from;
    let n = ((room / 22.0).ceil() as i64).max(1) + if sky.orage { 3 } else { 0 };
    let vitesse = if sky.orage { 0.05 } else { 0.012 };
    let tour = room + 34.0;
    // le liseré, le corps, la jointure, l'ombre, le ventre
    let teintes: [u32; 5] = if sky.orage {
        [0x7a7e8c, 0x5e6270, 0x50546a, 0x44485a, 0x34384a]
    } else if sky.nuit {
        [0x4a5680, 0x34406a, 0x2e3962, 0x283258, 0x1c2444]
    } else if sky.soir {
        [0xffe2cc, 0xf6c0aa, 0xdaa2a2, 0xb47e92, 0x8a5a7a]
    } else {
        [0xfbfdff, 0xe8eff8, 0xd0dcea, 0xb8c8dc, 0x9cb0c8]
    };
    let a = if sky.nuit { 0.75 } else { 1.0 };
    let _ = (n, vitesse, tour);
    for (gauche, haut, k) in nuages_places(c, sky, temps) {
        let image = NUAGES[k];
        for (j, ligne) in image.iter().enumerate() {
            for (k, l) in ligne.bytes().enumerate() {
                let teinte = match l {
                    b'W' => teintes[0],
                    b'B' => teintes[1],
                    b'M' => teintes[2],
                    b'S' => teintes[3],
                    b'D' => teintes[4],
                    _ => continue,
                };
                let (x, y) = (gauche + k as i32, haut + j as i32);
                if x < 0 || y < 0 || x >= t.w as i32 || y >= t.h as i32 {
                    continue;
                }
                let ciel = voile[y as usize * t.w + x as usize];
                if ciel > 0 {
                    t.poser(x, y, hex(teinte), a * ciel as f32 / 255.0);
                }
            }
        }
    }
}

const NUAGE_GRAND: [&str; 18] = [
    ".....................WWWWWWWWWW...................",
    "....................WBBBBBBBBBBW..................",
    ".............WWWWWWWBBBBBBBBBBBBW.................",
    "............WBBBBBBWMBBBBBBBBBBBB.................",
    "...........WBBBBBBBBWMBBBBBBBBBMMWWWW.............",
    "..........WBBBBBBBBBBWMBBBBBBBMWWBBBBWW...........",
    ".........WBBBBBBBBBMMMWBBBBBBMWMMBBBBBBW..........",
    "......WWWWMMBBBBBMMWWWWMMBBMMWWWWMMBBBMMWWWW......",
    "....WWBBBBWWBBBBBWWBBBBWWBBWWBBBBWWBBBWWBBBBWW....",
    "....BBBBBBBBMBBBMBBBBBBBBMMBBBBBBBBMBMBBBBBBBB....",
    "...WBBBBBBBBWBBBWBBBBBBBBWWBBBBBBBBWBWBBBBBBBBW...",
    "...BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB...",
    "...BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB...",
    "...SSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSS...",
    "....SSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSS....",
    "....DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD....",
    "..................................................",
    "..................................................",
];
const NUAGE_MOYEN: [&str; 14] = [
    ".................WWWWWWWW...........",
    "................WBBBBBBBBW..........",
    "...........WWWW.MBBBBBBBBB..........",
    ".........WWBBBBWWBBBBBBBBBW.........",
    ".........BBBBBBMMMMBBBBBBMWWWW......",
    ".....WWWWMBBBBMWWWWMBBBBMWBBBBW.....",
    "....WBBBBWMBBMWBBBBWMBBBWBBBBBBW....",
    "...WBBBBBBWBBWBBBBBBWBBBBBBBBBBB....",
    "...BBBBBBBBBBBBBBBBBBBBBBBBBBBBB....",
    "...SSSSSSSSSSSSSSSSSSSSSSSSSSSSS....",
    "...SSSSSSSSSSSSSSSSSSSSSSSSSSSS.....",
    "....DDDDDDDDDDDDDDDDDDDDDDDDDD......",
    "....................................",
    "....................................",
];
const NUAGE_PETIT: [&str; 9] = [
    "........WWWW..........",
    ".......WBBBBW.........",
    "......WBBBBBBW........",
    "...WWWWMBBBBBMWWWW....",
    "..WBBBBWBBBBBWBBBBW...",
    "..SSSSSSSSSSSSSSSSS...",
    "..SSSSSSSSSSSSSSSSS...",
    "..DDDDDDDDDDDDDDDDD...",
    "......................",
];
const NUAGE_LONG: [&str; 10] = [
    "........................WWWWWWWW..........................",
    "..................WWWW..BBBBBBBB..........................",
    "..........WWWW...WBBBBWWBBBBBBBBW..WWWW...................",
    ".........WBBBBW.WBBBBBBWBBBBBBBBB.WBBBBW...WWWW...........",
    "....WWWWWBBBBBBWBBBBBBBBBBBBBBBBBWBBBBBBW.WBBBBW.WWWW.....",
    "...WBBBBWBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBWBBBBW....",
    "...SSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSS....",
    "...SSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSSS....",
    "...DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD....",
    "..........................................................",
];


//// Les cascades des cols : de minces filets qui sortent d'une entaille de la roche (un col en V, jamais un sommet),
/// sautent de corniche en corniche (un pas de côté et un bouillon d'écume à chaque saut), dans une coulée de roche
/// mouillée qui les tient au flanc ; la proche dévale une paroi de rochers qui perce la forêt et finit en embrun parmi
/// les sapins. Gelées l'hiver.
fn cascades(t: &mut Toile, bois: &[u8], c: &Cadre, sky: &Ciel, plan: &Plan, se: Saison, temps: f32) {
    let hiver = se == Saison::Hiver;
    for &(fx, pres) in plan.falls() {
        let fx = fx as f32 + 0.5;
        let crete = if pres { proche(fx) } else { haute(fx) };
        let haut = crete + if pres { 1.6 } else { 0.9 };
        let fin = if pres { 23.6 } else { proche(fx) };
        if fin <= haut {
            continue;
        }
        let graine = fx as i64 * 7 + if pres { 3 } else { 0 };
        let loin = if pres { 0.08 } else { 0.3 };
        // en u : un filet mince au loin, plus large de près
        let large = if pres { 1.1 } else { 0.5 };
        let vitesse = if pres { 1.6 } else { 0.9 };
        let (y_ent, y0, y1) = (((crete + 0.1) * c.demi) as i32, (haut * c.demi) as i32, (fin * c.demi) as i32);
        // une corniche tous les ~1,6 rang : le filet y fait un pas de côté
        let saut = 1.6;
        let place = |v: f32| {
            let k = ((v - haut) / saut).floor();
            fx + ((h(k as i64 * 29 + graine) - 0.5) * 2.2).round() * 0.32
        };
        let (tw, th) = (t.w, t.h);
        let devant_de = |x: i32, y: i32| {
            let (xc, yc) = ((x.max(0) as usize).min(tw - 1), (y.max(0) as usize).min(th - 1));
            1.0 - bois[yc * tw + xc] as f32 / 255.0
        };
        // la proche : une paroi de rochers en assises irrégulières, qui sort de la forêt
        if pres {
            // les teintes de la chaîne proche elle-même : la paroi en fait partie (plus sombre, elle faisait un bloc)
            let roche = [hex(0x34485a), hex(0x466070), hex(0x5c7888), hex(0x7894a2)];
            for y in (y0 - (0.8 * c.demi) as i32)..y1 {
                let v = (y as f32 + 0.5) / c.demi;
                let assise = ((v - haut) / 1.1).floor() as i64;
                let evase = ((v - haut) / (fin - haut)).clamp(0.0, 1.0) * 1.2;
                let (mg, md) = (0.3 + evase + h(assise * 11 + graine) * 0.6, 0.3 + evase + h(assise * 17 + graine) * 0.6);
                let a = place(v.max(haut));
                let (xa, xb) = (c.x(a - mg).round() as i32, c.x(a + large + md).round() as i32);
                let haut_assise = ((v - haut) / 1.1).rem_euclid(1.0) < 0.2;
                for x in xa..xb {
                    let devant = devant_de(x, y);
                    if devant <= 0.0 {
                        continue;
                    }
                    let f = (x - xa) as f32 / (xb - xa).max(1) as f32;
                    let cote = if sky.cote >= 0.0 { f } else { 1.0 - f };
                    let pan = roule(x as f32 / (1.4 * c.cw) + v * 0.8, graine + assise);
                    let k = (cote * 2.2 + pan * 1.6 - 0.4).clamp(0.0, 3.0) as usize;
                    let col = if haut_assise && hiver { hex(0xeef3f8) } else { roche[k.min(3)] };
                    t.poser(x, y, sky.lit(col, 0.28), devant);
                }
            }
        }
        // la coulée de roche mouillée, un pixel de part et d'autre du filet, qui naît en pointe sous la crête
        let mouille = sky.lit(if pres { hex(0x1e2826) } else { hex(0x34404e) }, loin);
        for y in y_ent..y1 {
            let v = (y as f32 + 0.5) / c.demi;
            let a = place(v.max(haut));
            let ouvre = ((v - crete) / (haut - crete + 0.6)).clamp(0.0, 1.0);
            let (xa, xb) = (c.x(a).floor() as i32 - 1, c.x(a + large * ouvre.max(0.4)).ceil() as i32 + 1);
            for x in xa..xb {
                let devant = devant_de(x, y);
                if devant > 0.0 {
                    let bord = x == xa || x == xb - 1;
                    t.poser(x, y, mouille, (if bord { 0.35 } else { 0.6 }) * devant * ouvre.max(0.3));
                }
            }
        }
        // l'eau
        for y in y0..y1 {
            let v = (y as f32 + 0.5) / c.demi;
            let a = place(v);
            // l'écume où il retombe, juste sous chaque corniche
            let bouillon = ((v - haut) / saut).rem_euclid(1.0) < 0.12 && v > haut + 0.5;
            let lg = large * (0.5 + 0.5 * ((v - haut) / 2.0).clamp(0.0, 1.0));
            let ga = (h(y as i64 * 7 + graine) > 0.7) as i32;
            let (xa, xb) = (c.x(a).floor() as i32 - ga, c.x(a + lg).ceil() as i32);
            for x in xa..xb {
                let devant = devant_de(x, y);
                if devant <= 0.0 {
                    continue;
                }
                let i = (x - xa).max(0);
                let teinte = if hiver {
                    if h((x / 2) as i64 * 3 + (y / 3) as i64 * 7) > 0.5 { hex(0xe4f2fa) } else { hex(0xbfe0f0) }
                } else if bouillon {
                    if h(x as i64 * 5 + y as i64 + (temps as i64 / 2)) > 0.3 { hex(0xffffff) } else { hex(0xd6f0fc) }
                } else {
                    let phase = h(i as i64 * 13 + graine) * 7.0;
                    let s = (y as f32 - temps * vitesse * (0.8 + h(i as i64 * 7 + graine) * 0.4) + phase).rem_euclid(7.0);
                    if x == xb - 1 && xb - xa > 2 {
                        hex(0x6ab4e2)
                    } else if s < 2.5 {
                        hex(0xf8fdff)
                    } else if s < 4.5 {
                        hex(0xc8eafa)
                    } else {
                        hex(0x8ccaee)
                    }
                };
                t.poser(x, y, sky.lit(teinte, loin), devant);
            }
        }
        // l'embrun au pied : parmi les pointes des sapins pour la proche, sur la crête qui cache le pied des lointaines
        if !hiver {
            let respire = 0.5 + 0.2 * (temps / 3.0).sin();
            let (r, a) = if pres { (1.6, 0.45) } else { (0.8, 0.3) };
            t.disque(c.x(place(fin) + large * 0.5), c.y(fin - 0.4), r * c.demi, sky.lit(hex(0xf4f9fc), 0.15), respire * a, 1.0);
        }
    }
}

/// Le ciel de la cour pour le GPU (§15.144, étape 5) : les disques des étoiles (centre, rayon, opacité ; couleur,
/// flou), les nuages (coin, image de `atlas_nuages`), leurs teintes et leur opacité, posés sur la part de ciel de
/// chaque pixel avec `paliers` paliers d'opacité.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CielGpu {
    pub disques: Vec<[f32; 8]>,
    pub nuages: Vec<[i32; 3]>,
    pub teintes: [[f32; 3]; 5],
    pub a: f32,
    pub paliers: f32,
}

/// Une cascade pour le GPU : ce que `cascades` calcule avant ses boucles, ses couleurs à la lumière de l'heure, et le
/// cadre de la cour à la résolution d'art.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CascadeGpu {
    pub fx: f32,
    pub pres: bool,
    pub hiver: bool,
    pub cote: bool,
    pub crete: f32,
    pub haut: f32,
    pub fin: f32,
    pub graine: i32,
    pub large: f32,
    pub vitesse: f32,
    pub y_ent: i32,
    pub y0: i32,
    pub y1: i32,
    pub tdemi: i32,
    pub from: f32,
    pub cw: f32,
    pub demi: f32,
    pub temps: f32,
    pub roche: [[f32; 3]; 4],
    pub neige: [f32; 3],
    pub mouille: [f32; 3],
    /// e4f2fa, bfe0f0, ffffff, d6f0fc, 6ab4e2, f8fdff, c8eafa, 8ccaee, à la lumière de l'heure
    pub eau: [[f32; 3]; 8],
    /// l'embrun au pied : centre, rayon, opacité ; sa couleur (rien l'hiver)
    pub embrun: Option<([f32; 4], [f32; 3])>,
}

/// Les cascades de `plan` pour le GPU, dans l'ordre où `cascades` les peint.
fn cascades_gpu(c: &Cadre, sky: &Ciel, plan: &Plan, se: Saison, temps: f32) -> Vec<CascadeGpu> {
    let hiver = se == Saison::Hiver;
    let mut v = Vec::new();
    for &(fx, pres) in plan.falls() {
        let fx = fx as f32 + 0.5;
        let crete = if pres { proche(fx) } else { haute(fx) };
        let haut = crete + if pres { 1.6 } else { 0.9 };
        let fin = if pres { 23.6 } else { proche(fx) };
        if fin <= haut {
            continue;
        }
        let graine = fx as i64 * 7 + if pres { 3 } else { 0 };
        let loin = if pres { 0.08 } else { 0.3 };
        let large = if pres { 1.1 } else { 0.5 };
        let vitesse = if pres { 1.6 } else { 0.9 };
        let (y_ent, y0, y1) = (((crete + 0.1) * c.demi) as i32, (haut * c.demi) as i32, (fin * c.demi) as i32);
        let roche = [hex(0x34485a), hex(0x466070), hex(0x5c7888), hex(0x7894a2)].map(|k| sky.lit(k, 0.28));
        let eau = [0xe4f2fa, 0xbfe0f0, 0xffffff, 0xd6f0fc, 0x6ab4e2, 0xf8fdff, 0xc8eafa, 0x8ccaee].map(|k| sky.lit(hex(k), loin));
        let saut = 1.6;
        let place = |vv: f32| {
            let k = ((vv - haut) / saut).floor();
            fx + ((h(k as i64 * 29 + graine) - 0.5) * 2.2).round() * 0.32
        };
        let embrun = (!hiver).then(|| {
            let respire = 0.5 + 0.2 * (temps / 3.0).sin();
            let (r, a) = if pres { (1.6, 0.45) } else { (0.8, 0.3) };
            ([c.x(place(fin) + large * 0.5), c.y(fin - 0.4), r * c.demi, respire * a], sky.lit(hex(0xf4f9fc), 0.15))
        });
        v.push(CascadeGpu {
            fx,
            pres,
            hiver,
            cote: sky.cote >= 0.0,
            crete,
            haut,
            fin,
            graine: graine as i32,
            large,
            vitesse,
            y_ent,
            y0,
            y1,
            tdemi: (temps as i64 / 2) as i32,
            from: c.from,
            cw: c.cw,
            demi: c.demi,
            temps,
            roche,
            neige: sky.lit(hex(0xeef3f8), 0.28),
            mouille: sky.lit(if pres { hex(0x1e2826) } else { hex(0x34404e) }, loin),
            eau,
            embrun,
        });
    }
    v
}

/// Le rectangle des pixels non vides de `px` (`w` × `h`) : gauche, haut, droite, bas.
fn emprise(px: &[u32], w: usize, h: usize) -> Option<(i32, i32, i32, i32)> {
    // par paquets de 16 pixels mis en un (le compilateur les vectorise), le pixel exact ensuite : le calque des oiseaux
    // est presque vide et se parcourait pixel à pixel à chaque tic (CHANTIER_DIORAMA_GPU.md, étape 3)
    const P: usize = 16;
    let premier = |l: &[u32]| -> Option<usize> {
        let k = l.chunks(P).position(|c| c.iter().fold(0, |a, &p| a | p) != 0)?;
        l[k * P..].iter().position(|&p| p != 0).map(|i| k * P + i)
    };
    let dernier = |l: &[u32]| -> Option<usize> {
        let k = l.rchunks(P).position(|c| c.iter().fold(0, |a, &p| a | p) != 0)?;
        let fin = l.len() - k * P;
        l[..fin].iter().rposition(|&p| p != 0)
    };
    let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
    for y in 0..h {
        let ligne = &px[y * w..(y + 1) * w];
        if let Some(a) = premier(ligne) {
            let z = dernier(ligne).unwrap_or(a);
            (l, r, t, b) = (l.min(a), r.max(z + 1), t.min(y), y + 1);
        }
    }
    (l < r).then_some((l as i32, t as i32, r as i32, b as i32))
}

// Vie du ciel de la cour : vol d'oiseaux en V le jour, silhouette rare d'un dragon (ou grand aigle) au-dessus des cimes,
/// et chouette mécanique messagère glissant au crépuscule et la nuit.
fn oiseaux(t: &mut Toile, c: &Cadre, sky: &Ciel, w: &Monde, temps: f32) {
    if sky.orage {
        return;
    }
    let room = c.to - c.from;
    if !sky.nuit {
        // vol d'oiseaux en V le jour
        let periode = 700.0;
        let tour = (temps / periode).floor() as i64;
        let f = (temps / periode).fract() * 2.6;
        if f <= 1.0 {
            let n = 3 + (h(tour * 5) * 3.0) as i64;
            let v0 = 4.0 + h(tour * 7) * 5.0;
            let u0 = c.to + 4.0 - f * (room + 10.0);
            for i in 0..n {
                let (u, v) = (u0 + (i as f32) * 1.6, v0 + (i as f32 * 0.9).sin().abs() * 1.4 + (i as f32) * 0.5);
                let bat = ((temps * 0.9 + i as f32 * 1.7).sin() * 0.5 + 0.5) * 0.8;
                let (x, y) = (c.x(u), c.y(v));
                let l = 0.7 * c.cw;
                let col = sky.lit(hex(0x2a3040), 0.25);
                t.trait_((x - l, y - bat * l), (x, y), 1.4, col, 0.9);
                t.trait_((x, y), (x + l, y - bat * l), 1.4, col, 0.9);
            }
        }
    }

    // la chouette mécanique messagère au crépuscule et dans la nuit claire, en lettres (chouette.rs) : laiton sous le
    // ciel, la lentille qui luit d'elle-même ; elle ne porte rien, elle rentre
    if sky.nuit || sky.soir {
        let periode = 460.0;
        let tour = (temps / periode).floor() as i64;
        let f = (temps / periode).fract() * 2.3;
        if f <= 1.0 {
            let vers_droite = tour % 2 == 0;
            let u = if vers_droite { c.from - 3.0 + f * (room + 6.0) } else { c.to + 3.0 - f * (room + 6.0) };
            let v = 6.2 + h(tour * 11 + 3) * 4.5 + (temps * 0.14).sin() * 0.45;
            let image = super::chouette::image(temps as i64);
            let (x, y) = (c.x(u).round() as i32 - 9, c.y(v).round() as i32 - 9);
            lettres(t, x, y, image, vers_droite, &|l| {
                let (k, luit) = super::chouette::couleur(l, false)?;
                Some(if luit { hex(k) } else { sky.lit(hex(k), 0.0) })
            });
        }
    }

    // le dragon : de loin en loin il passe au-dessus des monts (à chaque événement rare, il ne fait que ça)
    let rare_dragon = w.rare.as_ref().is_some_and(|r| r.kind == Rarete::Dragon);
    let periode_dr = 1350.0;
    let tour = (temps / periode_dr).floor() as i64;
    let f_dr = if rare_dragon { ((temps * 0.012).fract()) * 0.95 } else { (temps / periode_dr).fract() * 4.2 };
    if f_dr <= 1.0 && room >= 18.0 {
        let sens = if tour % 2 == 0 { 1.0 } else { -1.0 };
        let u = if sens > 0.0 { c.from - 6.0 + f_dr * (room + 12.0) } else { c.to + 6.0 - f_dr * (room + 12.0) };
        let v = 4.4 + h(tour * 13) * 1.6 + (temps * 0.08).sin() * 0.55;
        dragon(t, c, sky, u, v, sens, temps, f_dr);
    }
}

/// Le dragon qui passe, dessiné à la main en lettres (dragon.rs) : de jour rouge sombre au ventre d'or sous la lumière
/// de l'heure, ses ailes qui battent ; la nuit une silhouette où rougeoie la braise du ventre, l'œil d'or, et qui, au
/// milieu de sa traversée, ouvre la gueule et crache une gerbe de feu qui grandit puis s'éteint.
#[allow(clippy::too_many_arguments)]
fn dragon(t: &mut Toile, c: &Cadre, sky: &Ciel, u: f32, v: f32, sens: f32, temps: f32, f: f32) {
    use super::dragon as d;
    let nuit = sky.nuit;
    let tic = temps as i64;
    let feu = nuit && (0.35..0.6).contains(&f);
    let image = d::image(tic, feu);
    let miroir = sens < 0.0;
    let large = image[0].len() as i32;
    // le corps monte d'un pixel quand les ailes s'abaissent
    let monte = if std::ptr::eq(image.as_ptr(), d::BAS.as_ptr()) { -1 } else { 0 };
    let cx = if miroir { large - 1 - d::CORPS.0 } else { d::CORPS.0 };
    let (x, y) = (c.x(u).round() as i32 - cx, c.y(v).round() as i32 - d::CORPS.1 + monte);
    let teinte = |l: u8| {
        let (k, luit) = d::couleur(l, nuit)?;
        Some(if luit || nuit { hex(k) } else { sky.lit(hex(k), 0.0) })
    };
    lettres(t, x, y, image, miroir, &teinte);
    if feu {
        // la gerbe sort de la gueule, s'allonge puis se retire, rognée nette à sa longueur
        let souffle = ((f - 0.35) / 0.25 * PI).sin();
        let flamme = &d::FLAMME[(tic / 2).rem_euclid(2) as usize];
        let n = ((flamme[0].len() as f32 * souffle).ceil() as usize).clamp(1, flamme[0].len());
        let rognee: Vec<&str> = flamme.iter().map(|l| &l[..n]).collect();
        let fx = if miroir { x + large - d::GUEULE_FEU.0 - n as i32 } else { x + d::GUEULE_FEU.0 };
        lettres(t, fx, y + d::GUEULE_FEU.1, &rognee, miroir, &teinte);
    }
}

/// Les couleurs d'une grappe de feuilles, de l'ombre à la lumière, selon la saison (or lumineux de Mallorn à l'automne).
fn feuillage(se: Saison) -> Option<[Rgb; 4]> {
    Some(match se {
        Saison::Automne => [hex(0x8e4614), hex(0xc9781c), hex(0xeab434), hex(0xfce276)],
        Saison::Ete => [hex(0x1f4626), hex(0x2c6230), hex(0x3e7e36), hex(0x5e9a44)],
        Saison::Printemps => [hex(0x33702c), hex(0x4f9038), hex(0x6eb04a), hex(0x96cc62)],
        Saison::Hiver => return None,
    })
}

/// Le grand Mallorn / chêne féerique : ses branches en éventail, deux lanternes de fer forgé suspendues aux branches basses,
/// sa couronne en grappes qui se balancent au vent, et ses feuilles d'or ou pétales qui tombent en tournoyant.
/// Ce que `arbre` peint : tout ; sa forme au repos, sans balancement ni ce qui vit dessus (la couche que le GPU
/// balance, §15.144 étape 5) ; ou seulement ce qui vit dessus (les feuilles qui tombent, les lanternes).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Partie {
    Tout,
    Repos,
    Vivant,
}

/// Le balancement de l'arbre, tel que le GPU le refait sur sa forme au repos : chaque rangée d'art `y` glisse de
/// `sin(phase + v / 3) × vent × clamp((ty + r − v) / 2r, 0, 1) × cw` pixels, `v = (y + 0,5) / demi`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArbreGpu {
    pub phase: f32,
    /// la phase avance de tant de radians par seconde (étape 7 : le GPU la fait suivre l'écran entre deux images)
    pub vitesse: f32,
    pub rythme: f32,
    pub vent: f32,
    pub ty: f32,
    pub r: f32,
    pub cw: f32,
    pub demi: f32,
}

/// Le balancement de l'arbre de `plan` à l'instant `temps`.
fn arbre_gpu(c: &Cadre, sky: &Ciel, plan: &Plan, temps: f32) -> ArbreGpu {
    let r = plan.tree.1 as f32;
    let (vent, rythme) = if sky.orage { (1.4, 3.0) } else { (0.6, 7.0) };
    ArbreGpu { phase: ((temps / rythme) as f64).rem_euclid(std::f64::consts::TAU) as f32, vitesse: 0.0, rythme, vent, ty: r + 0.5, r, cw: c.cw, demi: c.demi }
}

fn arbre(t: &mut Toile, c: &Cadre, sky: &Ciel, plan: &Plan, se: Saison, temps: f32, partie: Partie) {
    let (bois_, vivant) = (partie != Partie::Vivant, partie != Partie::Repos);
    let (tx, r) = (plan.tree.0 as f32 + 0.5, plan.tree.1 as f32);
    let ty = r + 0.5;
    let dir = sky.cote;
    let vent = if sky.orage { 1.4 } else { 0.6 };
    let rythme = if sky.orage { 3.0 } else { 7.0 };
    let balance = |v: f32| if partie == Partie::Repos { 0.0 } else { (temps / rythme + v / 3.0).sin() * vent * ((ty + r - v) / (2.0 * r)).clamp(0.0, 1.0) };
    let bois = sky.lit(hex(0x564232), 0.0);
    let mut attaches_lanternes = [(0.0f32, 0.0f32); 2];
    // les branches : trois paires depuis le tronc
    for (i, b) in [0.45f32, 1.0, 1.8].iter().enumerate() {
        for (idx_c, cote) in [-1.0f32, 1.0].iter().copied().enumerate() {
            let up0 = i as f32 * 1.5 + 0.2;
            let up1 = ((r - 1.0) / b).min(3.0 + r * 0.8);
            let (v0, v1) = (ty + 3.0 - up0, ty + 3.0 - up1);
            let (u0, u1) = (tx + cote * up0 * b, tx + cote * up1 * b + balance(v1));
            // la branche se courbe un peu vers le haut, puis se fourche en rameaux
            let (um, vm) = ((u0 + u1) * 0.5 - cote * 0.3, (v0 + v1) * 0.5 - 0.4);
            if i == 0 {
                attaches_lanternes[idx_c] = (um, vm);
            }
            let ep = (0.55 - i as f32 * 0.1) * c.cw;
            if bois_ {
                t.trait_((c.x(u0), c.y(v0)), (c.x(um), c.y(vm)), ep, bois, 1.0);
            }
            if bois_ {
                t.trait_((c.x(um), c.y(vm)), (c.x(u1), c.y(v1)), ep * 0.7, bois, 1.0);
            }
            let longueur = ((u1 - um).powi(2) + (v1 - vm).powi(2)).sqrt();
            for (j, (du, dv)) in [(0.55f32, -0.75f32), (0.9, -0.2), (0.1, -1.0)].iter().enumerate() {
                let l = longueur * (0.45 + h(i as i64 * 13 + j as i64 + if cote > 0.0 { 7 } else { 0 }) * 0.3);
                let (ur, vr) = (u1 + cote * du * l, v1 + dv * l);
                if bois_ {
                    t.trait_((c.x(u1), c.y(v1)), (c.x(ur), c.y(vr)), ep * 0.35, bois, 1.0);
                }
                if se == Saison::Hiver {
                    if bois_ {
                        t.trait_((c.x(u1), c.y(v1) - 1.5), (c.x(ur), c.y(vr) - 1.5), 1.2, sky.lit(hex(0xeef2f8), 0.0), 0.8);
                    }
                }
                // et du milieu de la branche, un rameau de plus
                let (us, vs) = (um + cote * du * l * 0.6, vm + dv * l * 0.7);
                if bois_ {
                    t.trait_((c.x(um), c.y(vm)), (c.x(us), c.y(vs)), ep * 0.3, bois, 1.0);
                }
            }
            if se == Saison::Hiver {
                if bois_ {
                    t.trait_((c.x(u0), c.y(v0) - 0.3 * c.demi), (c.x(um), c.y(vm) - 0.3 * c.demi), 1.6, sky.lit(hex(0xeef2f8), 0.0), 0.9);
                }
                if bois_ {
                    t.trait_((c.x(um), c.y(vm) - 0.25 * c.demi), (c.x(u1), c.y(v1) - 0.25 * c.demi), 1.4, sky.lit(hex(0xeef2f8), 0.0), 0.9);
                }
            }
        }
    }
    if let Some(couleurs) = feuillage(se) {
        let couleurs = couleurs.map(|k| sky.lit(k, 0.0));
        // les grappes, réparties dans la couronne
        let n = 18;
        let grappes: Vec<(f32, f32, f32)> = (0..n)
            .map(|i| {
                let a = h(i * 7 + 1) * 2.0 * PI;
                let rr = h(i * 7 + 2).sqrt() * 0.8;
                let v = (ty - 0.5 + a.sin() * rr * (r + 1.0) * 0.8).min(ty + 0.55 * r);
                let u = tx + a.cos() * rr * (r + 1.5) / 0.85;
                (u + balance(v), v, r * (0.34 + h(i * 7 + 3) * 0.16))
            })
            .collect();
        let lumiere = |u: f32, v: f32| ((u - tx) * dir * 0.6 - (v - ty) * 0.8) / r;
        let contour = sky.lit(if se == Saison::Automne { hex(0x4a220a) } else { hex(0x10261a) }, 0.0);
        if bois_ {
            for (i, &(u, v, g)) in grappes.iter().enumerate() {
                grappe(t, c.x(u), c.y(v + 0.15 * g), g * c.demi + 1.0, contour, i as i64 * 5);
            }
            for (i, &(u, v, g)) in grappes.iter().enumerate() {
                grappe(t, c.x(u), c.y(v + 0.15 * g), g * c.demi, couleurs[0], i as i64 * 5);
            }
            for (i, &(u, v, g)) in grappes.iter().enumerate() {
                grappe(t, c.x(u - dir * 0.08 * g), c.y(v - 0.1 * g), g * 0.85 * c.demi, couleurs[1], i as i64 * 5 + 1);
            }
            for (i, &(u, v, g)) in grappes.iter().enumerate() {
                if lumiere(u, v) > -0.15 {
                    grappe(t, c.x(u + dir * 0.25 * g), c.y(v - 0.32 * g), g * 0.55 * c.demi, couleurs[2], i as i64 * 5 + 2);
                }
            }
            // des feuilles en touches, pour le grain
            for (i, &(u, v, g)) in grappes.iter().enumerate() {
                for k in 0..7 {
                    let (du, dv) = ((h(i as i64 * 31 + k * 3) - 0.5) * 1.6 * g, (h(i as i64 * 31 + k * 3 + 1) - 0.5) * 1.6 * g);
                    if k % 2 == 1 && lumiere(u + du, v + dv) < 0.2 {
                        continue;
                    }
                    let teinte = if lumiere(u + du, v + dv) > 0.2 { couleurs[3] } else { couleurs[2] };
                    let fleur = se == Saison::Printemps && k == 0;
                    let (x, y) = (c.x(u + du) as i32, c.y(v + dv) as i32);
                    let teinte = if fleur { sky.lit(hex(0xf8c4d8), 0.0) } else { teinte };
                    t.poser(x, y, teinte, 1.0);
                    if k % 3 == 0 {
                        t.poser(x + 1, y, teinte, 1.0);
                    }
                }
            }
        }
        // celles qui tombent, en tournoyant, le vent les prenant à gauche
        if vivant && matches!(se, Saison::Automne | Saison::Printemps) {
            for i in 0..5i64 {
                let periode = 150.0 + h(i * 3) * 90.0;
                let age = temps + i as f32 * 53.0;
                let tour = (age / periode).floor() as i64;
                let f = (age / periode).fract();
                let (v0, v1) = (ty - 1.0, SOL + 1.6);
                let v = v0 + f * (v1 - v0);
                let u = tx - r * 0.8 + h(i * 11 + tour * 17) * r * 1.6 - f * 4.0 + (temps / 9.0 + i as f32).sin() * 1.2;
                let teinte = if se == Saison::Printemps { hex(0xf8c4d8) } else { [hex(0xe8a832), hex(0xd4741e), hex(0xf8dc68)][i as usize % 3] };
                let (x, y) = (c.x(u), c.y(v));
                let tourne = (temps * 0.5 + i as f32).sin();
                t.trait_((x - 2.0 * tourne, y - 1.0), (x + 2.0 * tourne, y + 1.0), 2.0, sky.lit(teinte, 0.0), 1.0);
            }
        }
    }

    // deux lanternes féeriques de fer forgé, pendues SOUS la couronne (au bord bas du feuillage, ou aux branches basses
    // quand l'arbre est nu) pour se découper sur le fond : dedans, elles se perdaient comme des pinceaux
    let allume = sky.nuit || sky.soir || sky.orage;
    let fer = sky.lit(hex(0x1e2028), 0.0);
    let feuillu = feuillage(se).is_some();
    for (idx, &(ub, vb)) in attaches_lanternes.iter().enumerate() {
        if ub <= 0.0 || !vivant {
            continue;
        }
        let cote = if idx == 0 { -1.0 } else { 1.0 };
        let (ua, va) = if feuillu { (tx + cote * r * 0.7, ty + r * 0.62) } else { (ub, vb) };
        let osc = (temps / (rythme * 0.85) + idx as f32 * 2.1).sin() * (0.22 + vent * 0.15);
        let (ul, vl) = (ua + osc, va + 1.3);
        let (lw, lh) = (0.5, 1.5);
        if allume {
            let pulse = 0.88 + 0.12 * (temps * 0.35 + idx as f32 * 1.9).sin();
            t.disque(c.x(ul), c.y(vl + lh * 0.5), 3.0 * c.demi, hex(0xffa434), 0.22 * pulse, 1.0);
            t.disque(c.x(ul), c.y(vl + lh * 0.5), 1.4 * c.demi, hex(0xffd264), 0.38 * pulse, 0.8);
        }
        // la chaînette
        t.trait_((c.x(ua), c.y(va)), (c.x(ul), c.y(vl - 0.3)), 1.0, fer, 0.95);
        // l'anneau, le chapeau pointu qui déborde, la cage et sa vitre, le fond et sa pointe
        t.poser(c.x(ul).round() as i32, c.y(vl - 0.45).round() as i32, fer, 1.0);
        t.poly(&[(c.x(ul - lw - 0.2), c.y(vl + 0.15)), (c.x(ul + lw + 0.2), c.y(vl + 0.15)), (c.x(ul), c.y(vl - 0.4))], fer, 1.0);
        t.poly(&[(c.x(ul - lw), c.y(vl + 0.1)), (c.x(ul + lw), c.y(vl + 0.1)), (c.x(ul + lw), c.y(vl + lh)), (c.x(ul - lw), c.y(vl + lh))], fer, 1.0);
        let verre = if allume { hex(0xffd870) } else { sky.lit(hex(0x8aa0b4), 0.0) };
        let reflet = if allume { hex(0xfff6d0) } else { sky.lit(hex(0xc4d4e2), 0.0) };
        let (gx0, gx1) = (c.x(ul - lw).round() as i32 + 1, c.x(ul + lw).round() as i32 - 1);
        let (gy0, gy1) = (c.y(vl + 0.1).round() as i32 + 1, c.y(vl + lh).round() as i32 - 1);
        for y in gy0..gy1 {
            for x in gx0..gx1 {
                t.poser(x, y, if x == gx0 && y < gy0 + 2 { reflet } else { verre }, 1.0);
            }
        }
        if allume {
            t.poser((gx0 + gx1) / 2, (gy0 + gy1) / 2, hex(0xffffff), 1.0);
        }
        t.poser(c.x(ul).round() as i32, c.y(vl + lh + 0.3).round() as i32, fer, 1.0);
    }
}

/// Une grappe de feuilles : un rond bosselé (son rayon varie avec l'angle), à bord net.
fn grappe(t: &mut Toile, cx: f32, cy: f32, r: f32, c: Rgb, graine: i64) {
    let (xa, xb) = ((cx - r * 1.2).floor().max(0.0) as i32, ((cx + r * 1.2).ceil() as i32).min(t.w as i32));
    let (ya, yb) = ((cy - r * 1.2).floor().max(0.0) as i32, ((cy + r * 1.2).ceil() as i32).min(t.h as i32));
    // la bosse va de 0 à 1 (`roule` reste sous 1) : le bord tombe entre 0,82 r et 1,12 r. En deçà, le pixel est plein,
    // au-delà vide, sans calculer l'angle ni le bruit, qui ne servent qu'à l'anneau entre les deux (plan Völund, 3d :
    // l'arbre prenait 4 ms d'une image de 7,5, identique au pixel près)
    // le tri se fait au carré de la distance, ses marges (0,81 et 1,13) couvrent l'écart d'arrondi avec `hypot`
    let (plein, vide) = ((r * 0.81).powi(2), (r * 1.13).powi(2));
    // Völund 5o : la grappe prenait 1,8 ms des 5 ms d'une image de la forge. Ce qui ne change pas d'un pixel à l'autre
    // sort de la boucle, au pixel près (empreinte_forge) : la couleur compactée une fois (`poser` à l'opacité 1 l'écrit
    // telle quelle, quels que soient les paliers), les bornes déjà dans la toile, et les quatorze valeurs de `hasard` que
    // les deux bruits lisent (`a` va de 0 à 1 : `a × 6` tombe sur les nœuds 0 à 7, `(a − 1) × 6` sur −6 à 1)
    let teinte = pack(c);
    let noeuds: [f64; 14] = std::array::from_fn(|k| hasard((k as i64 - 6) * 7 + graine));
    let bruit = |x: f32| -> f32 {
        let x = x as f64;
        let i = x.floor();
        let f = x - i;
        let u = f * f * (3.0 - 2.0 * f);
        let i = i as i64;
        match (usize::try_from(i + 6), usize::try_from(i + 7)) {
            (Ok(k), Ok(l)) if l < 14 => (noeuds[k] * (1.0 - u) + noeuds[l] * u) as f32,
            _ => roule(x as f32, graine),
        }
    };
    // la bosse est une moyenne des nœuds : l'anneau se resserre entre le plus bas et le plus haut d'entre eux
    let (bas, haut) = noeuds.iter().fold((f64::MAX, f64::MIN), |(b, h), &n| (b.min(n), h.max(n)));
    let (plein, vide) = (plein.max((r * (0.82 + 0.3 * bas as f32) * 0.9999).powi(2)), vide.min((r * (0.82 + 0.3 * haut as f32) * 1.0001).powi(2)));
    // Völund 5o, suite : dans l'anneau, l'angle se prend d'abord par `atan2_vite` (écart sous 1e-5 radian, compté ici
    // 5e-5 de tour) et la distance par `sqrt`. La bosse ne varie que de `pente` par tour : le bord rendu ne peut
    // différer que dans une marge de `r × (0,3 × pente × 5e-5 + 3e-5)`, où seul le calcul exact d'avant tranche. Au
    // pixel près (empreinte_forge) : les grappes passent de 1,06 à 0,66 ms par image.
    let pas = noeuds.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f64, f64::max);
    let pente = (9.0 * pas + (haut - bas)) as f32;
    let marge = r * (0.3 * pente * 5e-5 + 3e-5);
    // le tour en `SECTEURS` parts : sur chacune (élargie de l'écart de l'angle rapide), la bosse reste à `pente × demi-part`
    // de sa valeur au milieu ; d'où un disque plein et un disque vide par part, et l'anneau fin réduit à leur entre-deux
    const SECTEURS: usize = 128;
    let demi_part = 0.5 / SECTEURS as f32 + 5e-5;
    let parts: [(f32, f32); SECTEURS] = std::array::from_fn(|k| {
        let a = (k as f32 + 0.5) / SECTEURS as f32;
        let b = bruit(a * 6.0) * (1.0 - a) + bruit((a - 1.0) * 6.0) * a;
        let (lo, hi) = ((b - pente * demi_part).max(bas as f32), (b + pente * demi_part).min(haut as f32));
        ((r * (0.82 + 0.3 * lo) * 0.9999).powi(2).max(plein), (r * (0.82 + 0.3 * hi) * 1.0001).powi(2).min(vide))
    });
    // par rangée, ce qui est sûrement dans le disque plein se remplit d'un trait, ce qui est sûrement hors du disque vide
    // ne se visite pas : à un centième de pixel des deux bords près, le tri de chaque pixel reste celui d'avant
    let (rp, rv) = (plein.sqrt(), vide.sqrt());
    marquer(t.px, xa, ya, xb, yb);
    for y in ya..yb {
        let dy = y as f32 + 0.5 - cy;
        let ligne = &mut t.px[y as usize * t.w..][..t.w];
        if dy.abs() >= rv + 0.01 {
            continue;
        }
        let ev = (vide - dy * dy).max(0.0).sqrt() + 0.01;
        let (va, vb) = (((cx - ev - 0.5).floor() as i32).max(xa), ((cx + ev - 0.5).ceil() as i32 + 1).min(xb));
        let ep = if dy.abs() < rp - 0.01 { (plein - dy * dy).max(0.0).sqrt() - 0.01 } else { -1.0 };
        // les x dont le centre est à moins de `ep` de `cx`
        let (pa, pb) = if ep > 0.0 { (((cx - ep - 0.5).ceil() as i32).max(va), ((cx + ep - 0.5).floor() as i32 + 1).min(vb)) } else { (va, va) };
        let (pa, pb) = if pb > pa { (pa, pb) } else { (va, va) };
        if pb > pa {
            ligne[pa as usize..pb as usize].fill(teinte);
        }
        for x in (va..pa).chain(pb.max(va)..vb) {
            let dx = x as f32 + 0.5 - cx;
            let d2 = dx * dx + dy * dy;
            if d2 >= vide {
                continue;
            }
            if d2 < plein {
                ligne[x as usize] = teinte;
                continue;
            }
            let av = (atan2_vite(dy, dx) / (2.0 * PI) + 0.5).clamp(0.0, 1.0);
            let (pk, vk) = parts[((av * SECTEURS as f32) as usize).min(SECTEURS - 1)];
            if d2 >= vk {
                continue;
            }
            if d2 < pk {
                ligne[x as usize] = teinte;
                continue;
            }
            let ecart = d2.sqrt() - r * (0.82 + 0.3 * (bruit(av * 6.0) * (1.0 - av) + bruit((av - 1.0) * 6.0) * av));
            let dedans = if ecart.abs() > marge {
                ecart < 0.0
            } else {
                let d = dx.hypot(dy);
                let a = dy.atan2(dx) / (2.0 * PI) + 0.5;
                // cinq à sept bosses autour, le raccord en a = 0 fondu
                let bosse = bruit(a * 6.0) * (1.0 - a) + bruit((a - 1.0) * 6.0) * a;
                d < r * (0.82 + 0.3 * bosse)
            };
            if dedans {
                ligne[x as usize] = teinte;
            }
        }
    }
}

/// `atan2` à moins de 1e-5 radian : un polynôme minimax sur l'octant, replié par symétries (Völund 5o, l'anneau des
/// grappes). Même convention que `f32::atan2` : de −π à π, π sur la demi-droite des x négatifs.
#[inline]
fn atan2_vite(y: f32, x: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    let (lo, hi) = if ax < ay { (ax, ay) } else { (ay, ax) };
    if hi == 0.0 {
        return 0.0;
    }
    let q = lo / hi;
    let s = q * q;
    let mut a = q * (0.999_977_26 + s * (-0.332_623_47 + s * (0.193_543_46 + s * (-0.116_432_87 + s * (0.052_653_32 + s * -0.011_721_20)))));
    if ay > ax {
        a = PI / 2.0 - a;
    }
    if x < 0.0 {
        a = PI - a;
    }
    if y < 0.0 {
        -a
    } else {
        a
    }
}

/// Le seau du puits : cerclé de cuivre poli, il pend sous le treuil, descend de temps en temps dans le puits et remonte
/// en gouttant, tandis qu'un reflet étoilé danse au bord de l'eau la nuit.
fn puits(t: &mut Toile, c: &Cadre, sky: &Ciel, plan: &Plan, se: Saison, temps: f32) {
    let Some(p) = plan.well else { return };
    let p = p as f32;
    let cycle = (temps + p * 37.0).rem_euclid(480.0);
    // où est le haut du seau, et s'il bouge
    let (haut, bouge) = match cycle {
        a if a < 400.0 => (22.4, false),
        a if a < 425.0 => (22.4 + (a - 400.0) / 25.0 * 4.0, true),
        a if a < 440.0 => (26.4, false),
        a if a < 465.0 => (26.4 - (a - 440.0) / 25.0 * 4.0, true),
        _ => (22.4, false),
    };
    let lit = |k: u32| sky.lit(hex(k), 0.0);
    let corde = p + 4.5;
    t.trait_((c.x(corde), c.y(20.5)), (c.x(corde), c.y(haut.min(23.9))), 1.4, lit(0xa89e88), 1.0);
    // la manivelle de fer forgé et poignée de bois, à droite du poteau
    let angle = if bouge { temps * 0.8 } else { 0.6 };
    let (mx, my) = (c.x(p + 8.4), c.y(20.0));
    let (bx, by) = (mx + angle.cos() * 0.9 * c.cw, my + angle.sin() * 0.9 * c.demi);
    t.trait_((mx, my), (bx, by), 2.0, lit(0x464858), 1.0);
    t.disque(bx, by, 0.28 * c.demi, lit(0x9a6432), 1.0, 0.0);
    // léger scintillement argenté à l'intérieur de la margelle la nuit
    if sky.nuit && se != Saison::Hiver {
        let scint = 0.45 + 0.45 * (temps * 0.22 + p).sin();
        let u_eau = p + 3.2 + (temps * 0.09).sin() * 1.1;
        t.trait_((c.x(u_eau), c.y(23.75)), (c.x(u_eau + 1.1), c.y(23.75)), 1.0, hex(0x8cd8ff), scint * 0.75);
    }
    // le seau de chêne cerclé de cuivre, caché par la margelle quand il descend
    if haut < 23.9 {
        let bas = (haut + 1.3).min(23.9);
        t.poly(&[(c.x(p + 3.5), c.y(haut)), (c.x(p + 5.5), c.y(haut)), (c.x(p + 5.3), c.y(bas)), (c.x(p + 3.7), c.y(bas))], lit(0x6e4426), 1.0);
        t.trait_((c.x(p + 3.85), c.y(haut)), (c.x(p + 3.95), c.y(bas)), 1.1, lit(0x946238), 0.85);
        for v in [haut + 0.3, haut + 1.0] {
            if v < bas {
                t.trait_((c.x(p + 3.55), c.y(v)), (c.x(p + 5.45), c.y(v)), 1.4, lit(0xb87634), 1.0);
                t.poser(c.x(p + 4.1).round() as i32, c.y(v).round() as i32, lit(0xebba6a), 0.9);
            }
        }
        // il remonte plein : des gouttes
        if (440.0..480.0).contains(&cycle) && se != Saison::Hiver {
            for k in 0..3 {
                let f = ((temps * 0.35 + k as f32 * 0.33).fract()) * 2.0;
                t.disque(c.x(p + 4.0 + k as f32 * 0.5), c.y(bas + f), 0.12 * c.demi, lit(0x9fdcff), 1.0 - f * 0.4, 0.0);
            }
        }
    }
}

/// Ce que la roue du moulin sait d'un pixel de son carré sans le temps : sa distance au moyeu, son angle, son
/// éclairage, le remplissage d'un godet à cet angle, son écart horizontal. La roue tourne (`tour`), pas ses pixels :
/// calculés une fois par géométrie, avec les mêmes expressions, ils rendent la roue au pixel près (Völund 5o, 27-11 :
/// atan2, hypot, cos et deux f64 par pixel et par image, 0,44 ms).
#[derive(Clone, Copy)]
struct PixelRoue {
    d: f32,
    th: f32,
    eclaire: f32,
    creux: f32,
    du: f32,
}

/// La table du carré de la roue, et la géométrie qui l'a faite.
type TableRoue = (Vec<u32>, Vec<PixelRoue>);

/// La roue du moulin telle que le GPU la refait (§15.144, étape 5) : son carré dans la cour à la résolution d'art
/// (`xa`, `ya`, `w` × `h`), sa géométrie, son tour, le côté du jour, l'hiver, et ses dix-sept couleurs à la lumière de
/// l'heure (dans l'ordre du shader `ROUE` de Völund).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoueGpu {
    pub xa: i32,
    pub ya: i32,
    pub w: i32,
    pub h: i32,
    pub cy: f32,
    pub r: f32,
    pub e: f32,
    pub pas: f32,
    pub tour: f32,
    pub dir: f32,
    pub hiver: bool,
    pub demi: f32,
    pub couleurs: [[f32; 3]; 17],
}

/// Ce que la roue laisse au GPU : sa table par pixel (distance, angle, éclairage, godet), refaite quand la géométrie
/// change (`version` avance alors), et la roue de la dernière image.
#[derive(Default)]
pub struct RoueSortie {
    pub table: Vec<[f32; 4]>,
    pub version: u64,
    pub roue: Option<RoueGpu>,
    /// le banc des shaders : la roue peinte au processeur sur un calque à part
    pub reference: bool,
    pub ref_px: Vec<u32>,
}

/// La roue du moulin et le canal de pierre de l'aqueduc : la jante, les rayons, les palettes, le moyeu ; le bief de
/// pierre moussue et son eau qui court, le filet qui tombe du bec, les débords, les éclaboussures, l'étang et les roseaux.
#[allow(clippy::too_many_arguments)]
fn moulin(t: &mut Toile, roue: &mut TableRoue, mut gpu: Option<&mut RoueSortie>, c: &Cadre, sky: &Ciel, plan: &Plan, se: Saison, temps: f32, travail: bool) {
    if let Some(g) = gpu.as_mut() {
        g.roue = None;
    }
    let Some(cx) = plan.wheel else { return };
    let cx = cx as f32 + 0.5;
    let hiver = se == Saison::Hiver;
    let (cy, r) = (cour::CY as f32 + 0.5, cour::R as f32);
    let tour = if hiver { 0.4 } else { temps * if travail { 0.22 } else { 0.09 } };
    let pas = cour::STEP as f32;
    let lit = |k: u32| sky.lit(hex(k), 0.0);
    let _z = super::profil("moulin:table");
    // la roue, pixel par pixel dans son carré
    let (xa, xb) = (c.x(cx - r - 2.3).floor().max(0.0) as i32, (c.x(cx + r + 2.3).ceil() as i32).min(t.w as i32));
    let (ya, yb) = (c.y(cy - r - 2.3).floor().max(0.0) as i32, (c.y(cy + r + 2.3).ceil() as i32).min(t.h as i32));
    let e = 1.0 / c.demi;
    let _net = |d: f32| palier((d / e + 0.5).clamp(0.0, 1.0));
    let dir_lum = sky.cote;
    let cle = vec![xa as u32, xb as u32, ya as u32, yb as u32, c.from.to_bits(), c.cw.to_bits(), c.demi.to_bits(), cx.to_bits(), cy.to_bits(), r.to_bits()];
    let largeur = (xb - xa).max(0) as usize;
    let refaite = roue.0 != cle;
    let table = {
        let t = &mut *roue;
        if t.0 != cle {
            let mut v = Vec::with_capacity(largeur * (yb - ya).max(0) as usize);
            for y in ya..yb {
                let dv = (y as f32 + 0.5) / c.demi - cy;
                for x in xa..xb {
                    let du = c.from + (x as f32 + 0.5) / c.cw - cx;
                    let d = du.hypot(dv);
                    let th = dv.atan2(du);
                    let eclaire = 0.85 + 0.25 * (-(th + PI * 0.75)).cos() * 0.5;
                    let creux = cour::fill(cour::down(th as f64)) as f32;
                    v.push(PixelRoue { d, th, eclaire, creux, du });
                }
            }
            *t = (cle, v);
        }
        std::mem::take(&mut t.1)
    };
    drop(_z);
    let _z = super::profil("moulin:couleurs");
    // les couleurs de la roue sous la lumière de l'heure, faites une fois par image et non par pixel
    let l_1e1008 = lit(0x1e1008);
    let l_a8743e = lit(0xa8743e);
    let l_b8844a = lit(0xb8844a);
    let l_3a2214 = lit(0x3a2214);
    let l_4a2c16 = lit(0x4a2c16);
    let l_4a4e5c = lit(0x4a4e5c);
    let l_4fa8e6 = lit(0x4fa8e6);
    let l_5a5e6a = lit(0x5a5e6a);
    let l_6a4228 = lit(0x6a4228);
    let l_7a4a24 = lit(0x7a4a24);
    let l_8a5a2e = lit(0x8a5a2e);
    let l_9a6a38 = lit(0x9a6a38);
    let l_9aa0b0 = lit(0x9aa0b0);
    let l_b07a40 = lit(0xb07a40);
    let l_c8ccd8 = lit(0xc8ccd8);
    let l_dff6ff = lit(0xdff6ff);
    let l_f2f6fa = lit(0xf2f6fa);
    // pour le GPU, la roue en nombres : le shader `ROUE` fait la boucle qui suit (§15.144, étape 5)
    if let Some(g) = gpu.as_mut() {
        if refaite || g.table.len() != table.len() {
            g.table = table.iter().map(|p| [p.d, p.th, p.eclaire, p.creux]).collect();
            g.version += 1;
        }
        let couleurs = [l_1e1008, l_6a4228, l_9a6a38, l_3a2214, l_9aa0b0, l_c8ccd8, l_4a4e5c, l_4a2c16, l_7a4a24, l_a8743e, l_dff6ff, l_4fa8e6, l_8a5a2e, l_b07a40, l_b8844a, l_5a5e6a, l_f2f6fa];
        g.roue = Some(RoueGpu { xa, ya, w: largeur as i32, h: (yb - ya).max(0), cy, r, e, pas, tour, dir: dir_lum.signum(), hiver, demi: c.demi, couleurs });
    }
    drop(_z);
    let _z = super::profil("moulin:roue");
    // le banc des shaders : la roue seule sur un calque à part, pour la comparer au shader
    let reference = gpu.as_ref().is_some_and(|g| g.reference);
    let mut ref_px = if reference { vec![0u32; t.w * t.h] } else { Vec::new() };
    {
        let pw = t.w;
        let px: &mut [u32] = if reference { &mut ref_px[..] } else { &mut t.px[..] };
        for y in if gpu.is_some() && !reference { yb..yb } else { ya..yb } {
            let dv = (y as f32 + 0.5) / c.demi - cy;
            for x in xa..xb {
                let p = table[(y - ya) as usize * largeur + (x - xa) as usize];
                let d = p.d;
                if d > r + 2.2 {
                    continue;
                }
                let th = p.th;
                let ang = th + tour;
                let pres = |n: f32| {
                    let s = 2.0 * PI / n;
                    let a = ang.rem_euclid(s);
                    a.min(s - a) * d
                };
                let i = y as usize * pw + x as usize;
                let fond = unpack(px[i]);
                let mut col = fond;
                // un bord cerné, mêlé à ce qui est dessous (sur un calque, composé par-dessus : `meler`)
                let mut cerne_a = None;
                let eclaire = p.eclaire;
                // une bande de bois ou de fer : son bord tourné vers le haut éclairé, l'autre dans l'ombre, d'un pixel
                let bande = |d0: f32, d1: f32, base: Rgb, clair: Rgb, sombre: Rgb| {
                    let (bas, haut) = if dv < 0.0 { (d0, d1) } else { (d1, d0) };
                    if (d - haut).abs() < e {
                        fois(clair, eclaire)
                    } else if (d - bas).abs() < e {
                        fois(sombre, eclaire)
                    } else {
                        fois(base, eclaire)
                    }
                };
                let cerne = l_1e1008;
                let (r_int, r_god, r_jan, r_fer, r_pal) = (r - 2.7, r - 1.9, r - 0.1, r + 0.6, r + 0.95);
                if d < 1.45 {
                    // le moyeu de fer et son collier de bois, six boulons, l'axe
                    col = if d > 1.45 - e {
                        cerne
                    } else if d > 1.0 {
                        bande(1.0, 1.45, l_6a4228, l_9a6a38, l_3a2214)
                    } else if d < 0.34 {
                        l_9aa0b0
                    } else if (d - 0.68).abs() < 0.2 && pres(6.0) < 0.2 {
                        l_c8ccd8
                    } else {
                        fois(l_4a4e5c, eclaire)
                    };
                } else if d < r_int {
                    // huit rais, un liseré clair du côté du jour, cernés
                    let sr = 2.0 * PI / 8.0;
                    let a8 = ang.rem_euclid(sr);
                    let q = if a8 < sr * 0.5 { a8 } else { a8 - sr } * d;
                    if q.abs() < 0.42 {
                        col = if q * dir_lum.signum() > 0.18 { fois(l_9a6a38, eclaire) } else if q * dir_lum.signum() < -0.18 { fois(l_4a2c16, eclaire) } else { fois(l_7a4a24, eclaire) };
                    } else if q.abs() < 0.42 + e {
                        cerne_a = Some(0.8);
                    }
                } else if d < r_god {
                    // l'anneau intérieur, planches jointes
                    col = if d < r_int + e { cerne } else { bande(r_int, r_god, l_7a4a24, l_a8743e, l_4a2c16) };
                    if pres(12.0) < 0.12 {
                        col = cerne;
                    }
                } else if d < r_jan {
                    // les godets, entre les deux anneaux
                    let penche = ang - (d - r_god) * 0.22;
                    let ag = penche.rem_euclid(pas) * d;
                    let creux = p.creux;
                    col = fois(l_3a2214, eclaire);
                    if !hiver && creux > 0.05 && ag > 0.4 && ag < 0.4 + creux * pas * d * 0.75 && d > r_jan - 0.4 - creux * 1.4 {
                        col = if ag > 0.4 + creux * pas * d * 0.75 - e { l_dff6ff } else { l_4fa8e6 };
                    }
                    if ag < 0.4 {
                        col = if ag < 0.4 - e { fois(l_8a5a2e, eclaire) } else { fois(l_b07a40, eclaire) };
                    }
                } else if d < r_fer {
                    // la jante extérieure, ses joints décalés d'un demi-godet ; la neige sur le haut, l'hiver
                    col = bande(r_jan, r_fer, l_8a5a2e, l_b8844a, l_4a2c16);
                    if (ang + pas * 0.5).rem_euclid(pas) * d < 0.12 {
                        col = cerne;
                    }
                } else if d < r_pal {
                    // le cercle de fer, ses rivets
                    col = if pres(16.0) < 0.2 { l_c8ccd8 } else { fois(l_5a5e6a, eclaire) };
                    if hiver && dv < -r * 0.55 {
                        col = l_f2f6fa;
                    }
                } else if pres(10.0) < 0.36 && d < r + 1.7 {
                    // le bout des cloisons, qui dépasse
                    col = if d > r + 1.7 - e { cerne } else { fois(l_6a4228, eclaire) };
                } else if pres(10.0) < 0.36 + e && d < r + 1.7 {
                    cerne_a = Some(0.7);
                }
                if let Some(a) = cerne_a {
                    px[i] = meler(px[i], cerne, a);
                } else if col != fond {
                    px[i] = pack(col);
                }
            }
        }
    }
    if let Some(g) = gpu.as_mut().filter(|_| reference) {
        g.ref_px = ref_px;
    }
    drop(_z);
    let _z = super::profil("moulin:etang");
    // le bas de la roue dans l'étang
    let surface = 27.15;
    for y in (c.y(surface) as i32).max(ya)..yb {
        for x in xa..xb {
            let p = table[(y - ya) as usize * largeur + (x - xa) as usize];
            if p.d < r + 2.2 && p.du > -8.3 {
                t.poser(x, y, lit(if hiver { 0xd8ecf6 } else { 0x4f9ccc }), if hiver { 0.9 } else { 0.62 });
            }
        }
    }
    roue.1 = table;
    drop(_z);
    let _z = super::profil("moulin:canal");
    // le canal de pierre taillée de l'aqueduc, son parapet moussu, son bec sculpté et l'eau qui court
    let (b0, b1) = (cx - 1.7, c.to + 1.0);
    t.poly(&[(c.x(b0), c.y(10.95)), (c.x(b1), c.y(10.95)), (c.x(b1), c.y(12.0)), (c.x(b0), c.y(12.0))], lit(0x746e82), 1.0);
    t.trait_((c.x(b0), c.y(11.0)), (c.x(b1), c.y(11.0)), 1.2, lit(if hiver { 0xeef2f8 } else { 0xa49eb4 }), 1.0);
    t.trait_((c.x(b0), c.y(11.95)), (c.x(b1), c.y(11.95)), 1.3, lit(0x464252), 1.0);
    // joints de blocs et mousse sur le parapet
    let mut ub = b0 + 1.4;
    let mut kb = 0i64;
    while ub < b1 {
        t.trait_((c.x(ub), c.y(11.05)), (c.x(ub), c.y(11.9)), 1.0, lit(0x4e485c), 0.85);
        if !hiver && h(kb * 19 + 3) > 0.55 {
            t.trait_((c.x(ub - 0.5), c.y(11.82)), (c.x(ub + 0.35), c.y(11.82)), 1.2, lit(0x3a6c32), 0.9);
        }
        ub += 2.2;
        kb += 1;
    }
    drop(_z);
    let _z = super::profil("moulin:eau");
    // bec gargouille de pierre à l'extrémité de l'aqueduc
    t.poly(&[(c.x(b0 - 0.65), c.y(10.85)), (c.x(b0 + 0.2), c.y(10.85)), (c.x(b0 + 0.2), c.y(11.75)), (c.x(b0 - 0.45), c.y(11.6))], lit(0x888298), 1.0);
    let (ya, yb) = (c.y(10.1) as i32, c.y(11.0) as i32);
    for y in ya..yb {
        for x in c.x(b0 - 0.4) as i32..(c.x(b1) as i32).min(t.w as i32) {
            let u = c.from + (x as f32 + 0.5) / c.cw;
            let teinte = if hiver {
                lit(0xbfe0f0)
            } else if h(((u + temps * 0.6) * 1.5) as i64 * 5 + (y - ya) as i64 / 3) > 0.78 {
                lit(0xdff6ff)
            } else {
                lit(0x6cc4f4)
            };
            t.poser(x, y, teinte, 1.0);
        }
    }
    if hiver {
        // des glaçons sous l'aqueduc
        for k in 0..((b1 - b0) as i64) {
            if k % 2 == 0 {
                let u = b0 + 0.4 + k as f32;
                t.poly(&[(c.x(u - 0.2), c.y(12.0)), (c.x(u + 0.2), c.y(12.0)), (c.x(u), c.y(12.8 + h(k) * 0.6))], lit(0xcfe8f6), 1.0);
            }
        }
    } else {
        // le filet qui tombe du bec dans le godet qui passe dessous
        chute(t, c, sky, cx - 2.2, 10.6, 13.4, 1.1, temps, 1.0);
        // ce que lâchent les godets qui débordent, tout droit vers l'étang
        for k in 0..10 {
            let a = k as f32 * pas - tour;
            let th = a.sin().atan2(a.cos());
            let q = cour::down(th as f64) as f32;
            let f = smooth(1.3, 1.6, q) * (1.0 - smooth(2.1, 2.4, q));
            if f > 0.05 {
                let (u, v) = (cx + (r + 1.6) * th.cos(), cy + (r + 1.6) * th.sin());
                chute(t, c, sky, u - 0.4, v, surface, 0.8, temps + k as f32 * 3.0, 0.95 * f);
                for j in 0..3 {
                    let g = ((temps * 0.3 + j as f32 * 0.37 + k as f32 * 0.11).fract()) as f32;
                    let saut = 4.0 * g * (1.0 - g) * 1.3;
                    let du = (j as f32 - 1.0) * 0.6 * g * 2.0;
                    t.disque(c.x(u + du), c.y(surface - saut), 0.16 * c.demi, lit(0xeef8ff), f * (1.0 - g), 0.2);
                }
            }
        }
        // l'étang qui ondule, le ruisseau qui file vers nous
        for k in 0..14i64 {
            let ruisseau = k >= 8;
            let (u, v) = if ruisseau {
                let f = ((temps * 0.012 + h(k * 5)).fract()) as f32;
                (cx - 9.0 - f * 6.0 + (h(k * 3) - 0.5) * 2.0, 29.2 + f * 3.0)
            } else {
                (cx - 7.5 + h(k * 7) * (c.to - cx + 7.0), 27.5 + h(k * 11) * 1.3)
            };
            let l = 0.6 + h(k * 13) * 0.8;
            let eclat = 0.5 + 0.5 * (temps * 0.2 + k as f32 * 1.7).sin();
            if eclat > 0.3 {
                t.trait_((c.x(u - l), c.y(v)), (c.x(u + l), c.y(v)), 1.0, lit(0xdff6ff), 1.0);
            }
        }
    }
    drop(_z);
    let _z = super::profil("moulin:roseaux");
    // les roseaux, qui plient au vent ; leurs têtes brunes
    for (rx, haut) in [(-11.0f32, 4.0f32), (-13.0, 3.0), (-7.0, 2.2), (-12.2, 2.6), (-6.2, 1.6)] {
        let base = if rx > -8.0 { SOL + 0.9 } else { SOL };
        let plie = if sky.orage { (temps / 2.0 + rx).sin() } else { (temps / 6.0 + rx).sin() * 0.5 };
        let (u0, v0) = (cx + rx, base);
        let (u1, v1) = (u0 + plie * 0.6, base - haut);
        let tige = if hiver { lit(0xb8a57c) } else { lit(0x3e6a2a) };
        t.trait_((c.x(u0), c.y(v0)), (c.x((u0 + u1) * 0.5 + plie * 0.1), c.y((v0 + v1) * 0.5)), 2.0, tige, 1.0);
        t.trait_((c.x((u0 + u1) * 0.5 + plie * 0.1), c.y((v0 + v1) * 0.5)), (c.x(u1), c.y(v1)), 1.6, tige, 1.0);
        if haut >= 2.5 {
            t.trait_((c.x(u1), c.y(v1 + 0.2)), (c.x(u1 + plie * 0.15), c.y(v1 - 0.8)), 0.4 * c.cw, if hiver { lit(0xeef2f8) } else { lit(0x6a4022) }, 1.0);
        }
    }
}

/// Un filet d'eau qui tombe de `v0` à `v1` en `u`, `large` de large : des traînées d'écume qui descendent.
#[allow(clippy::too_many_arguments)]
fn chute(t: &mut Toile, c: &Cadre, sky: &Ciel, u: f32, v0: f32, v1: f32, large: f32, temps: f32, a: f32) {
    if v1 <= v0 {
        return;
    }
    let (xa, xb) = (c.x(u) as i32, c.x(u + large).ceil() as i32);
    for y in c.y(v0) as i32..c.y(v1) as i32 {
        let v = (y as f32 + 0.5) / c.demi;
        for x in xa..xb {
            let k = h((x - xa) as i64 * 3 + ((v * 1.5 - temps * 0.9) as i64) * 7);
            if k < 0.15 && x != xa {
                continue;
            }
            let teinte = if k > 0.6 { hex(0xf8fdff) } else if k > 0.3 { hex(0x8fd0f4) } else { hex(0x4f9ccc) };
            t.poser(x, y, sky.lit(teinte, 0.0), a);
        }
    }
}

/// Runes nocturnes du menhir et bonhomme de neige à chapeau de sorcier l'hiver.
fn meteo_et_menhir(t: &mut Toile, c: &Cadre, sky: &Ciel, se: Saison, temps: f32) {
    let room = c.to - c.from;
    let lit = |k: u32| sky.lit(hex(k), 0.0);

    // 1. Lueur runique pâle sur le menhir au crépuscule ou la nuit
    if room >= 20.0 && (sky.nuit || sky.soir) {
        let um = c.from + 15.2;
        let respire = 0.55 + 0.45 * (temps * 0.09).sin();
        t.disque(c.x(um), c.y(SOL - 2.0), 2.3 * c.demi, hex(0x48c8f8), 0.14 * respire, 1.0);
        for k in 0..4 {
            let rv = SOL - 3.4 + k as f32 * 0.95;
            let onde = 0.65 + 0.35 * (temps * 0.15 + k as f32 * 0.9).sin();
            let c_rune = mix(hex(0x64dcff), hex(0xdafaff), onde);
            t.trait_((c.x(um - 0.05), c.y(rv)), (c.x(um - 0.05), c.y(rv + 0.65)), 1.15, c_rune, 0.92 * respire);
            let br = if k % 2 == 0 { 0.35 } else { -0.35 };
            t.trait_((c.x(um - 0.05), c.y(rv + 0.2)), (c.x(um - 0.05 + br), c.y(rv + 0.5)), 1.0, c_rune, 0.88 * respire);
        }
    }

    // 3. Bonhomme de neige coiffé d'un chapeau pointu de sorcier étoilé, l'hiver
    if se == Saison::Hiver && room >= 21.0 {
        let us = c.from + 18.6;
        let vs = SOL + 1.55;
        let neige_o = lit(0xc8d6ea);
        let neige_c = lit(0xf6f9fe);
        // ombre au sol
        t.poly(&[(c.x(us - 1.5), c.y(vs + 0.3)), (c.x(us + 1.6), c.y(vs + 0.3)), (c.x(us + 1.3), c.y(vs + 0.7)), (c.x(us - 1.2), c.y(vs + 0.7))], lit(0x98a8c4), 0.55);
        // trois boules de neige modelées (ombre + lumière)
        for &(dv, r_b) in &[(-0.45f32, 1.08f32), (-2.05, 0.82), (-3.35, 0.62)] {
            t.disque(c.x(us), c.y(vs + dv), r_b * c.demi, neige_o, 1.0, 0.0);
            t.disque(c.x(us - 0.14), c.y(vs + dv - 0.12), r_b * 0.82 * c.demi, neige_c, 1.0, 0.0);
        }
        // bras en rameaux noueux + petit bâton magique
        t.trait_((c.x(us - 0.75), c.y(vs - 2.1)), (c.x(us - 1.65), c.y(vs - 2.75)), 1.2, lit(0x5a3a20), 1.0);
        t.trait_((c.x(us + 0.75), c.y(vs - 2.1)), (c.x(us + 1.65), c.y(vs - 2.85)), 1.2, lit(0x5a3a20), 1.0);
        t.poser(c.x(us + 1.72).round() as i32, c.y(vs - 2.95).round() as i32, hex(0x8ee8ff), 0.95);
        // écharpe cramoisie et or (façon Poudlard)
        t.trait_((c.x(us - 0.68), c.y(vs - 2.72)), (c.x(us + 0.68), c.y(vs - 2.72)), 1.7, lit(0xa82228), 1.0);
        t.poser(c.x(us - 0.2).round() as i32, c.y(vs - 2.72).round() as i32, lit(0xebba44), 1.0);
        t.trait_((c.x(us + 0.35), c.y(vs - 2.7)), (c.x(us + 0.52), c.y(vs - 1.75)), 1.5, lit(0xa82228), 1.0);
        // yeux de charbon et nez carotte
        t.poser(c.x(us - 0.22).round() as i32, c.y(vs - 3.45).round() as i32, lit(0x1e1e28), 1.0);
        t.poser(c.x(us + 0.18).round() as i32, c.y(vs - 3.45).round() as i32, lit(0x1e1e28), 1.0);
        t.trait_((c.x(us + 0.02), c.y(vs - 3.25)), (c.x(us + 0.55), c.y(vs - 3.2)), 1.2, lit(0xe87420), 1.0);
        // chapeau pointu bleu nuit étoilé à ruban d'or
        t.trait_((c.x(us - 1.05), c.y(vs - 3.85)), (c.x(us + 1.05), c.y(vs - 3.85)), 1.6, lit(0x222c64), 1.0);
        t.poly(
            &[(c.x(us - 0.68), c.y(vs - 3.85)), (c.x(us + 0.68), c.y(vs - 3.85)), (c.x(us + 0.22), c.y(vs - 5.55)), (c.x(us - 0.05), c.y(vs - 5.35))],
            lit(0x29387a),
            1.0,
        );
        t.trait_((c.x(us - 0.62), c.y(vs - 3.98)), (c.x(us + 0.62), c.y(vs - 3.98)), 1.1, lit(0xe8be48), 1.0);
        t.poser(c.x(us + 0.05).round() as i32, c.y(vs - 4.65).round() as i32, hex(0xffe478), 0.95);
    }
}

/// Grande table de banquet médiéval-fantastique dans la cour (`w.banquet`) : chêne massif, chemin de table cramoisi et or,
/// candélabres dorés à trois branches, coupes d'or, plats de rôtis et fumets chauds.
fn banquet(t: &mut Toile, c: &Cadre, sky: &Ciel, temps: f32) {
    let room = c.to - c.from;
    if room < 14.0 {
        return;
    }
    let u0 = c.from + 5.8;
    let u1 = (c.from + 20.6).min(c.to - 1.5);
    if u1 <= u0 + 5.0 {
        return;
    }
    let vt = SOL + 0.55;
    let lit = |k: u32| sky.lit(hex(k), 0.0);

    // halo chaleureux des candélabres sur la table et l'herbe le soir / la nuit
    let c1 = u0 + (u1 - u0) * 0.26;
    let c2 = u0 + (u1 - u0) * 0.74;
    if sky.nuit || sky.soir {
        for &uc in &[c1, c2] {
            let p = 0.88 + 0.12 * (temps * 0.4 + uc).sin();
            t.disque(c.x(uc), c.y(vt - 1.8), 3.4 * c.demi, hex(0xff9e32), 0.22 * p, 1.0);
        }
    }

    // ombre sous la table et tréteaux de chêne sculpté
    t.poly(&[(c.x(u0 - 0.4), c.y(vt + 1.95)), (c.x(u1 + 0.4), c.y(vt + 1.95)), (c.x(u1 + 0.2), c.y(vt + 2.45)), (c.x(u0 - 0.2), c.y(vt + 2.45))], lit(0x1e2418), 0.55);
    for &ul in &[u0 + 1.2, (u0 + u1) * 0.5, u1 - 1.2] {
        t.poly(&[(c.x(ul - 0.45), c.y(vt + 0.4)), (c.x(ul + 0.45), c.y(vt + 0.4)), (c.x(ul + 0.55), c.y(vt + 2.2)), (c.x(ul - 0.55), c.y(vt + 2.2))], lit(0x422614), 1.0);
    }
    t.trait_((c.x(u0 + 1.2), c.y(vt + 1.35)), (c.x(u1 - 1.2), c.y(vt + 1.35)), 1.4, lit(0x361e0e), 1.0);

    // plateau de chêne épais
    t.poly(&[(c.x(u0), c.y(vt - 0.45)), (c.x(u1), c.y(vt - 0.45)), (c.x(u1 + 0.25), c.y(vt + 0.55)), (c.x(u0 - 0.25), c.y(vt + 0.55))], lit(0x7c4c28), 1.0);
    t.trait_((c.x(u0), c.y(vt - 0.45)), (c.x(u1), c.y(vt - 0.45)), 1.2, lit(0xa46c3c), 0.9);
    t.trait_((c.x(u0 - 0.25), c.y(vt + 0.55)), (c.x(u1 + 0.25), c.y(vt + 0.55)), 1.3, lit(0x4a2a14), 1.0);

    // chemin de table cramoisi brodé d'or et fanions pendants
    t.trait_((c.x(u0 + 0.4), c.y(vt + 0.05)), (c.x(u1 - 0.4), c.y(vt + 0.05)), 1.8, lit(0x9e222a), 1.0);
    for &uf in &[u0 + 2.8, u1 - 2.8] {
        t.poly(&[(c.x(uf - 0.75), c.y(vt + 0.15)), (c.x(uf + 0.75), c.y(vt + 0.15)), (c.x(uf + 0.65), c.y(vt + 1.45)), (c.x(uf), c.y(vt + 1.85)), (c.x(uf - 0.65), c.y(vt + 1.45))], lit(0x9e222a), 1.0);
        t.trait_((c.x(uf - 0.65), c.y(vt + 1.42)), (c.x(uf), c.y(vt + 1.82)), 1.0, lit(0xe6ba4c), 1.0);
        t.trait_((c.x(uf), c.y(vt + 1.82)), (c.x(uf + 0.65), c.y(vt + 1.42)), 1.0, lit(0xe6ba4c), 1.0);
    }

    // plats d'argent garnis de rôtis dorés, miches, fruits et coupes d'or
    let um = (u0 + u1) * 0.5;
    for &(up, r_roti) in &[(um - 2.1, true), (um + 2.1, false)] {
        if up > u0 + 1.2 && up < u1 - 1.2 {
            t.trait_((c.x(up - 1.15), c.y(vt - 0.35)), (c.x(up + 1.15), c.y(vt - 0.35)), 1.4, lit(0xc4cad8), 1.0);
            if r_roti {
                t.poly(&[(c.x(up - 0.85), c.y(vt - 0.4)), (c.x(up - 0.35), c.y(vt - 1.25)), (c.x(up + 0.55), c.y(vt - 1.2)), (c.x(up + 0.9), c.y(vt - 0.4))], lit(0xc67428), 1.0);
                t.poser(c.x(up - 0.15).round() as i32, c.y(vt - 1.05).round() as i32, lit(0xeda44c), 1.0);
                // fumet chaud qui s'élève
                let fv = (temps * 0.05).fract();
                let su = up + (temps * 0.12).sin() * 0.3;
                t.trait_((c.x(su), c.y(vt - 1.4 - fv * 1.4)), (c.x(su + 0.2), c.y(vt - 1.9 - fv * 1.4)), 1.0, hex(0xeef2fa), (1.0 - fv) * 0.55);
            } else {
                // corbeille de fruits et tourte dorée
                t.disque(c.x(up - 0.3), c.y(vt - 0.78), 0.42 * c.demi, lit(0xd89638), 1.0, 0.0);
                t.disque(c.x(up + 0.42), c.y(vt - 0.72), 0.32 * c.demi, lit(0xc42830), 1.0, 0.0);
                t.disque(c.x(up + 0.1), c.y(vt - 0.68), 0.28 * c.demi, lit(0x6e3888), 1.0, 0.0);
            }
        }
    }
    // coupes d'or ciselé
    for &ug in &[u0 + 1.6, um - 0.3, u1 - 1.6] {
        if ug > u0 + 0.8 && ug < u1 - 0.8 {
            t.trait_((c.x(ug), c.y(vt - 0.35)), (c.x(ug), c.y(vt - 0.95)), 1.2, lit(0xe4b442), 1.0);
            t.trait_((c.x(ug - 0.28), c.y(vt - 0.98)), (c.x(ug + 0.28), c.y(vt - 0.98)), 1.4, lit(0xf6d468), 1.0);
        }
    }

    // deux candélabres d'or à trois branches et flammes vives
    for (idx, &uc) in [c1, c2].iter().enumerate() {
        let or_c = lit(0xdca83a);
        t.trait_((c.x(uc - 0.35), c.y(vt - 0.35)), (c.x(uc + 0.35), c.y(vt - 0.35)), 1.2, or_c, 1.0);
        t.trait_((c.x(uc), c.y(vt - 0.35)), (c.x(uc), c.y(vt - 1.85)), 1.3, or_c, 1.0);
        t.trait_((c.x(uc - 0.65), c.y(vt - 1.35)), (c.x(uc + 0.65), c.y(vt - 1.35)), 1.1, or_c, 1.0);
        for (b, du) in [(-0.65f32, 0.2f32), (0.0, 0.0), (0.65, 0.2)].iter().copied() {
            let vb = vt - 1.85 + du;
            t.trait_((c.x(uc + b), c.y(vb)), (c.x(uc + b), c.y(vb - 0.45)), 1.2, hex(0xf6f0dc), 1.0);
            let vacille = ((temps * 0.45 + idx as f32 * 1.7 + b * 3.0).sin()) * 0.12;
            t.poser(c.x(uc + b + vacille).round() as i32, c.y(vb - 0.68).round() as i32, hex(0xff9e2c), 1.0);
            t.poser(c.x(uc + b).round() as i32, c.y(vb - 0.56).round() as i32, hex(0xfff4a8), 1.0);
        }
    }
}

/// L'avant-toit d'ardoises moussues de la porte : gargouille gothique sculptée au bout (crachant l'eau dans l'orage),
/// enseigne d'enclume en fer forgé qui oscille sous la poutre et lanterne chaude de porche.
fn avant_toit(t: &mut Toile, c: &Cadre, sky: &Ciel, se: Saison, temps: f32) {
    let fin = c.from + 13.0;
    let hiver = se == Saison::Hiver;
    let lit = |k: u32| sky.lit(hex(k), 0.0);
    let (xa, xb) = (0, (c.x(fin + 0.6).ceil() as i32).min(t.w as i32));
    let yb = (c.y(8.5).ceil() as i32).min(t.h as i32);
    let _z = super::profil("toit:ardoises");
    // les ardoises ne bougent pas et se posent opaques : leurs pixels gardés par cadre, saison et palette du ciel,
    // reposés tels quels (CHANTIER_DIORAMA_GPU.md, étape 3)
    let palette: Vec<u32> = [0x282432, 0xf6f9fc, 0xdfe6f0, 0x3d6e34, 0x666074, 0x565064, 0x746e84, 0x9892aa, 0x6a4228, 0x5a3a1e, 0x3a2418].iter().map(|&k| pack(lit(k))).collect();
    let cle = (t.w, t.h, c.cw.to_bits(), c.demi.to_bits(), c.from.to_bits(), hiver, palette);
    thread_local! {
        static ARDOISES: std::cell::RefCell<Option<(CleArdoises, Vec<(u32, u32)>)>> = const { std::cell::RefCell::new(None) };
    }
    let garde = ARDOISES.with(|a| {
        let a = a.borrow();
        let (_, px) = a.as_ref().filter(|(k, _)| *k == cle)?;
        marquer(t.px, xa, 0, xb, yb);
        for &(i, p) in px {
            t.px[i as usize] = p;
        }
        Some(())
    });
    if garde.is_none() {
        let mut px = Vec::new();
        ardoises(t, c, sky, se, &mut px, xa, xb, yb, fin);
        ARDOISES.with(|a| *a.borrow_mut() = Some((cle, px)));
    }
    drop(_z);
    let _z = super::profil("toit:formes");
    // la jambe de force, du poteau à la poutre, et ses ferrures
    let (p0, p1) = ((c.x(c.from + 0.9), c.y(8.2)), (c.x(c.from + 6.0), c.y(4.9)));

    avant_toit_formes(t, c, sky, se, temps, p0, p1, fin);
}

/// La clé des ardoises gardées : la toile, le cadre, l'hiver, la palette éclairée.
type CleArdoises = (usize, usize, u32, u32, u32, bool, Vec<u32>);

/// Les rangs d'ardoises de l'avant-toit, opaques, posés sur `t` et notés dans `px` (indice, pixel).
#[allow(clippy::too_many_arguments)]
fn ardoises(t: &mut Toile, c: &Cadre, sky: &Ciel, se: Saison, px: &mut Vec<(u32, u32)>, xa: i32, xb: i32, yb: i32, fin: f32) {
    let hiver = se == Saison::Hiver;
    let lit = |k: u32| sky.lit(hex(k), 0.0);
    for y in 0..yb {
        let v = (y as f32 + 0.5) / c.demi;
        for x in xa..xb {
            let u = c.from + (x as f32 + 0.5) / c.cw;
            let haut = (u - c.from) / 3.0;
            let n = v - haut;
            if !(0.0..3.0).contains(&n) || u > fin + 0.3 - n * 0.1 {
                continue;
            }
            let col = if n < 2.1 {
                // rangs d'ardoises en écailles légèrement arrondies, ponctuées de mousse hors hiver
                let rang = (n / 0.7).floor();
                let long = (u - c.from + rang * 0.7) / 1.4;
                let (fu, fn_) = (long.fract(), (n / 0.7).fract());
                let ardoise = long.floor() as i64 * 7 + rang as i64 * 3;
                let ecaille = fn_ + (fu - 0.5).powi(2) * 0.35;
                if fu < 0.09 || ecaille > 0.86 {
                    lit(0x282432)
                } else if hiver && rang == 0.0 {
                    lit(if fn_ < 0.4 { 0xf6f9fc } else { 0xdfe6f0 })
                } else if !hiver && fn_ > 0.64 && h(ardoise * 13 + 5) > 0.66 {
                    lit(0x3d6e34)
                } else {
                    let base = [0x666074, 0x565064, 0x746e84][(h(ardoise) * 3.0) as usize % 3];
                    if fn_ < 0.22 {
                        lit(0x9892aa)
                    } else {
                        lit(base)
                    }
                }
            } else if u > fin - 0.5 {
                lit(0x6a4228)
            } else if n < 2.3 {
                lit(0x5a3a1e)
            } else {
                lit(0x3a2418)
            };
            t.poser(x, y, col, 1.0);
            if x >= 0 && y >= 0 && (x as usize) < t.w && (y as usize) < t.h {
                let i = y as usize * t.w + x as usize;
                px.push((i as u32, t.px[i]));
            }
        }
    }
}

/// Ce qui se pose sur les ardoises : la jambe de force, la gargouille, l'enseigne, la lanterne, les glaçons.
#[allow(clippy::too_many_arguments)]
fn avant_toit_formes(t: &mut Toile, c: &Cadre, sky: &Ciel, se: Saison, temps: f32, p0: (f32, f32), p1: (f32, f32), fin: f32) {
    let hiver = se == Saison::Hiver;
    let lit = |k: u32| sky.lit(hex(k), 0.0);
    t.trait_(p0, p1, 0.55 * c.cw, lit(0x3a2418), 1.0);
    t.trait_((p0.0, p0.1 - 1.0), (p1.0, p1.1 - 1.0), 1.0, lit(0x6a4228), 1.0);

    // gargouille gothique en pierre sculptée à la pointe de l'avant-toit
    let vg = (fin - c.from) / 3.0 + 1.35;
    t.poly(
        &[
            (c.x(fin - 0.35), c.y(vg - 0.55)),
            (c.x(fin + 1.15), c.y(vg - 0.35)),
            (c.x(fin + 1.65), c.y(vg + 0.05)),
            (c.x(fin + 0.85), c.y(vg + 0.42)),
            (c.x(fin - 0.35), c.y(vg + 0.55)),
        ],
        lit(0x706a7e),
        1.0,
    );
    // corne, aile repliée et relief clair sur le museau de la gargouille
    t.poly(&[(c.x(fin + 0.15), c.y(vg - 0.45)), (c.x(fin + 0.65), c.y(vg - 1.05)), (c.x(fin + 0.85), c.y(vg - 0.38))], lit(0x8e889e), 1.0);
    t.trait_((c.x(fin - 0.1), c.y(vg - 0.35)), (c.x(fin + 1.35), c.y(vg - 0.18)), 1.1, lit(0x9e98b0), 0.9);
    t.poser(c.x(fin + 1.1).round() as i32, c.y(vg - 0.18).round() as i32, lit(0x262230), 1.0);

    // potence en fer forgé et enseigne d'enclume oscillant sous l'avant-toit
    let ue = c.from + 8.3;
    let ve = (ue - c.from) / 3.0 + 2.85;
    let fer = lit(0x242632);
    let osc = (temps / (if sky.orage { 2.8 } else { 8.5 })).sin() * (if sky.orage { 0.42 } else { 0.14 });
    t.trait_((c.x(ue - 0.9), c.y(ve)), (c.x(ue + 0.9), c.y(ve)), 1.2, fer, 1.0);
    let ue_bas = ue + osc;
    let ve_bas = ve + 1.35;
    t.trait_((c.x(ue - 0.55), c.y(ve)), (c.x(ue_bas - 0.55), c.y(ve_bas)), 1.0, fer, 0.95);
    t.trait_((c.x(ue + 0.55), c.y(ve)), (c.x(ue_bas + 0.55), c.y(ve_bas)), 1.0, fer, 0.95);
    // silhouette d'enclume dorée/bronzée sur écusson sombre
    t.poly(
        &[
            (c.x(ue_bas - 0.95), c.y(ve_bas)),
            (c.x(ue_bas + 0.95), c.y(ve_bas)),
            (c.x(ue_bas + 0.85), c.y(ve_bas + 1.35)),
            (c.x(ue_bas), c.y(ve_bas + 1.75)),
            (c.x(ue_bas - 0.85), c.y(ve_bas + 1.35)),
        ],
        lit(0x2c2230),
        1.0,
    );
    t.trait_((c.x(ue_bas - 0.65), c.y(ve_bas + 0.55)), (c.x(ue_bas + 0.72), c.y(ve_bas + 0.55)), 1.4, lit(0xd4a442), 1.0);
    t.trait_((c.x(ue_bas - 0.42), c.y(ve_bas + 1.1)), (c.x(ue_bas + 0.42), c.y(ve_bas + 1.1)), 1.3, lit(0xb8862e), 1.0);
    t.poser(c.x(ue_bas).round() as i32, c.y(ve_bas + 0.82).round() as i32, lit(0xd4a442), 1.0);

    // lanterne chaude de porche près du poteau
    let (ul, vl) = (c.from + 2.35, 5.15);
    let allume = sky.nuit || sky.soir || sky.orage;
    if allume {
        let p = 0.9 + 0.1 * (temps * 0.35).sin();
        t.disque(c.x(ul), c.y(vl + 0.55), 2.8 * c.demi, hex(0xff9e30), 0.25 * p, 1.0);
    }
    t.trait_((c.x(ul), c.y(vl - 0.7)), (c.x(ul), c.y(vl)), 1.1, fer, 1.0);
    t.poly(&[(c.x(ul - 0.48), c.y(vl + 0.2)), (c.x(ul + 0.48), c.y(vl + 0.2)), (c.x(ul), c.y(vl - 0.2))], fer, 1.0);
    t.poly(
        &[(c.x(ul - 0.34), c.y(vl + 0.2)), (c.x(ul + 0.34), c.y(vl + 0.2)), (c.x(ul + 0.26), c.y(vl + 1.05)), (c.x(ul - 0.26), c.y(vl + 1.05))],
        if allume { hex(0xffe88a) } else { lit(0x9ab0c4) },
        if allume { 0.98 } else { 0.75 },
    );
    t.trait_((c.x(ul - 0.36), c.y(vl + 1.08)), (c.x(ul + 0.36), c.y(vl + 1.08)), 1.3, fer, 1.0);

    if hiver {
        for k in 0..6 {
            let u = c.from + 1.2 + k as f32 * 2.0 + h(k) * 0.6;
            let v = (u - c.from) / 3.0 + 3.0;
            let l = 0.5 + h(k * 3 + 1) * 0.9;
            t.poly(&[(c.x(u - 0.25), c.y(v)), (c.x(u + 0.25), c.y(v)), (c.x(u), c.y(v + l))], lit(0xcfe8f6), 1.0);
        }
    }
}

/// Le téléphérique (ENRICHIR_20261201.md, 8 ; planche_enrichir_tour3.html, `dessinDehors`) : son câble part du bout de
/// la poutre de l'avant-toit, sous la gargouille, et rejoint la tour ouest du château en pendant un peu. Le départ, le
/// point qui tire la courbe vers le bas, l'arrivée, en pixels d'art ; rien sans château, ou s'il n'est pas assez à
/// droite de l'avant-toit.
fn telepherique(c: &Cadre) -> Option<[(f32, f32); 3]> {
    let (uc, vc) = place_chateau(c)?;
    let fin = c.from + 13.0;
    let a = (c.x(fin + 0.2), c.y((fin - c.from) / 3.0 + 2.3));
    let b = (c.x(uc - 3.5), c.y(vc - 1.9));
    let dx = b.0 - a.0;
    if dx < 6.0 * c.cw {
        return None;
    }
    Some([a, (a.0 + 0.59 * dx, a.1 + 0.59 * (b.1 - a.1) + 0.12 * dx), b])
}

/// Le point de la courbe du câble à `s` (0 à l'avant-toit, 1 au château).
fn bezier(p: &[(f32, f32); 3], s: f32) -> (f32, f32) {
    let (q, m, v) = ((1.0 - s) * (1.0 - s), 2.0 * (1.0 - s) * s, s * s);
    (q * p[0].0 + m * p[1].0 + v * p[2].0, q * p[0].1 + m * p[1].1 + v * p[2].1)
}

/// La cabine de laiton, suspendue par sa tige, ses deux vitres et sa porte ; l'enveloppe qu'elle descend.
const CABINE: [&str; 7] = ["...k...", "...k...", "YYYYYYY", "yccbccy", "yccbccy", "ddddddd", ".d...d."];
/// La ficelle de l'enveloppe.
const FICELLE: u32 = 0x8a7a5e;
const ENVELOPPE: [&str; 4] = ["lpppppl", "plppplp", "pplplpp", "ppplppp"];
/// Le trajet en secondes : la descente vers l'avant-toit, l'attente qu'on prenne l'enveloppe, la remontée.
const DESCENTE: f32 = 7.0;
const ATTENTE: f32 = 5.0;

/// Où en est la cabine sur le câble (0 à l'avant-toit, 1 au château) et si elle porte l'enveloppe, `e` secondes après
/// son départ : elle descend, attend, puis remonte à vide.
fn trajet(e: Option<f32>) -> (f32, bool) {
    let lisse = |x: f32| x * x * (3.0 - 2.0 * x);
    match e {
        Some(e) if e < DESCENTE => (1.0 - lisse(e / DESCENTE), true),
        Some(e) if e < DESCENTE + ATTENTE => (0.0, true),
        Some(e) if e < 2.0 * DESCENTE + ATTENTE => (lisse((e - DESCENTE - ATTENTE) / DESCENTE), false),
        _ => (1.0, false),
    }
}

/// Peint la cabine où le trajet l'a menée ; rend sa place et ce qui pend dessous (rien, ou l'enveloppe et son
/// balancement), et sa boîte.
fn cabine(t: &mut Toile, c: &Cadre, sky: &Ciel, w: &Monde) -> Option<((i32, i32, i32), (i32, i32, i32, i32))> {
    let p = telepherique(c)?;
    let e = w.cable.map(|a| a as f32 * super::TIC);
    let (s, enveloppe) = trajet(e);
    let (fx, fy) = bezier(&p, s);
    let (cx, cy) = (fx.round() as i32, fy.round() as i32);
    let lit = |k: u32| sky.lit(hex(k), 0.0);
    // le chariot sur le câble (relecture du designer, 21 h 40) : 3 × 2 d'acier sombre, ses deux galets clairs, penché
    // comme le câble ; la cabine reste droite sous lui, pendue à sa tige
    let pente = {
        let (a, b) = (bezier(&p, (s - 0.02).max(0.0)), bezier(&p, (s + 0.02).min(1.0)));
        if b.0 > a.0 { (b.1 - a.1) / (b.0 - a.0) } else { 0.0 }
    };
    for i in -1..=1 {
        let dy = (pente * i as f32).round() as i32;
        t.poser(cx + i, cy - 1 + dy, if i == 0 { lit(0x3a3f46) } else { lit(0x8a929c) }, 1.0);
        t.poser(cx + i, cy + dy, lit(0x3a3f46), 1.0);
    }
    let (x, y) = (cx - 3, cy + 1);
    // les vitres s'allument le soir et la nuit, comme les fenêtres du château
    let vitre = if sky.nuit || sky.soir { hex(0xffd468) } else { lit(0x8fe9ff) };
    lettres(t, x, y, &CABINE, false, &|l| match l {
        b'k' => Some(lit(0x2a2d33)),
        b'Y' => Some(lit(0xe2b45e)),
        b'y' => Some(lit(0xc8963e)),
        b'd' => Some(lit(0x8a5a22)),
        b'b' => Some(lit(0x5a3416)),
        b'c' => Some(vitre),
        _ => None,
    });
    // l'enveloppe pend à sa ficelle sous le plancher ; elle part en retard d'un pixel au départ et file d'un pixel à
    // l'arrêt, une fois chacun
    let balance = match e {
        Some(e) if (0.1..0.5).contains(&e) => 1,
        Some(e) if (DESCENTE..DESCENTE + 0.4).contains(&e) => -1,
        _ => 0,
    };
    if enveloppe {
        t.poser(cx, y + 7, lit(FICELLE), 1.0);
        t.poser(cx + balance, y + 8, lit(FICELLE), 1.0);
        lettres(t, x + balance, y + 9, &ENVELOPPE, false, &|l| match l {
            b'p' => Some(lit(0xf3efe6)),
            b'l' => Some(lit(FICELLE)),
            _ => None,
        });
    }
    let pend = if enveloppe { balance } else { -2 };
    Some(((cx, cy, pend), (x - 2, cy - 3, x + 9, y + 13)))
}

/// La place du rat rod (ENRICHIR_20261201.md, 9 ; planche_enrichir.html, `voiture`) : garé à droite du bonhomme de
/// neige, ses roues au sol de la cour. Son coin à gauche, au sol, en pixels d'art ; rien si le puits, l'arbre ou la roue
/// lui prennent la place.
fn place_rat_rod(c: &Cadre, plan: &Plan) -> Option<(i32, i32)> {
    let x0 = c.x(c.from + 21.0).round() as i32;
    let libre = |u: f32| c.x(u) > (x0 + RAT_ROD_L + 4) as f32;
    let place = libre(c.to - 1.0)
        && plan.well.is_none_or(|p| libre(p as f32 - 2.5))
        && libre(plan.tree.0 as f32 - 1.5)
        && plan.wheel.is_none_or(|r| libre(r as f32 - 10.0));
    place.then(|| (x0, c.y(SOL + 1.2).round() as i32))
}

/// La largeur du rat rod, en pixels d'art.
const RAT_ROD_L: i32 = 46;
/// Le chat du toit, en marche et endormi (planche_enrichir.html, `CHAT_MARCHE`, `CHAT_DORT`).
const CHAT_MARCHE: [&str; 4] = ["k.k.....", "kek....k", "kkkkkkkk", "k.k..k.k"];
const CHAT_MARCHE_2: [&str; 4] = ["k.k.....", "kek....k", "kkkkkkkk", ".k.kk.k."];
const CHAT_DORT: [&str; 4] = ["k.k.....", "kgkk....", "kkkkkkkk", "kkkkkkkk"];
const CHAT_DORT_2: [&str; 4] = ["k.k.....", "kgkk....", "kkkkkkk.", "kkkkkkkk"];
/// Au repos, la neige du toit gagne une rangée toutes les 4 minutes, le givre couvre le pare-brise en 10 ; le chat
/// s'en va quand la neige monte à 2,4 rangées.
const NEIGE_S: f32 = 240.0;
const GIVRE_S: f32 = 600.0;

/// Une nappe de fumée : douce, transparente, qui s'élargit et s'éloigne du pot (pas de petit rond opaque).
#[allow(clippy::too_many_arguments)]
fn nappe(t: &mut Toile, pot: (f32, f32), age: f32, vie: f32, v: (f32, f32), r: (f32, f32), col: Rgb, a: f32) {
    if !(0.0..vie).contains(&age) {
        return;
    }
    let k = age / vie;
    let a = a * if k < 0.15 { k / 0.15 } else { 1.0 - (k - 0.15) / 0.85 };
    // freinée par l'air : elle part vite et ralentit
    let d = 1.0 - (-1.2 * age).exp();
    let (x, y) = (pot.0 + v.0 * d + (age * 2.1).sin() * 0.6, pot.1 + v.1 * d);
    t.disque(x, y, r.0 + r.1 * age, col, a, 0.7);
}

/// Le rat rod qui vit (ENRICHIR_20261201.md, 9) : il tourne au ralenti quand la session travaille (la caisse frémit
/// toutes les 1,4 s, une petite fumée au pot à chaque cycle) ; au repos, moteur coupé, le givre gagne le pare-brise, la
/// neige s'épaissit sur le toit et un chat vient dormir sur le toit encore tiède ; à la reprise, les essuie-glaces
/// balaient le givre ; au commit, un coup de gaz ; au test raté, il cale ; une session t'attend, les warnings
/// battent ; la nuit, phares, feux arrière et flaque de lumière jaune.
/// En sortie (SORTIE_RAT_ROD_20261208.md), il roule en couches et le reste attend son retour ; revenu, ce qui vole
/// encore retombe, et son repos ne compte que depuis qu'il est garé (le chat ne monte pas sur une voiture qui roule).
#[allow(clippy::too_many_arguments)]
fn rat_rod(t: &mut Toile, c: &Cadre, sky: &Ciel, plan: &Plan, se: Saison, w: &Monde, temps: f32, courses: &[sortie::Course], bois: &[u8], pieds: &[i32]) {
    let Some(r) = &w.rod else { return };
    let Some((bx, sol)) = place_rat_rod(c, plan) else { return };
    if let Some(co) = courses.iter().find(|co| co.roule()) {
        sortie::peindre(t, bois, pieds, c, sky, se, co);
        return;
    }
    let gare = courses.iter().map(|co| co.age - co.duree()).fold(f32::MAX, f32::min);
    let tic = super::TIC;
    let s = |a: i64| a as f32 * tic;
    let now = temps * tic;
    let lit = |k: u32| sky.lit(hex(k), 0.0);
    let froid = match se {
        Saison::Hiver => 1.0,
        Saison::Automne | Saison::Printemps => 0.55,
        Saison::Ete => 0.0,
    };
    let repos = r.repos.map(s).map(|e| e.min(gare));
    let gaz = r.gaz.map(s).filter(|e| *e < 3.5);
    // calé 3,6 s, puis sa toux s'en va encore 2,4 s
    let cale_fumee = r.cale.map(s).filter(|e| *e < 6.0);
    let cale = cale_fumee.filter(|e| *e < 3.6);
    let tourne = repos.is_none() && cale.is_none();
    // le froid : les rangées de neige du toit (l'hiver), le givre du pare-brise et les essuie-glaces à la reprise
    let (mut neige, mut givre, mut essuie) = (0.0f32, 0.0f32, None::<i32>);
    if let Some(e) = repos {
        neige = (e / NEIGE_S).min(3.0);
        givre = (e / GIVRE_S).min(1.0) * 0.85 * froid;
    } else if let Some((e, avant)) = r.reprise.map(|(a, b)| (s(a), s(b))) {
        neige = (avant / NEIGE_S).min(3.0) * (1.0 - e / 5.0).max(0.0);
        let g0 = (avant / GIVRE_S).min(1.0) * 0.85 * froid;
        if g0 > 0.15 && e < 2.4 {
            givre = g0;
            essuie = Some(if e < 1.2 { 9 + (12.0 * e / 1.2).round() as i32 } else { 21 });
        } else if g0 <= 0.15 {
            givre = (g0 - e * 0.4).max(0.0);
        }
    }
    let rangs_neige = if se == Saison::Hiver { neige.round() as i32 } else { 0 };
    // la caisse : elle frémit au ralenti, l'arrière s'écrase au coup de gaz, elle tousse en redémarrant
    let (mut dy_ar, mut dy_av) = (0, 0);
    if tourne && now.rem_euclid(1.4) < 0.2 {
        (dy_ar, dy_av) = (1, 1);
    }
    if gaz.is_some_and(|e| (0.15..1.25).contains(&e)) {
        dy_ar = 1;
    }
    if let Some(e) = cale.filter(|e| *e >= 3.2) {
        dy_ar = ((e * 20.0) as i32) & 1;
        dy_av = dy_ar;
    }
    // au repos, moteur coupé, elle ne reste pas figée (user, 08-12 : « des petits à-coups, juste pour donner un peu de
    // mouvement ») : de temps en temps, sans régularité, la caisse se tasse d'un pixel sur un bout, le métal qui
    // refroidit, la suspension qui travaille. Plus rare et plus irrégulier que le frémissement du ralenti
    if repos.is_some() && cale_fumee.is_none() {
        let k = (now / 4.5).floor();
        let debut = k * 4.5 + 0.5 + 3.2 * h(k as i64 * 7 + 5);
        if h(k as i64 * 7 + 3) < 0.7 && (debut..debut + 0.3).contains(&now) {
            if h(k as i64 * 7 + 9) < 0.5 {
                dy_ar = 1;
            } else {
                dy_av = 1;
            }
        }
    }
    let by = sol - 20;
    // les couleurs de la planche, à la lumière du ciel
    let frame = lit(0x2a2a2e);
    let (tire, rim, chrome, chrome_s) = (lit(0x18181c), lit(0x4a4e55), lit(0xd7dde2), lit(0x8f979f));
    let (eng, eng_hi) = (lit(0x3e4348), lit(0x6c747c));
    let (body, body_hi, body_s, rust) = (lit(0x7d7468), lit(0xa89c8a), lit(0x564f47), lit(0x8c4a2c));
    let (glass, glass_hi, cop, cop_hi, lamp) = (lit(0x2b4250), lit(0x5d8aa0), lit(0xc27a3e), lit(0xe8a868), lit(0x5a5040));
    let (neige_c, givre_c) = (lit(0xf2f6fa), lit(0xcfe4f2));
    let (phare, feu, cligno) = (hex(0xffe08a), hex(0xff5a4a), hex(0xffb347));
    let nuit = sky.nuit;
    let clignote = r.attend && now.rem_euclid(1.2) < 0.6;
    // la caisse : chaque point suit l'arrière ou l'avant
    let q = |t: &mut Toile, x: i32, y: i32, col: Rgb| t.poser(bx + x, by + y + if x < 22 { dy_ar } else { dy_av }, col, 1.0);
    let rect = |t: &mut Toile, x: i32, y: i32, l: i32, h: i32, col: Rgb| {
        for j in 0..h {
            for i in 0..l {
                q(t, x + i, y + j, col);
            }
        }
    };
    // la flaque des phares, la nuit, sur la neige devant la roue avant (relecture du designer, 21 h 55) : une ellipse
    // aplatie de 16 × 4, jaune chaud à 35 % au centre, qui s'efface vers les bords ; sans paliers, qui la rendaient
    // en pavé gris
    if nuit {
        paliers(0);
        let (cx, cy) = ((bx + 49) as f32, sol as f32 + 0.5);
        for y in -3..=3 {
            for x in -9..=9 {
                let (dx, dy) = (x as f32 / 8.5, y as f32 / 2.3);
                let f = 1.0 - dx * dx - dy * dy;
                if f > 0.0 {
                    t.poser((cx + x as f32) as i32, (cy + y as f32) as i32, hex(0xf2d27a), 0.35 * f * f.sqrt());
                }
            }
        }
        paliers(PALIERS);
    }
    // l'ombre sous lui
    for x in 1..45 {
        t.poser(bx + x, sol, hex(0x283246), 0.25);
    }
    // le châssis, le moteur, la caisse
    rect(t, 2, 14, 42, 1, frame);
    rect(t, 6, 12, 6, 1, frame);
    q(t, 5, 13, frame);
    q(t, 12, 13, frame);
    rect(t, 26, 9, 9, 5, eng);
    rect(t, 26, 9, 9, 1, eng_hi);
    rect(t, 21, 11, 5, 3, eng);
    rect(t, 27, 8, 3, 1, eng_hi);
    rect(t, 31, 8, 3, 1, eng_hi);
    rect(t, 5, 8, 20, 6, body);
    rect(t, 3, 10, 2, 4, body);
    q(t, 4, 9, body);
    rect(t, 7, 6, 16, 2, body);
    rect(t, 8, 5, 14, 1, body_hi);
    // les vitres, que le givre gagne ; ce que l'essuie-glace a balayé reste net
    for (x0, l) in [(9, 6), (16, 5)] {
        for j in 0..2 {
            for i in 0..l {
                let xx = x0 + i;
                let g = if essuie.is_some_and(|e| xx < e) { 0.0 } else { givre };
                q(t, xx, 6 + j, if g > 0.0 { mix(glass, givre_c, g) } else { glass });
            }
        }
    }
    if givre < 0.3 || essuie.is_some() {
        q(t, 9, 6, glass_hi);
        q(t, 16, 6, glass_hi);
    }
    if let Some(e) = essuie {
        q(t, e, 6, frame);
        q(t, e, 7, frame);
        q(t, e - 1, 8, frame);
    }
    rect(t, 5, 8, 20, 1, body_hi);
    rect(t, 3, 13, 22, 1, body_s);
    rect(t, 15, 9, 1, 4, body_s);
    for i in 0..11 {
        q(t, 5 + (h(i * 13 + 7) * 19.0) as i32, 9 + (h(i * 13 + 8) * 5.0) as i32, rust);
    }
    // la neige du toit
    for k in 0..rangs_neige {
        rect(t, 8 + k, 4 - k, 14 - 2 * k, 1, neige_c);
    }
    if rangs_neige > 0 {
        q(t, 7, 5, neige_c);
        rect(t, 5, 7, 2, 1, neige_c);
        rect(t, 27, 5, 7, 1, neige_c);
    }
    // la calandre, les ailes, les phares et les feux
    rect(t, 38, 7, 3, 7, chrome);
    for y in [8, 10, 12] {
        q(t, 39, y, frame);
    }
    for x in 3..=15 {
        q(t, x, (15.0 - (38.0 - ((x - 9) * (x - 9)) as f32).max(0.0).sqrt()).round() as i32, body);
    }
    for x in 33..=41 {
        q(t, x, (16.0 - (24.0 - ((x - 37) * (x - 37)) as f32).max(0.0).sqrt()).round() as i32, frame);
    }
    q(t, 41, 11, frame);
    rect(t, 41, 9, 2, 2, if nuit { phare } else { lamp });
    q(t, 3, 11, if nuit { feu } else { rust });
    if clignote {
        t.disque((bx + 42) as f32 + 0.5, (by + 12) as f32 + 0.5, 4.5, cligno, 0.35, 1.0);
        t.disque((bx + 3) as f32, (by + 12) as f32 + 0.5, 4.5, cligno, 0.35, 1.0);
        q(t, 42, 12, cligno);
        q(t, 3, 12, cligno);
        q(t, 2, 12, cligno);
    }
    // le filtre et ses trois cornets, les collecteurs de cuivre et le pot
    rect(t, 27, 6, 7, 2, chrome);
    rect(t, 27, 6, 7, 1, chrome_s);
    for x in [28, 30, 32] {
        rect(t, x, 4, 1, 2, chrome);
    }
    for i in 0..4 {
        q(t, 27 + i * 2, 14, cop);
        q(t, 27 + i * 2, 15, cop);
    }
    rect(t, 12, 16, 16, 1, cop);
    q(t, 11, 16, cop_hi);
    // le bout du pot, qui ressort derrière la roue arrière : la fumée part de là, sur la neige
    rect(t, 1, 15, 3, 1, cop);
    q(t, 0, 15, cop_hi);
    // les roues, qui ne bougent pas avec la caisse
    for (cx, cy, rr) in [(9, 15, 5), (37, 16, 4)] {
        for y in -rr..=rr {
            for x in -rr..=rr {
                let d = ((x * x + y * y) as f32).sqrt();
                if d <= rr as f32 + 0.3 {
                    let col = if d <= 1.1 {
                        chrome
                    } else if d <= rr as f32 - 1.6 {
                        rim
                    } else {
                        tire
                    };
                    t.poser(bx + cx + x, by + cy + y, col, 1.0);
                }
            }
        }
    }
    // le chat : il vient dormir sur le toit encore tiède quand le moteur se tait, et repart quand la neige le recouvre
    if let Some(e) = repos {
        let poil = if nuit { lit(0x2a2628) } else { lit(0x3a3230) };
        let chat = |l: u8| match l {
            b'k' => Some(poil),
            b'e' => Some(hex(0xffd25a)),
            b'g' => Some(lit(0x4a4040)),
            _ => None,
        };
        let part = 2.4 * NEIGE_S;
        let pas = |e: f32| if (e * 2.5) as i32 % 2 == 1 { &CHAT_MARCHE } else { &CHAT_MARCHE_2 };
        if e > 2.0 && e < part {
            let p = ((e - 2.0) / 3.0).min(1.0);
            let x = (30.0 - 17.0 * p).round() as i32;
            let image = if p < 1.0 { pas(e) } else if (e / 3.0) as i32 % 2 == 1 { &CHAT_DORT } else { &CHAT_DORT_2 };
            lettres(t, bx + x, by + 1 + dy_ar, image, false, &chat);
        } else if e >= part && e < part + 3.0 {
            let x = (13.0 - 20.0 * (e - part) / 3.0).round() as i32;
            let y = 1 + if x < 6 { ((6 - x) as f32 * 0.8).round() as i32 } else { 0 };
            lettres(t, bx + x, by + y, pas(e), false, &chat);
        }
    }
    // la fumée du pot : un petit souffle bleuté à chaque cycle du ralenti, une grosse bouffée au coup de gaz, une noire
    // quand il cale, une grise quand il redémarre en toussant
    // sans paliers : arrondies au tiers, ces nappes légères disparaîtraient ou deviendraient des ronds pleins
    paliers(0);
    let pot = ((bx - 1) as f32, (by + 15 + dy_ar) as f32 + 0.5);
    if tourne {
        for k in 0..2 {
            let age = now.rem_euclid(1.4) + k as f32 * 1.4;
            nappe(t, pot, age, 2.6, (-6.0, -4.0), (1.0, 2.0), hex(0x7a889e), 0.55);
        }
    }
    if let Some(e) = gaz {
        for k in 0..4 {
            let d = k as f32 * 0.12;
            nappe(t, (pot.0 - k as f32, pot.1), e - d, 3.0, (-12.0 + k as f32, -4.0 - k as f32), (1.5, 3.5), hex(0x7c818c), 0.6);
        }
        // la flamme courte au pot
        if e < 0.6 {
            let a = 1.0 - e / 0.6;
            let long = (4.0 * a + 1.0).round() as i32;
            for i in 1..=long {
                t.poser(pot.0 as i32 - i, pot.1 as i32, hex(0xffc85a), a);
                if i <= long / 2 + 1 {
                    t.poser(pot.0 as i32 - i, pot.1 as i32, hex(0xfffadc), a);
                }
            }
            t.poser(pot.0 as i32 - 1, pot.1 as i32 - 1, hex(0xffc85a), a * 0.6);
            t.poser(pot.0 as i32 - 1, pot.1 as i32 + 1, hex(0xffc85a), a * 0.6);
        }
    }
    if let Some(e) = cale_fumee {
        for k in 0..4 {
            nappe(t, (pot.0 - k as f32 * 0.5, pot.1), e - k as f32 * 0.1, 3.4, (-6.0, -5.5 - k as f32), (1.5, 3.2), hex(0x28282c), 0.7);
        }
        if e >= 3.2 {
            nappe(t, pot, e - 3.2, 2.4, (-5.0, -3.0), (1.0, 2.4), hex(0x686870), 0.5);
        }
    }
    paliers(PALIERS);
    for co in courses {
        sortie::retombees(t, c, sky, se, co);
    }
}

// Les petites bêtes de la cour, dessinées à la main en lettres (un pixel d'art par lettre), vues de côté, tournées vers
// la droite : le lapin assis et en plein bond, l'écureuil qui grimpe, le poisson qui saute, le papillon ailes ouvertes et
// fermées.
const LAPIN_ASSIS: [&str; 10] = ["...kk....", "..kwWk...", "..kwWk...", "...kwWk..", "..kkWWWk.", ".kWWWWmWk", "kcWWWWWWn", "kcWWWWWk.", ".kwWkkWk.", "..kk..kk."];
const LAPIN_BOND: [&str; 10] = [".....kk...", "....kwWk..", ".....kwWk.", "......kWk.", ".kkkkWWWWk", "kcWWWWWmWn", "kcWWWWWWk.", ".kwkkkwk..", "kwk....kk.", "kk........"];
const ECUREUIL: [&str; 12] = [".....kk..", "....kRRk.", "....kRmRk", "...kkRRRn", ".kk.kqRk.", "kRRkkqRRk", "kRrRkRRk.", "kRRrRRRk.", "kqRRRrRk.", ".kqRRRk..", "..kkkRkk.", ".....kk.."];
const ECUREUIL_2: [&str; 12] = [".....kk..", "....kRRk.", "....kRmRk", "...kkRRRn", "kk..kqRkk", "kRk.kqRRk", "kRRkRRRk.", "kRrRRRk..", "kqRRrRRk.", ".kqRRRRk.", "..kkkRRk.", "....kk..."];
const POISSON_HAUT: [&str; 5] = ["..kkk..", ".kFFFk.", "kFeFFfk", ".kfffkFk", "..kkk.kk"];
const POISSON_BAS: [&str; 5] = ["kk.kkk..", "kFkfffk.", ".kffFeFk", "..kFFFk.", "...kkk.."];
const PAPILLON_OUVERT: [&str; 3] = ["Ak.kA", "AAkAA", ".aka."];
const PAPILLON_FERME: [&str; 3] = [".AkA.", ".aka.", "..k.."];


/// Une image en lettres au pixel d'art, son coin haut gauche en (`x`, `y`), retournée si `miroir`.
fn lettres(t: &mut Toile, x: i32, y: i32, image: &[&str], miroir: bool, couleur: &dyn Fn(u8) -> Option<Rgb>) {
    let large = image.iter().map(|l| l.len()).max().unwrap_or(0) as i32;
    for (j, ligne) in image.iter().enumerate() {
        for (i, l) in ligne.bytes().enumerate() {
            if let Some(col) = couleur(l) {
                let i = if miroir { large - 1 - i as i32 } else { i as i32 };
                t.poser(x + i, y + j as i32, col, 1.0);
            }
        }
    }
}

/// La vie de la cour, de temps en temps (user, 13-11 : « plus de vie dans la cour ») : un lapin sort du bois, fait
/// quelques bonds dans le pré, s'assied, regarde alentour et rentre ; un écureuil grimpe au tronc jusqu'à la couronne ;
/// un poisson saute dans le ruisseau du moulin ; des papillons dansent sur le pré au printemps et l'été.
/// `alerte` : le tic où le rat rod est parti pour sa dernière sortie ; le lapin dehors détale à grands bonds et se
/// cache, l'écureuil file dans la couronne (user, 08-12).
#[allow(clippy::too_many_arguments)]
fn petites_betes(t: &mut Toile, c: &Cadre, sky: &Ciel, plan: &Plan, se: Saison, temps: f32, alerte: Option<i64>) {
    if sky.orage {
        return;
    }
    let room = c.to - c.from;
    let tic = temps as i64;
    let hiver = se == Saison::Hiver;
    let pal = |l: u8| -> Option<Rgb> {
        let k = match l {
            b'k' => 0x2a2224,
            b'W' => if hiver { 0xf0f0f6 } else { 0x9c8068 },
            b'w' => if hiver { 0xbcc2d0 } else { 0x6c5646 },
            b'c' => 0xf2ead8,
            b'm' => 0x141018,
            b'n' => 0xe89aa0,
            b'R' => 0xc8642c,
            b'r' => 0x8a3e1c,
            b'q' => 0xf0c890,
            b'F' => 0xc8d4e4,
            b'f' => 0x7890b0,
            b'e' => 0x101418,
            b'A' => 0xf4a83a,
            b'a' => 0x8a4a1a,
            b'B' => 0x6ab8f0,
            b'b' => 0x2a5a9a,
            _ => return None,
        };
        Some(sky.lit(hex(k), 0.0))
    };

    // 1. Le lapin, le jour : quatre bonds vers le pré, une pause à regarder, quatre bonds pour rentrer
    let droite = plan.well.map_or(plan.tree.0 as f32 - 6.0, |p| p as f32 - 3.0);
    if !sky.nuit && droite - (c.from + 46.0) > 10.0 {
        let (periode, tour) = (1100, tic.div_euclid(1100));
        let a = tic.rem_euclid(periode);
        // parti pendant qu'il était dehors : il détale 16 tics vers le pré, puis se cache jusqu'à sa prochaine sortie ; parti
        // moins d'une minute avant qu'il sorte (la voiture roule encore) : il ne sort pas
        let fuite = alerte.map(|al| (al - (tic - a), tic - al)).filter(|&(debut, e)| (-400..220).contains(&debut) && e >= 0);
        if a < 220 && fuite.is_none_or(|(debut, e)| debut >= 0 && e < 16) {
            let u0 = c.from + 46.0 + h(tour * 13 + 1) * (droite - c.from - 56.0);
            let pas = 1.2f32;
            let pose = |a: i64| if a < 60 {
                ((a / 15) as f32 + (a % 15).min(6) as f32 / 6.0, a % 15 < 6, 1)
            } else if a < 140 {
                (4.0, false, if a < 100 { 1 } else { -1 })
            } else if a < 200 {
                let b = a - 140;
                (4.0 - (b / 15) as f32 - (b % 15).min(6) as f32 / 6.0, b % 15 < 6, -1)
            } else {
                (0.0, false, -1)
            };
            let (bonds, dans_bond, sens, saut) = match fuite {
                Some((debut, e)) => {
                    let (b, _, _) = pose(debut);
                    let dans = e % 4 < 2;
                    let saut = if dans { ((e % 4) as f32 / 2.0 * std::f32::consts::PI).sin() * 4.0 } else { 0.0 };
                    (b + ((e / 4) as f32 + (e % 4).min(2) as f32 / 2.0) * 2.5, dans, 1, saut)
                }
                None => {
                    let (b, dans, sens) = pose(a);
                    (b, dans, sens, if dans { ((a % 15) as f32 / 6.0 * std::f32::consts::PI).sin() * 3.0 } else { 0.0 })
                }
            };
            let image: &[&str] = if dans_bond { &LAPIN_BOND } else { &LAPIN_ASSIS };
            let (x, y) = (c.x(u0 + bonds * pas).round() as i32, (c.y(29.7) - saut).round() as i32 - image.len() as i32);
            lettres(t, x, y, image, sens < 0, &pal);
        }
    }

    // 2. L'écureuil, hors l'hiver et la nuit : il grimpe le long du tronc, de l'herbe jusque sous la couronne
    if !sky.nuit && !hiver && room >= 30.0 {
        let (tx, r) = (plan.tree.0 as f32 + 0.5, plan.tree.1 as f32);
        let a = tic.rem_euclid(800);
        // parti pendant qu'il grimpait : il file dans la couronne quatre fois plus vite, et y reste
        let fuite = alerte.map(|al| (al - (tic - a), tic - al)).filter(|&(debut, e)| (-400..90).contains(&debut) && e >= 0);
        let f = match fuite {
            Some((debut, e)) => (debut as f32 / 70.0).min(1.0) + e as f32 / 17.0,
            None => (a as f32 / 70.0).min(1.0),
        };
        if a < 90 && fuite.is_none_or(|(debut, _)| debut >= 0 && f < 1.0) {
            let (v_bas, v_haut) = (26.5f32, r + 0.5 + r * 0.75);
            let f = f.min(1.0);
            let v = v_bas + (v_haut - v_bas) * f;
            let image: &[&str] = if a < 70 && (a / 2) % 2 == 0 { &ECUREUIL } else { &ECUREUIL_2 };
            let (x, y) = (c.x(tx).round() as i32 - 4, c.y(v).round() as i32 - image.len() as i32);
            lettres(t, x, y, image, false, &pal);
        }
    }

    // 3. Le poisson qui saute dans le ruisseau du moulin, hors l'hiver : un arc d'argent, une gerbe en partant et en
    //    retombant
    if let Some(cx) = plan.wheel.filter(|_| !hiver) {
        let a = tic.rem_euclid(520);
        let u = cx as f32 + 0.5 - 13.6 + h(tic.div_euclid(520) * 7 + 3) * 1.5;
        let (x0, y0) = (c.x(u).round() as i32, c.y(31.2).round() as i32);
        let gerbe = |t: &mut Toile, x: i32| {
            let eau = sky.lit(hex(0xdcf2ff), 0.0);
            for (dx, dy) in [(-2, 0), (2, 0), (-1, -1), (1, -1)] {
                t.poser(x + dx, y0 + dy, eau, 1.0);
            }
        };
        if a < 16 {
            let f = a as f32 / 16.0;
            let x = x0 + (f * 12.0).round() as i32;
            let y = y0 - ((f * std::f32::consts::PI).sin() * 13.0).round() as i32 - 4;
            lettres(t, x - 4, y, if f < 0.5 { &POISSON_HAUT } else { &POISSON_BAS }, true, &pal);
            if a < 4 {
                gerbe(t, x0);
            }
        } else if a < 21 {
            gerbe(t, x0 + 12);
        }
    }

    // 4. Les papillons, le jour au printemps et l'été : trois qui dansent sur le pré, l'un monarque, l'autre bleu
    if !sky.nuit && matches!(se, Saison::Printemps | Saison::Ete) && room >= 30.0 {
        for i in 0..3i64 {
            let fi = i as f32;
            let base = c.from + 12.0 + h(i * 31 + 7) * (room - 24.0);
            let u = base + (temps / 41.0 + fi * 2.1).sin() * 4.5 + (temps / 13.0 + fi).sin() * 0.8;
            let v = 27.0 + (temps / 9.0 + fi * 1.7).sin() * 0.9 + (temps / 23.0 + fi).cos() * 0.6;
            let ouvert = (tic + i) % 3 != 0;
            let bleu = i % 2 == 1;
            let couleur = |l: u8| pal(match (l, bleu) {
                (b'A', true) => b'B',
                (b'a', true) => b'b',
                (l, _) => l,
            });
            let image: &[&str] = if ouvert { &PAPILLON_OUVERT } else { &PAPILLON_FERME };
            lettres(t, c.x(u).round() as i32 - 2, c.y(v).round() as i32 - 1, image, false, &couleur);
        }
    }
}

/// Les dragonnets du puits (dragonnet.rs) : Braise perché sur la pointe de l'épi du toit, Mousse au coin droit de
/// l'avant-toit. Ils clignent, soufflent de temps en temps un rond de fumée par les naseaux ; toutes les trois minutes
/// ils s'envolent ensemble, Mousse sur les talons de Braise, font une boucle au-dessus de la cour et reviennent se
/// poser. La nuit ils dorment, les yeux clos, et leur souffle fume encore ; l'orage les fait rentrer.
fn dragonnets(t: &mut Toile, c: &Cadre, sky: &Ciel, plan: &Plan, temps: f32) {
    use super::dragonnet as d;
    let Some(p) = plan.well.filter(|_| !sky.orage) else { return };
    let p = p as f32;
    let tic = temps as i64;
    let fumee = sky.lit(hex(0xa4a4b2), 0.0);
    for (n, (u0, v0, robe)) in [(p + 4.5, 13.4, d::BRAISE), (p + 9.2, 18.5, d::MOUSSE)].into_iter().enumerate() {
        let n = n as i64;
        // le vol : 140 tics toutes les 1300, Mousse 14 tics derrière Braise ; une boucle vers la gauche puis la droite,
        // en montant, les ailes qui battent tous les deux tics
        let a = (tic - n * 14).rem_euclid(1300);
        let vol = !sky.nuit && a < 140;
        let (du, dv) = if vol {
            let s = a as f32 / 140.0;
            (-(s * 2.0 * PI).sin() * 16.0, -(s * PI).sin() * 7.0 + (s * 4.0 * PI).sin() * 1.2)
        } else {
            (0.0, 0.0)
        };
        // perché : il souffle un rond de fumée toutes les 90 tics, cligne de temps en temps ; la nuit il dort
        let b = (tic + n * 45).rem_euclid(90);
        let image: &[&str] = if vol {
            if (a / 2) % 2 == 0 { &d::VOL_HAUT } else { &d::VOL_BAS }
        } else if sky.nuit || (tic + n * 17).rem_euclid(53) < 2 {
            &d::CLIGNE
        } else if b < 4 {
            &d::SOUFFLE
        } else {
            &d::ASSIS
        };
        let (x, y) = (c.x(u0 + du).round() as i32 - 8, c.y(v0 + dv).round() as i32 - 16);
        lettres(t, x, y, image, false, &|l| d::couleur(l, &robe).map(|k| sky.lit(hex(k), 0.0)));
        // le rond de fumée sort du museau, monte en grandissant, poussé de côté (vers le dehors du toit pour Mousse)
        if !vol && b < 12 {
            const ROND: [&[&str]; 4] = [&["o"], &["oo", "oo"], &[".o.", "o.o", ".o."], &[".oo.", "o..o", "o..o", ".oo."]];
            let rond = ROND[(b / 3) as usize];
            let cote = if n == 0 { -1 } else { 1 };
            let large = rond[0].len() as i32;
            let fx = x + d::NASEAUX.0 + cote * (3 + b as i32) - if cote < 0 { large } else { 0 };
            let fy = y + d::NASEAUX.1 - (b as i32 * 3) / 2 - rond.len() as i32 / 2;
            lettres(t, fx, fy, rond, false, &|l| (l == b'o').then_some(fumee));
        }
    }
}

/// Lucioles dorées les nuits d'été, et feux follets bleutés qui dérivent doucement au-dessus de l'herbe et de l'eau la nuit.
fn lucioles(t: &mut Toile, c: &Cadre, sky: &Ciel, se: Saison, temps: f32) {
    if !sky.nuit || sky.orage {
        return;
    }
    let room = c.to - c.from;
    if se == Saison::Ete {
        for i in 0..(room / 6.0) as i64 {
            let u = c.from + 8.0 + h(i * 7) * (room - 8.0) + (temps / 20.0 + i as f32).sin() * 1.5;
            let v = 25.0 + h(i * 9) * 5.0 + (temps / 13.0 + i as f32 * 2.0).cos() * 0.8;
            let eclat = ((temps * 0.25 + i as f32 * 1.3).sin() * 0.5 + 0.5).powi(3);
            t.disque(c.x(u), c.y(v), 1.6, hex(0xd8ff7a), eclat, 0.5);
            t.disque(c.x(u), c.y(v), 5.0, hex(0xb8f060), eclat * 0.25, 1.0);
        }
    }
    // feux follets féeriques cyan/argent flottant lentement près des bois et du ruisseau
    if room >= 18.0 {
        let n_ff = ((room / 18.0).ceil() as i64).clamp(1, 3);
        for i in 0..n_ff {
            let base_u = c.from + 16.0 + h(i * 19 + 5) * (room - 17.5).max(1.0);
            let u = base_u + (temps / 26.0 + i as f32 * 2.3).sin() * 2.1;
            let v = 24.4 + h(i * 23 + 3) * 4.2 + (temps / 17.0 + i as f32 * 1.7).cos() * 1.1;
            let respire = 0.45 + 0.55 * ((temps * 0.14 + i as f32 * 2.1).sin() * 0.5 + 0.5);
            t.disque(c.x(u), c.y(v), 5.2, hex(0x38a4ee), respire * 0.24, 1.0);
            t.disque(c.x(u), c.y(v), 1.8, hex(0xa8f4ff), respire * 0.9, 0.3);
        }
    }
}

#[cfg(test)]
mod essais_emprise {
    use super::*;

    /// L'emprise par paquets donne celle du parcours pixel à pixel : calques vides, pleins, épars, aux bords des paquets.
    #[test]
    fn l_emprise_par_paquets_est_celle_du_parcours() {
        let lente = |px: &[u32], w: usize, h: usize| {
            let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
            for y in 0..h {
                let ligne = &px[y * w..(y + 1) * w];
                if let Some(a) = ligne.iter().position(|&p| p != 0) {
                    let z = ligne.iter().rposition(|&p| p != 0).unwrap_or(a);
                    (l, r, t, b) = (l.min(a), r.max(z + 1), t.min(y), y + 1);
                }
            }
            (l < r).then_some((l as i32, t as i32, r as i32, b as i32))
        };
        for (w, hh) in [(1, 1), (15, 3), (16, 4), (17, 5), (953, 208), (40, 1)] {
            for graine in 0..60i64 {
                let mut px = vec![0u32; w * hh];
                let n = (h(graine) * 6.0) as usize;
                for k in 0..n {
                    let i = (h(graine * 31 + k as i64) * (w * hh) as f32) as usize % (w * hh);
                    px[i] = 1 + k as u32;
                }
                if graine == 7 {
                    px.fill(5);
                }
                assert_eq!(emprise(&px, w, hh), lente(&px, w, hh), "{w}x{hh} graine {graine}");
            }
        }
    }
}

#[cfg(test)]
mod essais_telepherique {
    use super::*;

    /// La cabine descend avec l'enveloppe, attend à l'avant-toit, remonte à vide et se range au château.
    #[test]
    fn la_cabine_descend_attend_et_remonte() {
        assert_eq!(trajet(None), (1.0, false));
        assert_eq!(trajet(Some(0.0)), (1.0, true));
        let (s, env) = trajet(Some(DESCENTE / 2.0));
        assert!((s - 0.5).abs() < 1e-3 && env);
        assert_eq!(trajet(Some(DESCENTE + 1.0)), (0.0, true));
        let (s, env) = trajet(Some(DESCENTE + ATTENTE + DESCENTE / 2.0));
        assert!((s - 0.5).abs() < 1e-3 && !env);
        assert_eq!(trajet(Some(2.0 * DESCENTE + ATTENTE)), (1.0, false));
        // le cerveau de Völund compte le même trajet en tics de 150 ms (cerveau::TRAJET_CABINE)
        assert_eq!(((2.0 * DESCENTE + ATTENTE) / super::super::TIC).round() as i64, 127);
    }

    /// Le câble va de la pointe de l'avant-toit à un château bien à sa droite, en pendant ; sans place, pas de câble.
    #[test]
    fn le_cable_va_de_l_avant_toit_au_chateau() {
        let large = Cadre { left: 0, w: 640, h: 200, cw: 6.0, demi: 6.0, from: 0.0, to: 106.0 };
        let p = telepherique(&large).expect("un château à droite de l'avant-toit");
        assert!(p[2].0 > p[0].0 + 6.0 * large.cw);
        let corde = p[0].1 + (p[2].1 - p[0].1) * 0.5;
        assert!(bezier(&p, 0.5).1 > corde, "le câble pend");
        let etroite = Cadre { to: 14.0, ..large };
        assert!(telepherique(&etroite).is_none());
    }
}

#[cfg(test)]
mod essais_rat_rod {
    use super::*;

    /// Le rat rod se gare à droite du bonhomme de neige quand la cour a la place, et nulle part dans une cour étroite.
    #[test]
    fn le_rat_rod_se_gare_seulement_s_il_a_la_place() {
        let y = super::super::YARD;
        let large = Cadre { left: 0, w: 900, h: 160, cw: 4.5, demi: 4.75, from: y as f32, to: (y + 190) as f32 };
        let plan = super::super::cour::Cour::fine().layout(y, y + 190).clone();
        let (x, sol) = place_rat_rod(&large, &plan).expect("une grande cour a la place");
        assert!(x as f32 > large.x(large.from + 20.2) && sol > 0);
        let etroite = Cadre { to: (y + 40) as f32, ..large };
        let plan = super::super::cour::Cour::fine().layout(y, y + 40).clone();
        assert!(place_rat_rod(&etroite, &plan).is_none());
    }
}
