//! La sortie du rat rod (Völund, recherche/volund/SORTIE_RAT_ROD_20261208.md ; user, 08-12 : « que la voiture roule et
//! fasse des virages et dérape et occupe l'espace de temps en temps dans le jardin, et voir les traînées et les
//! particules en fonction du décor de saison »).
//!
//! De temps en temps, la voiture garée quitte sa place, file dans la cour, fait demi-tour en dérapant, slalome ou tourne
//! en toupie sur le chemin dallé, puis revient se garer. Trois pièces :
//! - **le parcours** : des droites et des arcs tracés dans la bande de sol, une vitesse qui accélère et freine, et le
//!   lacet de la caisse qui suit la trajectoire par un ressort amorti, avec une consigne de glisse dans les virages
//!   serrés : la caisse part en travers, contre-braque et se rattrape en se dandinant. Tout se recalcule depuis le
//!   départ et la graine de la sortie, si bien que les traces et les particules viennent de l'historique, sans tampon ;
//! - **la voiture en couches** (les couches empilées, que le user a proposées) : un modèle en voxels du rat rod de la
//!   planche (46 de long, 18 de large, 17 de haut, ses couleurs), peint couche après couche, chaque couche tournée et
//!   tassée en profondeur. En projection oblique (y écran = sol + profondeur × K − hauteur), peindre les couches de bas
//!   en haut est exact. Elle tourne à n'importe quel angle et ses roues avant braquent ;
//! - **les traces et les particules** de la saison : ornières dans la neige, herbe couchée, feuilles soulevées,
//!   pétales, poussière, et sur le chemin dallé la gomme et la fumée des pneus.
//!
//! Garée, la voiture reste le dessin à la main de `rat_rod` (le chat, le givre, la neige du toit, les essuie-glaces).

use super::*;
use std::f32::consts::TAU;

/// Le pas de l'historique d'une course, en secondes, et le nombre de pas fins de la dynamique par pas d'historique.
const DT: f32 = 1.0 / 30.0;
const FIN: usize = 4;
/// La profondeur tassée : une unité de profondeur vaut K pixel d'art à l'écran.
pub(super) const K: f32 = 0.34;
/// Le modèle : longueur, largeur, hauteur, en voxels (un pixel d'art chacun).
const ML: usize = 46;
const MW: usize = 18;
const MH: usize = 17;
/// L'abscisse curviligne du parcours, pas à pas.
const PAS_CHEMIN: f32 = 0.5;
/// Accélération, freinage, vitesse de croisière, en pixels d'art par seconde (lent : le pixel art de la cour va lentement,
/// user, 01-12) ; lancée, elle accélère et freine plus fort (`rouler`), et la course va à `VITE`.
const ACC: f32 = 22.0;
const FREIN: f32 = 34.0;
const CROISIERE: f32 = 34.0;
const VITE: f32 = 72.0;
/// Une sortie ne dure jamais plus : Völund n'en lance pas d'autre avant.
pub const DUREE_MAX: f32 = 58.0;
/// Combien de temps la gomme reste sur les dalles.
const VIE_GOMME: f32 = 900.0;
/// La demi-longueur entre essieux, l'écart des roues, en voxels.
const ESSIEU: f32 = 14.0;
const VOIE: f32 = 7.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Figure {
    /// aller, demi-tour en glisse, retour, demi-tour sur les dalles
    Boucle,
    /// des S en glissant à l'aller
    Slalom,
    /// un demi-tour plus tôt, et la toupie sur les dalles (un tour et demi)
    Toupie,
    /// la course (user, 08-12 : « qu'elle fasse de la piste… qu'elle glisse… elle fait pas de la course ») : deux ou
    /// trois tours de cour lancée, des coups de volant glissés, un demi-tour au frein à main à chaque bout
    Course,
}

impl Figure {
    pub(super) fn de(graine: u32) -> Figure {
        match graine % 4 {
            0 => Figure::Boucle,
            1 => Figure::Slalom,
            2 => Figure::Toupie,
            _ => Figure::Course,
        }
    }
}

/// Un pas de l'historique : où est la voiture (x à l'écran, profondeur d depuis sa place), son cap, sa vitesse, combien
/// l'arrière et l'avant glissent de côté, le braquage, l'angle des roues, le freinage.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pas {
    pub x: f32,
    pub d: f32,
    pub cap: f32,
    pub v: f32,
    pub derive_ar: f32,
    pub derive_av: f32,
    pub braque: f32,
    pub roue: f32,
    pub acc: f32,
}

/// Une sortie : sa graine (qui en tire la figure), son âge à cette image (secondes), son historique, la ligne d'écran
/// du sol sous l'axe de la voiture garée (profondeur 0).
#[derive(Clone)]
pub(super) struct Course {
    pub graine: u32,
    pub age: f32,
    pub pas: std::sync::Arc<[Pas]>,
    pub y0: f32,
}

impl Course {
    pub fn duree(&self) -> f32 {
        self.pas.len().saturating_sub(1) as f32 * DT
    }

    /// Elle roule à cette image.
    pub fn roule(&self) -> bool {
        self.age >= 0.0 && self.age < self.duree()
    }

    /// Où elle en est au temps `t` de sa course.
    pub fn a(&self, t: f32) -> Pas {
        let n = self.pas.len();
        let k = (t / DT).clamp(0.0, (n - 1) as f32);
        let i = (k.floor() as usize).min(n.saturating_sub(2));
        let f = k - i as f32;
        let (a, b) = (self.pas[i], self.pas[(i + 1).min(n - 1)]);
        let l = |p: f32, q: f32| p + (q - p) * f;
        Pas {
            x: l(a.x, b.x),
            d: l(a.d, b.d),
            cap: l(a.cap, b.cap),
            v: l(a.v, b.v),
            derive_ar: l(a.derive_ar, b.derive_ar),
            derive_av: l(a.derive_av, b.derive_av),
            braque: l(a.braque, b.braque),
            roue: l(a.roue, b.roue),
            acc: l(a.acc, b.acc),
        }
    }

    fn ecran(&self, x: f32, d: f32, z: f32) -> (f32, f32) {
        (x, self.y0 + d * K - z)
    }
}

/// Un point de la caisse (u le long, v en travers, depuis son centre) posé au sol de la cour.
fn au_sol(p: &Pas, u: f32, v: f32) -> (f32, f32) {
    let (s, c) = p.cap.sin_cos();
    (p.x + u * c - v * s, p.d + u * s + v * c)
}

/// Les sorties de la voiture que le monde connaît, rejouées pour la cour `c` (gardées dans `vues` tant que la cour ne
/// change pas), à `decalage` tic après celui du monde ; rien si elle n'a pas sa place.
pub(super) fn courses(c: &Cadre, plan: &Plan, w: &Monde, vues: &mut Vec<(Vec<i64>, Course)>, decalage: f32) -> Vec<Course> {
    let Some(r) = &w.rod else {
        vues.clear();
        return Vec::new();
    };
    let Some((bx, sol)) = place_rat_rod(c, plan) else { return Vec::new() };
    let tic = super::super::TIC;
    let (mut gardees, mut courses) = (Vec::new(), Vec::new());
    for s in r.sorties.iter().filter(|s| s.age >= 0) {
        let cle = vec![s.graine as i64, c.w as i64, c.h as i64, (c.demi * 100.0) as i64, c.from as i64, c.to as i64, bx as i64, sol as i64];
        let co = match vues.iter().find(|(k, _)| *k == cle) {
            Some((_, co)) => Some(co.clone()),
            None => simuler(c, plan, bx, sol, s.graine),
        };
        let Some(mut co) = co else { continue };
        gardees.push((cle, co.clone()));
        co.age = (s.age as f32 + decalage).max(0.0) * tic;
        if co.age <= co.duree() + VIE_GOMME {
            courses.push(co);
        }
    }
    *vues = gardees;
    courses
}

/// Où les roues peuvent aller : la profondeur entre la ligne du fond et le bas de l'image, l'abscisse dans la cour.
struct Bande {
    lo: f32,
    hi: f32,
    xg: f32,
    xd: f32,
}

/// Le parcours en construction : ses points (x, d, sens du chemin, vitesse visée, glisse visée, marche : 1 en avant,
/// −1 en arrière), et où il en est.
#[derive(Clone)]
struct Chemin {
    p: Vec<[f32; 6]>,
    x: f32,
    d: f32,
    cap: f32,
    marche: f32,
}

impl Chemin {
    fn new(x: f32, d: f32) -> Chemin {
        Chemin { p: vec![[x, d, 0.0, 0.0, 0.0, 1.0]], x, d, cap: 0.0, marche: 1.0 }
    }

    /// Un pas de `ds`, le sens tourné de `courbe × ds`.
    fn avancer(&mut self, ds: f32, courbe: f32, v: f32, g: f32) {
        let mi = self.cap + courbe * ds * 0.5;
        self.x += mi.cos() * ds;
        self.d += mi.sin() * ds;
        self.cap += courbe * ds;
        self.p.push([self.x, self.d, self.cap, v, g, self.marche]);
    }

    /// S'arrête et passe la marche arrière : le chemin repart à l'opposé, la caisse garde son cap.
    fn recule(&mut self) {
        if let Some(q) = self.p.last_mut() {
            q[3] = 0.0;
        }
        self.cap += PI;
        self.marche = -1.0;
    }

    /// S'arrête et repasse la marche avant : la caisse garde son cap.
    fn avance(&mut self) {
        if let Some(q) = self.p.last_mut() {
            q[3] = 0.0;
        }
        self.cap -= PI;
        self.marche = 1.0;
    }

    /// Le demi-tour au frein à main : lancée, la caisse part en travers et pivote de `sens` × π en glissant tout droit
    /// sur `long`, jusqu'à s'arrêter retournée ; le chemin repart alors dans l'autre sens, en marche avant. Ce n'est pas
    /// une toupie : elle file pendant qu'elle tourne (user, 08-12 : « qu'elle arrive, qu'elle se décale, qu'elle glisse »).
    fn frein_a_main(&mut self, long: f32, v: f32, sens: f32) {
        let n = (long / PAS_CHEMIN).ceil().max(2.0) as usize;
        for i in 1..=n {
            // freinage régulier sur `long` : au tiers du chemin, le tiers du temps n'est pas passé ; la caisse tourne au
            // fil du temps, pas du chemin (sinon elle pivote d'un coup au début, puis reste plantée)
            let f = i as f32 / n as f32;
            let tau = 1.0 - (1.0 - f).max(0.0).sqrt();
            self.avancer(long / n as f32, 0.0, v * (1.0 - f).sqrt(), sens * PI * tau * tau * (3.0 - 2.0 * tau));
        }
        if let Some(q) = self.p.last_mut() {
            q[3] = 0.0;
        }
        // la caisse visée (cap + glisse) ne saute pas : le cap prend la glisse, qui retombe à zéro
        self.cap += sens * PI;
    }

    /// Le cap de la caisse : celui du chemin en avant, l'opposé en arrière.
    fn caisse(&self) -> f32 {
        self.cap - if self.marche < 0.0 { PI } else { 0.0 }
    }

    /// Le demi-tour en plusieurs temps (user, 08-12 : « elle tourne sur elle-même… autre chose que pile tourner sur
    /// elle-même ») : la bande de sol est trop basse pour un demi-tour d'une traite (la voiture fait 46 de long, la bande
    /// une soixantaine de profondeur), alors elle braque à fond, avance jusqu'à ce qu'une roue touche le bord, recule en
    /// tournant toujours dans le même sens, et ainsi de suite, jusqu'à avoir tourné la caisse de `balaie`. Elle repart
    /// en marche avant ; faux si elle reste coincée.
    fn manoeuvre(&mut self, balaie: f32, r: f32, v: f32, b: &Bande) -> bool {
        let sens = balaie.signum();
        let mut reste = balaie.abs();
        let mut vides = 0;
        for _ in 0..13 {
            let mut tourne = 0.0;
            // à chaque pas, le plus fort braquage qui garde les roues dans la bande, jusqu'à rouler droit : comme au
            // volant, elle recule d'abord presque droit avant que l'avant ne se rabatte
            'pas: while reste > 1e-3 {
                for f in [1.0, 0.5, 0.25, 0.0] {
                    let k = sens * f / r;
                    let ds = if f > 0.0 { PAS_CHEMIN.min(reste * r / f) } else { PAS_CHEMIN };
                    let mi = self.cap + k * ds * 0.5;
                    if roues_dedans(self.x + mi.cos() * ds, self.d + mi.sin() * ds, self.caisse() + k * ds, b) {
                        self.avancer(ds, k, v, 0.0);
                        reste -= (k * ds).abs();
                        tourne += (k * ds).abs();
                        continue 'pas;
                    }
                }
                break;
            }
            if reste <= 1e-3 {
                if self.marche < 0.0 {
                    self.avance();
                }
                return true;
            }
            vides = if tourne < 0.01 { vides + 1 } else { 0 };
            if vides >= 2 {
                return false;
            }
            if self.marche > 0.0 {
                self.recule();
            } else {
                self.avance();
            }
        }
        false
    }

    /// Ce que la caisse couvre en abscisse depuis le point `i0` du parcours.
    fn emprise(&self, i0: usize) -> (f32, f32) {
        self.p[i0..].iter().fold((f32::MAX, f32::MIN), |(a, z), q| {
            let b = q[2] - if q[5] < 0.0 { PI } else { 0.0 };
            let cx = q[0] + ESSIEU * b.cos();
            let l = 23.0 * b.cos().abs() + 9.0 * b.sin().abs();
            (a.min(cx - l), z.max(cx + l))
        })
    }

    fn droit(&mut self, long: f32, v: f32) {
        let n = (long / PAS_CHEMIN).ceil().max(1.0) as usize;
        for _ in 0..n {
            self.avancer(long / n as f32, 0.0, v, 0.0);
        }
    }

    /// Un arc de rayon `r` qui tourne le cap de `balaie` (positif : vers le spectateur quand elle va à droite), en
    /// glissant de `g` radians.
    fn arc(&mut self, r: f32, balaie: f32, v: f32, g: f32) {
        let long = r * balaie.abs();
        let n = (long / PAS_CHEMIN).ceil().max(1.0) as usize;
        let k = balaie.signum() / r;
        for _ in 0..n {
            self.avancer(long / n as f32, k, v, g * balaie.signum());
        }
    }

    /// Passe à la profondeur `d` sans changer de sens, par deux arcs opposés.
    fn file(&mut self, d: f32, v: f32) {
        self.file_glisse(d, v, 0.0);
    }

    /// Le changement de file, en glissant de `g` : le coup de volant, l'arrière qui chasse.
    fn file_glisse(&mut self, d: f32, v: f32, g: f32) {
        self.file_large(d, v, g, 30.0);
    }

    /// Le changement de file sur des arcs de rayon `r` : plus large, l'avant (à 46 de l'essieu arrière qui suit le
    /// chemin) balaie moins loin vers le bord.
    fn file_large(&mut self, d: f32, v: f32, g: f32, r: f32) {
        let delta = d - self.d;
        if delta.abs() < 0.5 {
            return;
        }
        let a = (1.0 - delta.abs() / (2.0 * r)).clamp(-1.0, 1.0).acos();
        let sens = delta.signum() * self.cap.cos().signum();
        self.arc(r, sens * a, v, g);
        self.arc(r, -sens * a, v, g);
    }

    /// Droit jusqu'à l'abscisse `x`, dans le sens où elle va.
    fn jusqua(&mut self, x: f32, v: f32) {
        let long = (x - self.x) * self.cap.cos().signum();
        if long > 0.5 {
            self.droit(long, v);
        }
    }
}

/// Le demi-tour en manœuvre, braqué à 20 ; plus serré si la bande est trop basse pour lui (petite police).
fn demi_tour(ch: &mut Chemin, bande: &Bande) -> bool {
    for r in [20.0, 15.0, 11.0] {
        let mut essai = ch.clone();
        if essai.manoeuvre(PI, r, 9.0, bande) {
            *ch = essai;
            return true;
        }
    }
    false
}

/// Les quatre roues (et leurs pneus) de la caisse au cap `b`, l'essieu arrière en (`x`, `d`), sont dans la bande.
fn roues_dedans(x: f32, d: f32, b: f32, bande: &Bande) -> bool {
    let (s, c) = b.sin_cos();
    let (cx, cd) = (x + ESSIEU * c, d + ESSIEU * s);
    [(-ESSIEU - 3.0, -VOIE), (-ESSIEU - 3.0, VOIE), (ESSIEU + 3.0, -VOIE), (ESSIEU + 3.0, VOIE)].iter().all(|&(u, v)| {
        let (wx, wd) = (cx + u * c - v * s, cd + u * s + v * c);
        (bande.lo..=bande.hi).contains(&wd) && (bande.xg..=bande.xd).contains(&wx)
    })
}

/// La course de graine `graine` dans la cour `c`, la voiture garée en `bx` (son coin gauche) sur la ligne `sol` ; rien si
/// la cour est trop courte pour elle.
fn simuler(c: &Cadre, plan: &Plan, bx: i32, sol: i32, graine: u32) -> Option<Course> {
    let figure = Figure::de(graine);
    let x0 = (bx + ML as i32 / 2) as f32;
    // le flanc proche de la voiture garée touche `sol`, comme le dessin à la main
    let y0 = sol as f32 - 8.5 * K;
    let dmax = ((c.h as f32 - 1.0 - y0) / K - 8.5).max(12.0);
    // en glisse, une roue arrière passe jusqu'à 17 en arrière du centre : l'aller la garde sur l'herbe
    let fond = (y0 - SOL * c.demi) / K;
    let aller = (dmax * 0.33).max(17.5 - fond);
    let retour = (dmax * 0.6).max(aller + 7.0);
    let demi = (retour - aller) / 2.0;
    // à droite, pas dans l'étang du moulin
    let mut xd = c.x(c.to) - 34.0;
    if let Some(r) = plan.wheel {
        xd = xd.min(c.x(r as f32 - 20.0));
    }
    let xg = c.x(c.from + 8.0).min(x0 - 44.0).max(28.0);
    let xt_min = x0 + 90.0;
    if xd < xt_min {
        return None;
    }
    let hh = |k: i64| h(graine as i64 * 31 + k);
    // les roues entre la ligne du fond et le bas de l'image, un demi-pixel en dedans
    let ligne = SOL * c.demi;
    let bande = Bande { lo: (ligne + 0.5 - y0) / K, hi: (c.h as f32 - 0.5 - y0) / K, xg: 4.0, xd: c.w as f32 - 4.0 };
    // ce qui se dresse sur la ligne du fond : on ne manœuvre pas devant (user, 08-12 : « tourner sur elle-même au milieu
    // du puits »)
    let mut obstacles = vec![(c.x(plan.tree.0 as f32 - 2.0), c.x(plan.tree.0 as f32 + 2.0))];
    if let Some(p) = plan.well {
        obstacles.push((c.x(p as f32 - 0.5), c.x(p as f32 + 9.5)));
    }
    // le menhir et le bonhomme de neige, près du chemin dallé : on ne tourne pas sur eux
    if c.to - c.from >= 20.0 {
        obstacles.push((c.x(c.from + 14.0), c.x(c.from + 16.5)));
    }
    if c.to - c.from >= 21.0 {
        obstacles.push((c.x(c.from + 17.3), c.x(c.from + 20.0)));
    }
    let gene = |(a, z): (f32, f32)| obstacles.iter().map(|&(o0, o1)| (z.min(o1) - a.max(o0)).max(0.0)).sum::<f32>();
    // le circuit des figures rapides (user, 08-12 : « on est de biais… la voiture peut prendre de la place ») : une file
    // au fond, une devant, les roues dans la bande même en glisse, et le virage de l'une à l'autre prend toute la
    // profondeur. Il passe derrière le puits et le menhir à l'aller, devant au retour : il en fait le tour
    let (fa, fb) = (bande.lo + 12.0, bande.hi - 12.0);
    let rv = ((fb - fa) / 2.0).max(6.0);
    let mut x_lim = c.x(c.to) - 6.0;
    if let Some(r) = plan.wheel {
        // pas dans le ruisseau qui descend de l'étang
        x_lim = x_lim.min(c.x(r as f32 - 14.0));
    }
    // les virages à l'écart de ce qui se tient : celui de droite au plus loin, celui de gauche au plus près du bord
    let choisir = |depart: f32, fin: f32, pas: f32, emprise: &dyn Fn(f32) -> (f32, f32)| -> f32 {
        let mut x = depart;
        let mut meilleur = (f32::MAX, depart);
        while (fin - x) * pas.signum() >= 0.0 {
            let g = gene(emprise(x));
            if g == 0.0 {
                return x;
            }
            if g < meilleur.0 {
                meilleur = (g, x);
            }
            x += pas;
        }
        meilleur.1
    };
    let xv_d = choisir(x_lim - rv - 10.0, x0 + 60.0, -3.0, &|x| (x - 23.0, x + rv + 10.0));
    // la caisse entière dans la cour, pas derrière le montant de la porte
    let xv_g = choisir(16.0 + rv + 10.0, xv_d - 120.0, 3.0, &|x| (x - rv - 10.0, x + 23.0));
    // la garée : elle dépasse sa place, s'arrête et s'y gare en marche arrière (en avant, le nez plongerait vers le fond)
    let garer = |ch: &mut Chemin| {
        ch.file(aller, 16.0);
        ch.jusqua(x0 + 30.0, 22.0);
        ch.recule();
        ch.file(0.0, 12.0);
        ch.jusqua(x0 - ESSIEU, 10.0);
    };
    // le coup de volant glissé en pleine ligne : vers le devant, puis retour à la file `d`
    let coup = |ch: &mut Chemin, d: f32, vers: f32, v: f32, glisse: f32| {
        let sens = ch.cap.cos().signum();
        if (vers - ch.x) * sens > 150.0 {
            ch.jusqua(ch.x + 40.0 * sens, v);
            ch.file_large(d + if d > (fa + fb) / 2.0 { -7.0 } else { 7.0 }, v, glisse, 90.0);
            ch.file_large(d, v, glisse, 90.0);
        }
    };
    let parcours = |xt: f32, glisse: f32, tours: usize| -> Option<(Chemin, f32)> {
        // le parcours est celui de l'essieu arrière, à 14 derrière le centre
        let mut ch = Chemin::new(x0 - ESSIEU, 0.0);
        ch.droit(4.0, 12.0);
        if matches!(figure, Figure::Slalom | Figure::Course) {
            let vite = if figure == Figure::Course { VITE } else { 60.0 };
            // la glisse des virages, moindre si une roue sortait de la bande
            let gv = 0.2 + glisse;
            ch.file(fa, 30.0);
            for tour in 0..tours {
                if figure == Figure::Slalom && tour == 0 {
                    // des S glissés au milieu, l'ampleur tenue dans la bande (plus basse quand la police est petite)
                    let mid = (fa + fb) / 2.0;
                    ch.file(mid, 30.0);
                    let r = 18.0f32;
                    let a = (1.0 - ((fb - fa) * 0.2).min(7.0) / (2.0 * r)).acos();
                    let pas = 4.0 * r * a.sin() + 8.0;
                    let mut k = 0;
                    while ch.x + pas < xv_d - 60.0 && k < 6 {
                        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
                        for b in [s, -s, -s, s] {
                            ch.arc(r, b * a, 45.0, glisse * 0.6);
                        }
                        ch.droit(8.0, 50.0);
                        k += 1;
                    }
                    ch.file_large(fa, 30.0, 0.0, 90.0);
                } else {
                    coup(&mut ch, fa, xv_d, vite, glisse);
                }
                ch.jusqua(xv_d, vite);
                ch.arc(rv, PI, 38.0, gv);
                if figure == Figure::Slalom && tour + 1 == tours {
                    // le dernier bout du slalom au frein à main, au milieu de la bande où la caisse en travers tient,
                    // assez loin du bord pour qu'elle y glisse retournée
                    let long = vite * vite / 100.0;
                    ch.file_large((fa + fb) / 2.0, 40.0, 0.0, 90.0);
                    ch.jusqua(xv_g.max(45.0) + long, vite);
                    ch.frein_a_main(long, vite, if hh(41) < 0.5 { 1.0 } else { -1.0 });
                } else {
                    coup(&mut ch, fb, xv_g, vite, glisse);
                    ch.jusqua(xv_g, vite);
                    ch.arc(rv, PI, 38.0, gv);
                }
            }
            garer(&mut ch);
            return Some((ch, gene((xv_d - 23.0, xv_d + rv + 10.0))));
        }
        ch.file(aller, 22.0);
        ch.jusqua(xt, CROISIERE);
        let i0 = ch.p.len();
        if !demi_tour(&mut ch, &bande) {
            return None;
        }
        let g = gene(ch.emprise(i0));
        ch.file(retour, 16.0);
        // la Boucle glisse au retour : un coup de volant vers le fond, et un vers le devant
        if figure == Figure::Boucle && ch.x - xg > 130.0 {
            ch.jusqua(ch.x - 30.0, CROISIERE);
            ch.file_glisse(aller, 30.0, glisse);
            ch.file_glisse(retour, 30.0, glisse);
        }
        ch.jusqua(xg, CROISIERE);
        if figure == Figure::Toupie {
            // la toupie sur les dalles, puis elle se remet droite
            ch.arc(demi, 3.0 * PI, 13.0, 1.0);
        } else if !demi_tour(&mut ch, &bande) {
            return None;
        }
        garer(&mut ch);
        Some((ch, g))
    };
    let mut porte = (xd - xt_min).min(380.0);
    // la course fait trois tours d'une cour étroite, deux d'une large
    let tours0: usize = if xd - xg > 520.0 { 2 } else { 3 };
    for essai in 0..6 {
        let tours = tours0.saturating_sub(essai).max(1);
        // le demi-tour de droite à l'écart du puits et du tronc : les places tirées ; si le puits ou le tronc les gênent
        // toutes, la cour balayée de 12 en 12 depuis la droite, jusqu'à 50 de la place de la voiture
        let tirees = (0..4).map(|k| match figure {
            Figure::Toupie => xt_min + porte * (0.1 + 0.3 * hh(1 + 7 * k)),
            Figure::Course | Figure::Slalom => xd - porte * 0.25 * hh(1 + 7 * k),
            _ => xt_min + porte * (0.5 * hh(1 + 7 * k) + if k == 0 { 0.5 } else { 0.0 }),
        });
        let balayees = (0..60).map(|j| xd - 12.0 * j as f32 - 6.0 * hh(99)).take_while(|&xt| xt >= x0 + 50.0);
        let mut meilleur: Option<(f32, f32)> = None;
        for xt in tirees.chain(balayees) {
            if let Some((_, g)) = parcours(xt, 0.0, tours) {
                if meilleur.is_none_or(|(_, m)| g < m) {
                    meilleur = Some((xt, g));
                }
                if g == 0.0 {
                    break;
                }
            }
        }
        let Some((xt, _)) = meilleur else { return None };
        // la glisse des coups de volant, moindre si une roue sortait de la bande (petite police)
        let Some(co) = [0.55, 0.4, 0.25, 0.0]
            .iter()
            .filter_map(|&g| parcours(xt, g, tours).map(|(ch, _)| rouler(&ch.p, graine, y0)))
            .find(|co| dans_la_bande(co, c))
        else {
            porte *= 0.6;
            continue;
        };
        if co.duree() <= DUREE_MAX {
            return Some(co);
        }
        porte *= 0.6;
    }
    None
}

/// Les quatre roues de la course restent au sol de la cour, à un pixel près.
fn dans_la_bande(co: &Course, c: &Cadre) -> bool {
    let ligne = SOL * c.demi;
    co.pas.iter().all(|p| {
        [(-ESSIEU, -VOIE), (-ESSIEU, VOIE), (ESSIEU, -VOIE), (ESSIEU, VOIE)].iter().all(|&(u, v)| {
            let (x, d) = au_sol(p, u, v);
            let y = co.y0 + d * K;
            y >= ligne - 1.0 && y <= c.h as f32 + 1.0 && x > -6.0 && x < c.w as f32
        })
    })
}

/// Fait rouler la voiture sur le parcours `p` : la vitesse (accélère, freine, s'arrête au bout), puis le lacet de la
/// caisse, un ressort amorti vers le cap du parcours plus la glisse visée.
fn rouler(p: &[[f32; 6]], graine: u32, y0: f32) -> Course {
    let n = p.len();
    let ds: Vec<f32> = (0..n).map(|i| if i == 0 { 0.0 } else { (p[i][0] - p[i - 1][0]).hypot(p[i][1] - p[i - 1][1]) }).collect();
    // la glisse visée, adoucie le long du chemin : la caisse part en travers un peu avant le virage, et s'en remet après
    let g: Vec<f32> = (0..n)
        .map(|i| {
            let (a, b) = (i.saturating_sub(12), (i + 12).min(n - 1));
            (a..=b).map(|k| p[k][4]).sum::<f32>() / (b - a + 1) as f32
        })
        .collect();
    // le cap visé de la caisse (le chemin plus la glisse), adouci de même : continu même quand le frein à main passe la
    // glisse au cap
    let brut: Vec<f32> = p.iter().map(|q| q[2] - if q[5] < 0.0 { PI } else { 0.0 } + q[4]).collect();
    let visee: Vec<f32> = (0..n)
        .map(|i| {
            let (a, b) = (i.saturating_sub(12), (i + 12).min(n - 1));
            (a..=b).map(|k| brut[k]).sum::<f32>() / (b - a + 1) as f32
        })
        .collect();
    // lancée, elle accélère et freine plus fort
    let acc = |i: usize| ACC.max(p[i][3] * 0.75);
    let mut v = vec![0f32; n];
    for i in 1..n {
        v[i] = p[i][3].min((v[i - 1] * v[i - 1] + 2.0 * acc(i) * ds[i]).sqrt());
    }
    v[n - 1] = 0.0;
    for i in (0..n - 1).rev() {
        v[i] = v[i].min((v[i + 1] * v[i + 1] + 2.0 * FREIN.max(p[i][3] * 1.1) * ds[i + 1]).sqrt());
    }
    let mut t = vec![0f32; n];
    for i in 1..n {
        t[i] = t[i - 1] + ds[i] / ((v[i] + v[i - 1]) * 0.5).max(0.8);
    }
    let total = t[n - 1];
    let dtf = DT / FIN as f32;
    let (w0, zeta) = (7.0f32, 0.42f32);
    let (mut psi, mut om, mut roue) = (0.0f32, 0.0f32, 0.0f32);
    let mut cible_av: Option<f32> = None;
    let mut j = 0usize;
    let mut pas = Vec::with_capacity((total / DT) as usize + 2);
    let etapes = (total / dtf).ceil() as usize;
    for k in 0..=etapes {
        let tt = (k as f32 * dtf).min(total);
        while j + 2 < n && t[j + 1] <= tt {
            j += 1;
        }
        let f = ((tt - t[j]) / (t[j + 1] - t[j]).max(1e-6)).clamp(0.0, 1.0);
        let l = |a: f32, b: f32| a + (b - a) * f;
        let (x, d, vv, gl) = (l(p[j][0], p[j + 1][0]), l(p[j][1], p[j + 1][1]), l(v[j], v[j + 1]), l(g[j], g[j + 1]));
        let vv = vv * p[j + 1][5];
        let cible = l(visee[j], visee[j + 1]);
        let dcible = cible_av.map_or(0.0, |a| (cible - a) / dtf);
        cible_av = Some(cible);
        if k > 0 {
            let a = w0 * w0 * (cible - psi) + 2.0 * zeta * w0 * (dcible - om);
            om += a * dtf;
            psi += om * dtf;
            roue += vv * dtf / 4.5;
        }
        if k % FIN == 0 {
            // le point qui suit le parcours : l'essieu arrière quand elle roule (l'arrière suit, comme une vraie
            // voiture), qui glisse vers le centre quand elle dérape (l'arrière part en travers)
            let rouleur = ESSIEU * (1.0 - (gl.abs() / 0.75).min(1.0));
            let (s, c) = psi.sin_cos();
            pas.push(Pas { x: x + rouleur * c, d: d + rouleur * s, cap: psi, v: vv, roue, ..Pas::default() });
        }
    }
    // ce qui se déduit du mouvement : l'accélération, ce que chaque essieu glisse de côté, et le braquage des roues
    // avant, tournées là où l'avant va (le contre-braquage d'une glisse en vient tout seul)
    let m = pas.len();
    for i in 0..m {
        let (a, b) = (i.saturating_sub(1), (i + 1).min(m - 1));
        let dt = (b - a).max(1) as f32 * DT;
        let (vx, vd) = ((pas[b].x - pas[a].x) / dt, (pas[b].d - pas[a].d) / dt);
        let om = (pas[b].cap - pas[a].cap) / dt;
        let acc = (pas[b].v.abs() - pas[a].v.abs()) / dt;
        let p = &mut pas[i];
        let (s, c) = p.cap.sin_cos();
        let travers = -vx * s + vd * c;
        let long = vx * c + vd * s;
        let av = travers + ESSIEU * om;
        p.acc = acc;
        p.derive_ar = travers - ESSIEU * om;
        p.braque = if long.abs() > 0.5 { (av / long).atan().clamp(-0.6, 0.6) } else { 0.0 };
        p.derive_av = av - long * p.braque.tan();
    }
    Course { graine, age: 0.0, pas: pas.into(), y0 }
}

// Le modèle en voxels : les couleurs de la planche (`voiture`), une par indice.
const VIDE: u8 = 0;
const CADRE: u8 = 1;
const PNEU: u8 = 2;
const JANTE: u8 = 3;
const CHROME: u8 = 4;
const CHROME_S: u8 = 5;
const MOT: u8 = 6;
const MOT_H: u8 = 7;
const CAISSE: u8 = 8;
const CAISSE_H: u8 = 9;
const CAISSE_S: u8 = 10;
const ROUILLE: u8 = 11;
const VITRE: u8 = 12;
const VITRE_H: u8 = 13;
const CUIVRE: u8 = 14;
const CUIVRE_H: u8 = 15;
const LAMPE: u8 = 16;
const PHARE: u8 = 17;
const FEU: u8 = 18;
const PALETTE: [u32; 19] = [
    0, 0x2a2a2e, 0x18181c, 0x4a4e55, 0xd7dde2, 0x8f979f, 0x3e4348, 0x6c747c, 0x7d7468, 0xa89c8a, 0x564f47, 0x8c4a2c, 0x2b4250, 0x5d8aa0, 0xc27a3e, 0xe8a868, 0x5a5040, 0xffe08a,
    0xff5a4a,
];

/// Le rat rod en voxels, `[z][x][j]` : x de l'arrière (0) à l'avant (45), comme le dessin de la planche ; z de la base des
/// roues (0) vers le haut, la rangée `r` de la planche à z = 20 − r ; j en travers, le flanc proche (celui de la planche,
/// garée cap à droite) en haut.
struct Modele(Vec<u8>);

impl Modele {
    fn new() -> Modele {
        Modele(vec![VIDE; MH * ML * MW])
    }

    fn i(z: usize, x: usize, j: usize) -> usize {
        (z * ML + x) * MW + j
    }

    fn get(&self, z: usize, x: usize, j: usize) -> u8 {
        self.0[Self::i(z, x, j)]
    }

    fn set(&mut self, x: i32, r: i32, j: usize, c: u8) {
        let z = 20 - r;
        if (0..ML as i32).contains(&x) && (0..MH as i32).contains(&z) && j < MW {
            self.0[Self::i(z as usize, x as usize, j)] = c;
        }
    }

    /// Le travers du voxel j, depuis l'axe.
    fn travers(j: usize) -> f32 {
        j as f32 + 0.5 - MW as f32 / 2.0
    }

    /// Une boîte de la planche (x de `x0` à `x1`, rangées de `r0` à `r1`, exclus), pleine en travers de `a` à `b` depuis
    /// l'axe, des deux côtés.
    #[allow(clippy::too_many_arguments)]
    fn boite(&mut self, x0: i32, x1: i32, r0: i32, r1: i32, a: f32, b: f32, c: u8) {
        for r in r0..r1 {
            for x in x0..x1 {
                for j in 0..MW {
                    let t = Self::travers(j).abs();
                    if t >= a && t < b {
                        self.set(x, r, j, c);
                    }
                }
            }
        }
    }

    /// Repeint la peau des deux flancs en (x, r) : le voxel le plus au dehors de chaque côté.
    fn peau(&mut self, x: i32, r: i32, c: u8) {
        let z = 20 - r;
        if !(0..ML as i32).contains(&x) || !(0..MH as i32).contains(&z) {
            return;
        }
        if let Some(j) = (0..MW / 2).find(|&j| self.get(z as usize, x as usize, j) != VIDE) {
            self.set(x, r, j, c);
        }
        if let Some(j) = (MW / 2..MW).rev().find(|&j| self.get(z as usize, x as usize, j) != VIDE) {
            self.set(x, r, j, c);
        }
    }

    /// Une roue de rayon `rr` centrée en (`cx`, `cy`) de la planche, dans le travers de 6 à 9 des deux côtés, braquée de
    /// `braque` autour de son axe vertical, tournée de `angle` (ses rayons).
    fn roue(&mut self, cx: i32, cy: i32, rr: i32, braque: f32, angle: f32) {
        let (sb, cb) = braque.sin_cos();
        for cote in [-1.0f32, 1.0] {
            let centre = cote * VOIE;
            for r in cy - rr..=cy + rr {
                let dy = (r - cy) as f32;
                for x in cx - rr - 3..=cx + rr + 3 {
                    for j in 0..MW {
                        let (du, dv) = ((x - cx) as f32, Self::travers(j) - centre);
                        let (u, v) = (du * cb + dv * sb, -du * sb + dv * cb);
                        if v.abs() >= 1.5 {
                            continue;
                        }
                        let d = (u * u + dy * dy).sqrt();
                        if d > rr as f32 + 0.3 {
                            continue;
                        }
                        let c = if d <= 1.1 {
                            CHROME
                        } else if d <= rr as f32 - 1.6 {
                            // trois rayons qui tournent avec elle
                            if ((dy.atan2(u) + angle) * 3.0 / PI).rem_euclid(2.0) < 0.55 {
                                CADRE
                            } else {
                                JANTE
                            }
                        } else {
                            PNEU
                        };
                        self.set(x, r, j, c);
                    }
                }
            }
        }
    }
}

/// Le rat rod de la planche en voxels, ses roues tournées de `angle`, les avant braquées de `braque` ; phares et feux
/// allumés la nuit, les feux au freinage.
fn modele(angle: f32, braque: f32, nuit: bool, frein: bool) -> Modele {
    let mut m = Modele::new();
    // le châssis, le moteur, la boîte
    m.boite(2, 44, 14, 15, 0.0, 5.0, CADRE);
    m.boite(5, 13, 12, 14, 0.0, 5.0, CADRE);
    m.boite(26, 35, 9, 14, 0.0, 4.0, MOT);
    m.boite(26, 35, 9, 10, 0.0, 4.0, MOT_H);
    m.boite(21, 26, 11, 14, 0.0, 3.0, MOT);
    m.boite(27, 30, 8, 9, 0.0, 3.0, MOT_H);
    m.boite(31, 34, 8, 9, 0.0, 3.0, MOT_H);
    // la caisse, la cabine, le toit
    m.boite(5, 25, 8, 14, 0.0, 6.0, CAISSE);
    m.boite(3, 5, 10, 14, 0.0, 6.0, CAISSE);
    m.boite(4, 5, 9, 10, 0.0, 6.0, CAISSE);
    m.boite(7, 23, 6, 8, 0.0, 6.0, CAISSE);
    m.boite(8, 22, 5, 6, 0.0, 5.0, CAISSE_H);
    m.boite(5, 25, 8, 9, 0.0, 6.0, CAISSE_H);
    m.boite(3, 25, 13, 14, 0.0, 6.0, CAISSE_S);
    // les vitres : les deux de chaque flanc, le pare-brise devant la cabine, la lunette derrière
    for (x0, l) in [(9, 6), (16, 5)] {
        for r in 6..8 {
            for x in x0..x0 + l {
                m.peau(x, r, VITRE);
            }
        }
        m.peau(x0, 6, VITRE_H);
    }
    m.boite(22, 23, 6, 8, 0.0, 4.5, VITRE);
    m.boite(22, 23, 6, 7, 3.5, 4.5, VITRE_H);
    m.boite(7, 8, 6, 8, 0.0, 3.5, VITRE);
    // la porte, la rouille
    for r in 9..13 {
        m.peau(15, r, CAISSE_S);
    }
    for i in 0..11i64 {
        m.peau(5 + (h(i * 13 + 7) * 19.0) as i32, 9 + (h(i * 13 + 8) * 5.0) as i32, ROUILLE);
    }
    for i in 0..5i64 {
        let x = 6 + (h(i * 17 + 3) * 17.0) as i32;
        let j = (h(i * 17 + 4) * MW as f32) as usize;
        if m.get(12, x as usize, j) != VIDE {
            m.set(x, 8, j, ROUILLE);
        }
    }
    // la calandre et ses barrettes, vues de côté et de face
    m.boite(38, 41, 7, 14, 0.0, 3.0, CHROME);
    for r in [8, 10, 12] {
        m.boite(39, 40, r, r + 1, 2.0, 3.0, CADRE);
        m.boite(40, 41, r, r + 1, 0.0, 2.0, CADRE);
    }
    // le filtre et ses trois cornets, les collecteurs de cuivre, les pots
    m.boite(27, 34, 6, 8, 0.0, 2.0, CHROME);
    m.boite(27, 34, 6, 7, 0.0, 2.0, CHROME_S);
    for x in [28, 30, 32] {
        m.boite(x, x + 1, 4, 6, 0.0, 1.0, CHROME);
    }
    for i in 0..4 {
        m.boite(27 + i * 2, 28 + i * 2, 14, 16, 4.0, 5.0, CUIVRE);
    }
    m.boite(12, 28, 16, 17, 4.0, 5.0, CUIVRE);
    m.boite(11, 12, 16, 17, 4.0, 5.0, CUIVRE_H);
    m.boite(1, 4, 15, 16, 4.0, 5.0, CUIVRE);
    m.boite(0, 1, 15, 16, 4.0, 5.0, CUIVRE_H);
    // les essieux, la barre des phares, les phares, les feux
    m.boite(9, 10, 15, 16, 0.0, 6.0, CADRE);
    m.boite(37, 38, 16, 17, 0.0, 6.0, CADRE);
    m.boite(41, 42, 11, 12, 0.0, 6.0, CADRE);
    m.boite(41, 43, 9, 11, 3.0, 6.0, if nuit { PHARE } else { LAMPE });
    m.boite(3, 4, 11, 12, 4.0, 6.0, if nuit || frein { FEU } else { ROUILLE });
    // les roues, puis les ailes par-dessus : l'arrière en tôle de caisse, les cycle-cars de l'avant en noir
    m.roue(9, 15, 5, 0.0, angle);
    m.roue(37, 16, 4, braque, angle * 1.25);
    for x in 3..=15 {
        let r = (15.0 - (38.0 - ((x - 9) * (x - 9)) as f32).max(0.0).sqrt()).round() as i32;
        m.boite(x, x + 1, r, r + 1, 5.0, 9.0, CAISSE);
    }
    for x in 33..=41 {
        let r = (16.0 - (24.0 - ((x - 37) * (x - 37)) as f32).max(0.0).sqrt()).round() as i32;
        m.boite(x, x + 1, r, r + 1, 6.0, 9.0, CADRE);
    }
    m
}

/// Le sol nu de la cour en (x, y) : sous la ligne de l'herbe, là où le fond n'a rien posé devant.
fn sol_nu(bois: &[u8], c: &Cadre, ligne: i32, x: i32, y: i32) -> bool {
    x >= 0 && y >= ligne && (x as usize) < c.w && (y as usize) < c.h && bois.get(y as usize * c.w + x as usize).is_none_or(|&b| b == 0)
}

/// La voiture en couches au pas `p`, de bas en haut ; chaque pixel prend, dans sa couche, le voxel le plus proche du
/// spectateur parmi quatre profondeurs (un pixel d'écran couvre 1/K de profondeur).
/// `devant` : le masque des choses de la cour et leurs pieds (`Paysage::pieds`) ; un pixel de la voiture plus au fond que
/// le pied de la chose peinte là n'est pas posé, elle passe derrière.
fn peindre_couches(t: &mut Toile, m: &Modele, pal: &[Rgb; 19], p: &Pas, y0: f32, devant: Option<(&[u8], &[i32])>) {
    let (s, co) = p.cap.sin_cos();
    let rmax = 25.0;
    let (xa, xb) = ((p.x - rmax).floor() as i32, (p.x + rmax).ceil() as i32);
    let (dl, dw) = (ML as f32 / 2.0, MW as f32 / 2.0);
    for z in 0..MH {
        let zf = z as f32;
        let (ya, yb) = ((y0 + (p.d - rmax) * K - zf).floor() as i32, (y0 + (p.d + rmax) * K - zf).ceil() as i32);
        for sy in ya..=yb {
            for sx in xa..=xb {
                let wx = sx as f32 + 0.5 - p.x;
                let mut vu = VIDE;
                let mut sol = 0.0;
                for k in (0..4).rev() {
                    let wd = (sy as f32 + (k as f32 + 0.5) / 4.0 + zf - y0) / K - p.d;
                    let (u, v) = (wx * co + wd * s + dl, -wx * s + wd * co + dw);
                    if u < 0.0 || v < 0.0 || u >= ML as f32 || v >= MW as f32 {
                        continue;
                    }
                    let c = m.get(z, u as usize, v as usize);
                    if c != VIDE {
                        vu = c;
                        // la rangée d'écran où ce voxel touche le sol
                        sol = sy as f32 + (k as f32 + 0.5) / 4.0 + zf;
                        break;
                    }
                }
                let cache = devant.is_some_and(|(bois, pieds)| {
                    sx >= 0 && sy >= 0 && (sx as usize) < t.w && (sy as usize) < t.h && bois[sy as usize * t.w + sx as usize] == 255 && sol < pieds[sx as usize] as f32
                });
                if vu != VIDE && !cache {
                    t.poser(sx, sy, pal[vu as usize], 1.0);
                }
            }
        }
    }
}

/// Le dessous de la voiture : son ombre au sol, et la nuit la flaque de ses phares devant elle.
fn sous_la_voiture(t: &mut Toile, bois: &[u8], c: &Cadre, ligne: i32, p: &Pas, y0: f32, nuit: bool) {
    let (s, co) = p.cap.sin_cos();
    let r = if nuit { 58.0 } else { 25.0 };
    let (xa, xb) = ((p.x - r).floor() as i32, (p.x + r).ceil() as i32);
    let (ya, yb) = ((y0 + (p.d - r) * K).floor() as i32, (y0 + (p.d + r) * K).ceil() as i32);
    paliers(0);
    for sy in ya.max(ligne)..=yb {
        for sx in xa..=xb {
            if !sol_nu(bois, c, ligne, sx, sy) {
                continue;
            }
            let (wx, wd) = (sx as f32 + 0.5 - p.x, (sy as f32 + 0.5 - y0) / K - p.d);
            let (u, v) = (wx * co + wd * s, -wx * s + wd * co);
            if nuit && u > 22.0 && u < 56.0 {
                let large = 4.0 + (u - 22.0) * 0.4;
                let f = 1.0 - ((u - 38.0) / 17.0).powi(2) - (v / large).powi(2);
                if f > 0.0 {
                    t.poser(sx, sy, hex(0xf2d27a), 0.32 * f * f.sqrt());
                }
            }
            if u.abs() < 21.0 && v.abs() < 8.0 {
                t.poser(sx, sy, hex(0x283246), 0.25);
            }
        }
    }
    paliers(PALIERS);
}

/// La couleur et la vie des traces de la saison : l'herbe couchée (ou l'ornière), sa force au roulé, sa durée.
fn trace_de(se: Saison) -> (u32, f32, f32, f32) {
    match se {
        Saison::Hiver => (0x9aaecb, 0.6, 1.0, 600.0),
        Saison::Automne => (0x3f4a1e, 0.5, 0.75, 180.0),
        Saison::Printemps => (0x8fd06a, 0.4, 0.6, 120.0),
        Saison::Ete => (0xc2b46a, 0.45, 0.6, 90.0),
    }
}

/// Le bout du chemin dallé, en pixels d'art (l'hiver, la neige n'en laisse que le seuil).
fn bout_dalle(c: &Cadre, se: Saison) -> f32 {
    c.x(c.from + if se == Saison::Hiver { 6.0 } else { 13.0 })
}

/// Les traces des roues sur le sol de la cour, sous tout le reste : l'herbe couchée ou l'ornière de la saison au roulé,
/// plus marquée quand ça glisse ; sur les dalles, la gomme des glissades. Elles s'effacent avec le temps.
pub(super) fn traces(t: &mut Toile, bois: &[u8], c: &Cadre, sky: &Ciel, se: Saison, courses: &[Course]) {
    let ligne = (SOL * c.demi).ceil() as i32;
    let (w, hh) = (c.w as i32, c.h as i32 - ligne);
    if courses.is_empty() || hh <= 0 || w <= 0 || bois.len() != c.w * c.h {
        return;
    }
    let mut sillon = vec![0f32; (w * hh) as usize];
    let mut gomme = vec![0f32; (w * hh) as usize];
    let dalle = bout_dalle(c, se);
    let (couleur, force, base, vie) = trace_de(se);
    for co in courses {
        let fin = ((co.age / DT) as usize).min(co.pas.len().saturating_sub(1));
        for (i, p) in co.pas[..=fin].iter().enumerate() {
            if p.v.abs() < 1.0 {
                continue;
            }
            let age = co.age - i as f32 * DT;
            let (fs, fg) = ((1.0 - age / vie).clamp(0.0, 1.0), (1.0 - age / VIE_GOMME).clamp(0.0, 1.0));
            if fs <= 0.0 && fg <= 0.0 {
                continue;
            }
            for (u, v, derive) in [(-ESSIEU, -VOIE, p.derive_ar), (-ESSIEU, VOIE, p.derive_ar), (ESSIEU, -VOIE, p.derive_av), (ESSIEU, VOIE, p.derive_av)] {
                let (x, d) = au_sol(p, u, v);
                let glisse = (derive.abs() / 18.0).clamp(0.0, 1.0);
                let (ms, mg) = if x < dalle { (0.0, glisse * fg) } else { ((base + glisse * 0.4).min(1.0) * fs.sqrt(), 0.0) };
                let (sx, sy) = (x.floor() as i32, (co.y0 + d * K).floor() as i32 - ligne);
                if sy < 0 || sy >= hh {
                    continue;
                }
                for dx in 0..2 {
                    if (0..w).contains(&(sx + dx)) {
                        let k = (sy * w + sx + dx) as usize;
                        sillon[k] = sillon[k].max(ms);
                        gomme[k] = gomme[k].max(mg);
                    }
                }
            }
        }
    }
    let col = sky.lit(hex(couleur), 0.0);
    let (bord, noir) = (sky.lit(hex(0xffffff), 0.0), sky.lit(hex(0x1a181c), 0.0));
    let hiver = se == Saison::Hiver;
    for y in 0..hh {
        for x in 0..w {
            let k = (y * w + x) as usize;
            let (s, g) = (sillon[k], gomme[k]);
            if (s <= 0.02 && g <= 0.02) || !sol_nu(bois, c, ligne, x, y + ligne) {
                continue;
            }
            if s > 0.02 {
                t.poser(x, y + ligne, col, force * s);
                // l'hiver, la neige repoussée fait un bourrelet clair au bord de l'ornière
                if hiver && y > 0 && sillon[k - w as usize] < s * 0.4 && sol_nu(bois, c, ligne, x, y + ligne - 1) {
                    t.poser(x, y + ligne - 1, bord, 0.6 * s);
                }
            }
            if g > 0.02 {
                t.poser(x, y + ligne, noir, 0.65 * g);
            }
        }
    }
}

/// Les particules qu'une course a soulevées et qui vivent encore : derrière la voiture (`devant` faux) ou devant elle.
fn particules(t: &mut Toile, c: &Cadre, sky: &Ciel, se: Saison, co: &Course, devant: bool, d_voiture: f32) {
    let dalle = bout_dalle(c, se);
    let n = co.pas.len();
    let fin = ((co.age / DT) as isize).min(n as isize - 1);
    if fin < 0 {
        return;
    }
    let debut = (((co.age - 3.5) / DT).floor() as isize).max(0);
    let lit = |k: u32| sky.lit(hex(k), 0.0);
    let feuilles = [0xd06a22, 0xe3a63c, 0xb84818];
    let graine = co.graine as i64 * 7919;
    for i in debut..=fin {
        let p = &co.pas[i as usize];
        let a = co.age - i as f32 * DT;
        let (s, cs) = p.cap.sin_cos();
        let arriere = (-cs * p.v.signum(), -s * p.v.signum());
        // le pot : une bouffée à l'accélération, un petit souffle bleuté de loin en loin
        if i % 6 == 0 {
            let fort = p.acc > 5.0;
            if fort || i % 18 == 0 {
                let (x, d) = au_sol(p, -24.0, 4.5);
                let vie = if fort { 2.0 } else { 1.6 };
                let (xx, dd) = (x + arriere.0 * 3.0 * a, d + arriere.1 * 3.0 * a);
                if a < vie && (dd >= d_voiture) == devant {
                    let (sx, sy) = co.ecran(xx, dd, 5.0 + 4.0 * a);
                    let f = 1.0 - a / vie;
                    paliers(0);
                    t.disque(sx, sy, 1.0 + 1.5 * a, lit(if fort { 0x7c818c } else { 0x7a889e }), (if fort { 0.5 } else { 0.35 }) * f, 0.7);
                    paliers(PALIERS);
                }
            }
        }
        if i % 2 != 0 {
            continue;
        }
        for (r, cote) in [(0i64, -1.0f32), (1, 1.0)] {
            let (x0, d0) = au_sol(p, -ESSIEU - 2.0, cote * VOIE);
            let glisse = (p.derive_ar.abs() / 18.0).clamp(0.0, 1.0);
            let sur_dalle = x0 < dalle;
            let e = if sur_dalle {
                ((p.derive_ar.abs() - 5.0) / 14.0).clamp(0.0, 1.0)
            } else if se == Saison::Hiver {
                (glisse + 0.3 * p.v.abs() / CROISIERE).min(1.0)
            } else {
                (glisse * 0.9 + 0.15 * ((p.v.abs() - 20.0) / 14.0).clamp(0.0, 1.0)).min(1.0)
            };
            let sd = graine + i as i64 * 13 + r * 5;
            let nb = (e * 2.0 + h(sd)).floor() as i64;
            for k in 0..nb.min(2) {
                let q = sd * 3 + k;
                let (h1, h2, h3, h4) = (h(q * 7 + 1), h(q * 7 + 2), h(q * 7 + 3), h(q * 7 + 4));
                // jetée en arrière, un peu en travers et vers le dehors, et vers le haut
                let lat = (-s * cote, cs * cote);
                let vit = 6.0 + 10.0 * h1;
                let (vx, vd) = (arriere.0 * vit + lat.0 * (h2 - 0.3) * 12.0, arriere.1 * vit + lat.1 * (h2 - 0.3) * 12.0);
                let vz = 6.0 + 14.0 * h3;
                // (vie, pesanteur, freinage de l'air) : nappe douce (true) ou grain posé au pixel
                let (vie, g, nappe, couleur, alpha) = if sur_dalle {
                    (3.0, 0.0, true, 0xd6d6da, 0.42)
                } else {
                    match (se, k) {
                        (Saison::Hiver, 0) => (1.8, 0.0, true, 0xf6f9fc, 0.55),
                        (Saison::Hiver, _) => (1.4, 30.0, false, 0xffffff, 1.0),
                        (Saison::Automne, _) => (2.6, 14.0, false, feuilles[(h4 * 3.0) as usize % 3], 1.0),
                        (Saison::Printemps, 0) => (2.4, 8.0, false, if h4 > 0.5 { 0xf6b8d0 } else { 0xfff6e0 }, 1.0),
                        (Saison::Printemps, _) => (1.0, 60.0, false, 0x5a4630, 1.0),
                        (Saison::Ete, 0) => (2.6, 0.0, true, 0xc9ad7a, 0.38),
                        (Saison::Ete, _) => (0.8, 60.0, false, 0x8a7a5a, 1.0),
                    }
                };
                if a >= vie {
                    continue;
                }
                let f = 1.0 - a / vie;
                if nappe {
                    let (xx, dd) = (x0 + vx * 0.3 * a, d0 + vd * 0.3 * a);
                    if (dd >= d_voiture) != devant {
                        continue;
                    }
                    let (sx, sy) = co.ecran(xx, dd, 2.0 + 4.5 * a);
                    paliers(0);
                    t.disque(sx, sy, 1.5 + 2.5 * a, lit(couleur), alpha * f, 0.7);
                    paliers(PALIERS);
                    continue;
                }
                // un grain : il vole, retombe et reste au sol jusqu'à s'effacer ; les feuilles et les pétales flottent
                let flotte = matches!((se, k), (Saison::Automne, _) | (Saison::Printemps, 0));
                let frein = 1.0 - (-2.5 * a).exp();
                let (mut xx, dd) = (x0 + vx * frein / 2.5, d0 + vd * frein / 2.5);
                let z = (vz * a - 0.5 * g * a * a).max(0.0);
                if flotte {
                    xx += (a * 6.0 + h4 * 6.0).sin() * 1.5;
                }
                if (dd >= d_voiture) != devant {
                    continue;
                }
                let (sx, sy) = co.ecran(xx, dd, z);
                let fondu = (f * 3.0).min(1.0);
                if se == Saison::Automne && !sur_dalle {
                    let ang = h4 * TAU + if z > 0.0 { a * 5.0 } else { 0.0 };
                    let (ds, dc) = ang.sin_cos();
                    t.trait_((sx - dc, sy - ds * 0.5), (sx + dc, sy + ds * 0.5), 1.2, lit(couleur), fondu);
                } else {
                    t.poser(sx.floor() as i32, sy.floor() as i32, lit(couleur), alpha * fondu);
                }
            }
        }
    }
}

/// La voiture en sortie à cette image : son ombre et ses phares au sol, ce qu'elle a soulevé derrière elle, elle-même
/// en couches, puis ce qui vole devant.
pub(super) fn peindre(t: &mut Toile, bois: &[u8], pieds: &[i32], c: &Cadre, sky: &Ciel, se: Saison, co: &Course) {
    let ligne = (SOL * c.demi).ceil() as i32;
    let p = co.a(co.age);
    let nuit = sky.nuit;
    sous_la_voiture(t, bois, c, ligne, &p, co.y0, nuit);
    particules(t, c, sky, se, co, false, p.d);
    let m = modele(p.roue, p.braque, nuit, p.acc < -6.0);
    let mut pal = [[0.0f32; 3]; 19];
    for (k, q) in PALETTE.iter().enumerate() {
        pal[k] = if k as u8 == PHARE || k as u8 == FEU { hex(*q) } else { sky.lit(hex(*q), 0.0) };
    }
    peindre_couches(t, &m, &pal, &p, co.y0, (bois.len() == t.w * t.h && pieds.len() == t.w).then_some((bois, pieds)));
    particules(t, c, sky, se, co, true, p.d);
}

/// Ce qui vole encore d'une course finie (la fumée des dalles, la poussière qui retombe), la voiture garée.
pub(super) fn retombees(t: &mut Toile, c: &Cadre, sky: &Ciel, se: Saison, co: &Course) {
    if co.age >= co.duree() && co.age < co.duree() + 3.5 {
        particules(t, c, sky, se, co, true, f32::MIN);
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn cour(colonnes: i32, h: usize, demi: f32) -> (Cadre, Plan) {
        let y = super::super::super::YARD;
        let c = Cadre { left: 0, w: (colonnes as f32 * 4.5) as usize, h, cw: 4.5, demi, from: y as f32, to: (y + colonnes) as f32 };
        let plan = super::super::super::cour::Cour::fine().layout(y, y + colonnes).clone();
        (c, plan)
    }

    /// Chaque figure, dans des cours de largeurs et de hauteurs de police variées : elle part et revient à sa place, au
    /// même cap, reste dans la bande de sol (à un pixel près, devant comme au fond) et ne dure pas plus que DUREE_MAX.
    #[test]
    fn chaque_sortie_reste_dans_la_cour_et_revient_a_sa_place() {
        for (colonnes, h, demi) in [(148, 152, 4.75), (110, 152, 4.75), (190, 128, 4.0), (300, 168, 5.25)] {
            let (c, plan) = cour(colonnes, h, demi);
            let Some((bx, sol)) = place_rat_rod(&c, &plan) else { continue };
            let ligne = SOL * c.demi;
            for graine in 0..30u32 {
                let Some(co) = simuler(&c, &plan, bx, sol, graine) else { continue };
                assert!(co.duree() <= DUREE_MAX && co.duree() > 8.0, "graine {graine} : {} s", co.duree());
                let fin = co.pas.last().unwrap();
                assert!((fin.x - (bx + 23) as f32).abs() < 1.0 && fin.d.abs() < 0.5, "graine {graine} : garée en {} {}", fin.x, fin.d);
                assert!(fin.cap.rem_euclid(TAU).min(TAU - fin.cap.rem_euclid(TAU)) < 0.05, "graine {graine} : cap {}", fin.cap);
                for p in co.pas.iter() {
                    // les quatre roues au sol de la cour
                    for (u, v) in [(-ESSIEU, -VOIE), (-ESSIEU, VOIE), (ESSIEU, -VOIE), (ESSIEU, VOIE)] {
                        let (x, d) = au_sol(p, u, v);
                        let y = co.y0 + d * K;
                        assert!(y >= ligne - 1.0 && y <= c.h as f32 + 1.0, "graine {graine} : roue à y {y} (ligne {ligne}), {p:?}, sol {sol}");
                        assert!(x > -6.0 && x < c.w as f32, "graine {graine} : roue à x {x}");
                    }
                }
            }
        }
    }

    /// Les demi-tours calmes se font en manœuvre (avant, arrière, avant…), jamais en pivotant sur place ni devant le
    /// puits (user, 08-12 : « elle tourne sur elle-même… au milieu du puits ») ; la course et le slalom vont vite et
    /// font leurs demi-tours au frein à main, la caisse en travers de sa route (« qu'elle glisse… de la course »).
    /// Toutes les cours ont leurs sorties.
    #[test]
    fn les_demi_tours_en_manoeuvre_ou_au_frein_a_main() {
        for (colonnes, h, demi) in [(148, 152, 4.75), (110, 152, 4.75), (190, 128, 4.0), (300, 168, 5.25), (220, 152, 4.75)] {
            let (c, plan) = cour(colonnes, h, demi);
            let (bx, sol) = place_rat_rod(&c, &plan).expect("la voiture a sa place");
            let puits = plan.well.map(|p| (c.x(p as f32), c.x(p as f32 + 9.0)));
            for graine in 0..16u32 {
                let figure = Figure::de(graine);
                let co = simuler(&c, &plan, bx, sol, graine).unwrap_or_else(|| panic!("{colonnes} : graine {graine} sans sortie"));
                let bascules = co.pas.windows(2).filter(|w| w[0].v * w[1].v < 0.0).count();
                let pointe = co.pas.iter().map(|p| p.v.abs()).fold(0.0f32, f32::max);
                // l'angle entre la caisse et sa route, quand elle file
                let travers = co.pas.windows(2).filter(|w| w[0].v.abs() > 15.0).map(|w| {
                    let route = (w[1].d - w[0].d).atan2(w[1].x - w[0].x);
                    let e = (w[0].cap - route).rem_euclid(TAU);
                    e.min(TAU - e)
                }).fold(0.0f32, f32::max);
                let ici = format!("{colonnes} : graine {graine} {figure:?}, {:.0} s, {bascules} bascules, pointe {pointe:.0}, travers {travers:.2}", co.duree());
                match figure {
                    Figure::Boucle | Figure::Toupie => {
                        let manoeuvres = if figure == Figure::Toupie { 1 } else { 2 };
                        assert!(bascules > 2 * manoeuvres, "{ici}");
                        let devant = co.pas.iter().filter(|p| p.v.abs() < 12.0 && p.d.abs() > 3.0 && puits.is_some_and(|(a, z)| p.x + 23.0 > a && p.x - 23.0 < z)).count();
                        assert_eq!(devant, 0, "{ici} : manœuvre devant le puits");
                    }
                    Figure::Slalom | Figure::Course => {
                        assert!(pointe > 50.0 && travers > 1.2, "{ici}");
                    }
                }
                if std::env::var("RELEVE").is_ok() {
                    // quand la caisse passe en travers (le premier demi-tour)
                    let k = co.pas.iter().position(|p| (p.cap.rem_euclid(TAU) - PI / 2.0).abs() < 0.15 || (p.cap.rem_euclid(TAU) - 1.5 * PI).abs() < 0.15);
                    println!("{ici}, en travers à {:?} s", k.map(|k| k as f32 * DT));
                }
            }
        }
    }

    /// Entre deux tics du monde, la voiture avance avec l'horloge lisse (`decalage`) : peinte trente fois par seconde, elle
    /// glisse au lieu de sauter tous les 150 ms. La course rejouée est gardée, et oubliée quand la sortie s'en va.
    #[test]
    fn la_voiture_avance_entre_deux_tics() {
        use super::super::super::monde::{RatRod, SortieRod};
        let (c, plan) = cour(148, 152, 4.75);
        let rod = RatRod { sorties: vec![SortieRod { age: 40, graine: 0 }], ..RatRod::default() };
        let w = Monde { rod: Some(rod), ..Monde::default() };
        let mut vues = Vec::new();
        let a = courses(&c, &plan, &w, &mut vues, 0.0);
        let b = courses(&c, &plan, &w, &mut vues, 0.5);
        assert_eq!(vues.len(), 1, "la course est gardée");
        let (pa, pb) = (a[0].a(a[0].age), b[0].a(b[0].age));
        assert!((b[0].age - a[0].age - 0.075).abs() < 1e-4);
        assert!(pb.x > pa.x + 0.5, "elle a avancé d'un demi-tic : {} → {}", pa.x, pb.x);
        let vide = Monde { rod: Some(RatRod::default()), ..Monde::default() };
        assert!(courses(&c, &plan, &vide, &mut vues, 0.0).is_empty() && vues.is_empty());
    }
    /// Les quatre figures sortent, et chacune glisse vraiment : la caisse part en travers d'au moins 25°.
    /// Les trois figures sortent, et les demi-tours glissent vraiment : la caisse part en travers d'au moins 25°.
    #[test]
    fn les_quatre_figures_glissent() {
        let (c, plan) = cour(148, 152, 4.75);
        let (bx, sol) = place_rat_rod(&c, &plan).unwrap();
        for graine in 0..4u32 {
            let co = simuler(&c, &plan, bx, sol, graine).expect("la cour de l'appli a la place");
            let travers = co.pas.iter().map(|p| (p.derive_ar / p.v.max(1.0)).abs()).fold(0.0f32, f32::max);
            assert!(travers > 0.42, "{:?} : la caisse ne part pas en travers ({travers})", Figure::de(co.graine));
        }
    }

    /// Ce qui se tient dans la cour cache la voiture plus au fond que son pied, pas celle qui passe devant (user, 08-12 :
    /// « on est de biais… à gérer par rapport à là où c'est dessiné »).
    #[test]
    fn la_voiture_passe_derriere_ce_qui_se_tient_dans_la_cour() {
        let (w, h) = (80usize, 80usize);
        // un pilier des colonnes 35 à 44, son pied à la rangée 50
        let bois: Vec<u8> = (0..w * h).map(|i| if (35..45).contains(&(i % w)) && i / w < 50 { 255 } else { 0 }).collect();
        let pieds: Vec<i32> = (0..w).map(|x| if (35..45).contains(&x) { 50 } else { i32::MAX }).collect();
        let pal = [[200.0f32; 3]; 19];
        let peint = |d: f32| {
            let mut px = vec![0u32; w * h];
            let mut t = Toile { px: &mut px, w, h };
            let p = Pas { x: 40.0, d, ..Pas::default() };
            peindre_couches(&mut t, &modele(0.0, 0.0, false, false), &pal, &p, 30.0, Some((&bois, &pieds)));
            (0..h).filter(|y| px[y * w + 40] != 0).count()
        };
        // le dessous de la caisse touche le sol entre 30 + (d − 9) × K et 30 + (d + 9) × K : au fond (d 0, rangées 27 à
        // 33), cachée ; devant (d 80, rangées 54 à 60), vue
        assert_eq!(peint(0.0), 0, "derrière le pilier");
        assert!(peint(80.0) > 10, "devant le pilier");
    }

    /// Garée cap à droite, la voiture en couches a le flanc de la planche : sa silhouette touche la ligne du sol et
    /// monte de 17 rangées, plus le toit vu d'un peu haut.
    #[test]
    fn la_voiture_en_couches_pose_ses_roues_au_sol() {
        let (w, h) = (80usize, 60usize);
        let mut px = vec![0u32; w * h];
        let mut t = Toile { px: &mut px, w, h };
        let p = Pas { x: 40.0, ..Pas::default() };
        let pal = [[200.0f32; 3]; 19];
        let y0 = 45.0 - 8.5 * K;
        peindre_couches(&mut t, &modele(0.0, 0.0, false, false), &pal, &p, y0, None);
        let rangs: Vec<usize> = (0..h).filter(|y| (0..w).any(|x| px[y * w + x] != 0)).collect();
        assert_eq!(*rangs.last().unwrap(), 45, "le flanc proche touche le sol");
        assert!(rangs.len() >= 17 && rangs.len() <= 24, "{} rangées", rangs.len());
        let large = (0..w).filter(|x| (0..h).any(|y| px[y * w + x] != 0)).count();
        assert!((44..=48).contains(&large), "{large} colonnes");
    }
}
