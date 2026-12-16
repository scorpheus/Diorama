//! La panthère de la machine (user, 16-12 : « faire mieux pour le chat panthere du diorama ») : un léopard au pelage or,
//! la tête basse au niveau du dos, les pattes lourdes, la queue épaisse. Elle est dessinée par `tools/chat/panthere.py`,
//! au fin comme le loup et Galadriel à côté de qui elle marche, dans `pet/panthere.webp` : huit images de marche, six de
//! course, l'attente qui respire, le demi-tour, le sommeil en boule. Ici, on choisit l'image du moment, on la met à la
//! taille de la cellule et on l'éclaire ; la forge et le belvédère montrent le même animal.
//!
//! Une foulée de marche fait huit colonnes et une de course douze, ce que le cerveau la fait avancer en autant de tics
//! (une colonne par tic, deux en fuite) : une patte posée reste où elle est.

use super::atelier::{CAT_FLOOR_Y, CAT_SILL, SH};
use super::monde::{Chat, ModeChat};
use super::paysage::GRAIN;
use super::pet::{self, Case, Eclairage, ImageSprite, LumiereSprite, SpriteGpu};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

static PLANCHE: &[u8] = include_bytes!("../../pet/panthere.webp");

// la planche (panthere.py, `planche`) : des cases de 448 × 200, huit de front, à deux pixels pour un d'une cellule de 9
const CASE: (usize, usize) = (448, 200);
const COLONNES: usize = 8;
const PAR_CELLULE: f32 = 18.0;
/// le point au sol, sous le milieu du corps debout ; couchée, sous le milieu de la boule
const PIED: (f32, f32) = ((26.0 + 76.0) * 2.0, 92.0 * 2.0);
const PIED_COUCHE: f32 = (26.0 + 52.0) * 2.0;

// ses images, dans l'ordre de la planche : (la première, combien)
const MARCHE: (usize, usize) = (0, 8);
const COURSE: (usize, usize) = (8, 6);
const ARRET: (usize, usize) = (14, 16);
const CLIGNE: usize = 30; // trois images, aux temps 5 à 7 de l'attente
const OREILLE: usize = 33; // trois images, aux temps 12 à 14
const TOURNE: usize = 36; // ramassée, puis de face
const DORT: (usize, usize) = (38, 10);
const DORT_OREILLE: usize = 48; // deux images, aux deux premiers temps du souffle
const IMAGES: usize = 50;

/// Combien de tics dure chaque image du demi-tour : ramassée, de face, ramassée de l'autre côté.
const TOUR: i64 = 3;

/// Ce qu'elle montre à une image : la case, retournée ou non, et le z de son sommeil (où il en est, de 0 à 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vue {
    pub image: usize,
    /// vers la droite : la planche la dessine vers la gauche
    pub droite: bool,
    pub z: Option<f32>,
}

/// De quel côté elle allait, pour dessiner son demi-tour quand elle change de sens.
#[derive(Default)]
pub struct Suivi {
    /// le sens et l'horloge de la dernière image
    vu: Option<(bool, i64)>,
    tourne: Option<i64>,
}

impl Suivi {
    pub fn vue(&mut self, cat: &Chat, clock: i64) -> Vue {
        if cat.mode == ModeChat::Roof {
            *self = Suivi::default();
            return couchee(cat.age);
        }
        let droite = cat.dir.unwrap_or(if cat.mode == ModeChat::Flee { 1 } else { -1 }) > 0;
        match self.vu {
            // perdue de vue un moment, ou l'horloge recalée : elle est déjà tournée
            Some((avant, quand)) if (0..=2).contains(&(clock - quand)) => {
                if avant != droite {
                    self.tourne = Some(clock);
                }
            }
            _ => self.tourne = None,
        }
        self.vu = Some((droite, clock));
        match self.tourne.map(|d| clock - d) {
            Some(0) => Vue { image: TOURNE, droite: !droite, z: None },
            Some(1) => Vue { image: TOURNE + 1, droite: !droite, z: None },
            Some(k) if k < TOUR => Vue { image: TOURNE, droite, z: None },
            _ => Vue { image: debout(cat), droite, z: None },
        }
    }
}

/// L'image d'un tic debout : en marche, en fuite ou arrêtée.
fn debout(cat: &Chat) -> usize {
    let n = |(a, n): (usize, usize), k: i64| a + k.rem_euclid(n as i64) as usize;
    match cat.step.filter(|&s| s >= 0) {
        Some(s) if cat.mode == ModeChat::Flee => n(COURSE, s),
        Some(s) => n(MARCHE, s),
        // elle respire et sa queue se balance sur seize tics ; toutes les quinze secondes, l'œil se ferme deux fois et
        // l'oreille frémit une
        None => match cat.age.rem_euclid(96) {
            t @ (21..=23 | 69..=71) => CLIGNE + (t.rem_euclid(16) - 5) as usize,
            t @ 44..=46 => OREILLE + (t - 44) as usize,
            t => n(ARRET, t),
        },
    }
}

/// En boule : un souffle de trois secondes, une oreille qui frémit de temps en temps, le z qui monte.
fn couchee(age: i64) -> Vue {
    let k = age.div_euclid(2).rem_euclid(DORT.1 as i64) as usize;
    let image = if k < 2 && age.rem_euclid(180) < 4 { DORT_OREILLE + k } else { DORT.0 + k };
    Vue { image, droite: false, z: (age.rem_euclid(40) < 14).then(|| age.rem_euclid(40) as f32 / 14.0) }
}

/// Ses images à une largeur de cellule, tournées vers la gauche puis vers la droite.
pub struct Images {
    cases: Vec<[Case; 2]>,
}

impl Images {
    pub fn case(&self, v: &Vue) -> Option<&Case> {
        self.cases.get(v.image).map(|c| &c[v.droite as usize])
    }
}

fn faire(cw: i32) -> Option<Images> {
    let (w, rgba) = pet::decoder(PLANCHE)?;
    if w != COLONNES * CASE.0 || rgba.len() < w * CASE.1 * IMAGES.div_ceil(COLONNES) {
        return None;
    }
    let e = cw as f32 / PAR_CELLULE;
    let cases = pet::sur_les_coeurs((0..IMAGES).collect(), |i| {
        let (cx, cy) = (i % COLONNES * CASE.0, i / COLONNES * CASE.1);
        let g = reduire(&rgba, w, (cx, cy), (if i >= DORT.0 { PIED_COUCHE } else { PIED.0 }, PIED.1), e);
        let d = retourner(&g);
        [g, d]
    });
    Some(Images { cases })
}

/// Une case à l'échelle `e`, son point au sol sur un bord de pixel, rognée à ce qu'elle montre.
fn reduire(rgba: &[[u8; 4]], large: usize, (cx, cy): (usize, usize), pied: (f32, f32), e: f32) -> Case {
    let de = |x: usize, y: usize| rgba[(cy + y) * large + cx + x];
    let (mut x0, mut y0, mut x1, mut y1) = (CASE.0, CASE.1, 0, 0);
    for y in 0..CASE.1 {
        for x in 0..CASE.0 {
            if de(x, y)[3] > 0 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    if x0 >= x1 {
        return Case { dx: 0, dy: 0, w: 0, h: 0, px: Vec::new() };
    }
    // par axe : la première sortie (depuis le point au sol), et pour chacune ses sources et leurs poids
    let axe = |a: usize, b: usize, pied: f32, n: usize| {
        let (o0, o1) = (((a as f32 - pied) * e).floor() as i32, ((b as f32 - pied) * e).ceil() as i32);
        let large = (1.0 / e).max(1.0);
        let poids: Vec<(usize, Vec<f32>)> = (o0..o1)
            .map(|o| {
                let centre = (o as f32 + 0.5) / e + pied - 0.5;
                let (p, d) = ((centre - 2.0 * large).floor().max(0.0) as usize, ((centre + 2.0 * large).ceil() as usize).min(n - 1));
                let mut v: Vec<f32> = (p..=d).map(|s| pet::lanczos((s as f32 - centre) / large)).collect();
                let somme: f32 = v.iter().sum();
                v.iter_mut().for_each(|x| *x /= somme);
                (p, v)
            })
            .collect();
        (o0, poids)
    };
    let ((dx, px), (dy, py)) = (axe(x0, x1, pied.0, CASE.0), axe(y0, y1, pied.1, CASE.1));
    let (w, h) = (px.len(), py.len());
    let mut lignes = vec![[0.0f32; 4]; w * CASE.1];
    for y in y0..y1 {
        for (o, (a, v)) in px.iter().enumerate() {
            let mut s = [0.0f32; 4];
            for (k, p) in v.iter().enumerate() {
                let c = de(a + k, y);
                (0..4).for_each(|n| s[n] += c[n] as f32 * p);
            }
            lignes[y * w + o] = s;
        }
    }
    let mut sortie = Vec::with_capacity(w * h);
    for (a, v) in &py {
        for o in 0..w {
            let mut s = [0.0f32; 4];
            for (k, p) in v.iter().enumerate() {
                let c = lignes[(a + k) * w + o];
                (0..4).for_each(|n| s[n] += c[n] * p);
            }
            let al = s[3].round().clamp(0.0, 255.0);
            let c = |x: f32| x.round().clamp(0.0, al) as u32;
            sortie.push((al as u32) << 24 | c(s[0]) << 16 | c(s[1]) << 8 | c(s[2]));
        }
    }
    Case { dx, dy, w, h, px: sortie }
}

fn retourner(c: &Case) -> Case {
    let px = c.px.chunks_exact(c.w.max(1)).flat_map(|l| l.iter().rev().copied()).collect();
    Case { dx: -(c.dx + c.w as i32), dy: c.dy, w: c.w, h: c.h, px }
}

/// Ses images à la largeur de cellule `cw`, faites une fois ; comme les tenues des personnages (pet.rs), hors du fil qui
/// peint quand l'appli le demande : elle manque alors à quelques images, la première fois.
pub fn images(cw: i32) -> Option<Arc<Images>> {
    type Faites = Mutex<HashMap<i32, Option<Arc<Images>>>>;
    static FAITES: OnceLock<Faites> = OnceLock::new();
    let faites = FAITES.get_or_init(Default::default);
    let mut f = faites.lock().ok()?;
    if let Some(i) = f.get(&cw) {
        return i.clone();
    }
    if pet::attend() {
        drop(f);
        let i = faire(cw).map(Arc::new);
        return faites.lock().ok()?.entry(cw).or_insert(i).clone();
    }
    // `None` : un fil s'en occupe, ou la planche ne se lit pas ; jamais retentée à chaque image
    f.insert(cw, None);
    drop(f);
    let poser = move || {
        let i = faire(cw).map(Arc::new);
        if let Ok(mut f) = faites.lock() {
            f.insert(cw, i);
        }
    };
    if std::thread::Builder::new().name("forge : panthère".into()).spawn(poser).is_err() {
        poser();
    }
    faites.lock().ok()?.get(&cw).cloned().flatten()
}

/// La région de forge dont il lui faut la lumière : la gauche, le haut, la largeur, la hauteur, en pixels de forge.
pub fn emprise(cat: &Chat) -> (i32, i32, i32, i32) {
    if cat.mode == ModeChat::Roof {
        (CAT_SILL.0 - 1, CAT_SILL.1 - 3, 14, 10)
    } else {
        (cat.x - 6, CAT_FLOOR_Y - 2, 27, SH - CAT_FLOOR_Y + 2)
    }
}

/// Son point au sol dans la forge, en pixels d'écran : debout au milieu de ses quatorze colonnes, les pattes sur le sol ;
/// couchée, sur l'appui tel qu'interieur.rs le trace.
fn pied(cat: &Chat, x0: i32, cw: i32, ch: i32) -> (i32, i32) {
    let demi = ch as f32 / 2.0;
    if cat.mode == ModeChat::Roof {
        let g = GRAIN as i32;
        ((CAT_SILL.0 - x0) * cw + cw * 9 / 2, ((super::interieur::V_APPUI * demi / g as f32).round() as i32) * g)
    } else {
        ((cat.x - x0 + 7) * cw, (SH as f32 * demi - cw as f32 * 0.15).round() as i32)
    }
}

/// Le z du sommeil, net, au pixel d'art : son image (opaque) et sa taille.
pub const Z: [&str; 4] = ["zzzz", "..z.", ".z..", "zzzz"];

/// Où est le z `t`, depuis le point au sol, en pixels d'écran : il monte de l'oreille et s'écarte.
pub fn place_du_z(t: f32, cw: i32) -> (i32, i32) {
    let c = cw as f32;
    ((c * (-2.2 - 0.9 * t)).round() as i32, (c * (-5.6 - 1.7 * t)).round() as i32)
}

fn image_du_z() -> Arc<Vec<u32>> {
    static IMAGE: OnceLock<Arc<Vec<u32>>> = OnceLock::new();
    IMAGE.get_or_init(|| Arc::new(Z.iter().flat_map(|r| r.bytes().map(|c| if c == b'z' { 0xFFE8_EEF8 } else { 0 })).collect())).clone()
}

/// La panthère pour le GPU : sa case sans lumière, et sa lumière entre les pixels de forge ; puis son z.
pub fn sprites(cat: &Chat, v: &Vue, e: Option<&Eclairage>, x0: i32, cw: i32, ch: i32) -> Vec<SpriteGpu> {
    let Some(images) = images(cw) else { return Vec::new() };
    let Some(c) = images.case(v).filter(|c| c.w > 0) else { return Vec::new() };
    let (x, y) = pied(cat, x0, cw, ch);
    let lumiere = || match e {
        Some(e) => LumiereSprite::Bilineaire { x0: x0 as f32, cw: cw as f32, demi: ch as f32 / 2.0, relief: 1.0, e: e.clone() },
        None => LumiereSprite::Aucune,
    };
    let mut l = vec![SpriteGpu { image: ImageSprite::Libre(Arc::new(c.px.clone()), c.w as u32, c.h as u32, cle(v, cw)), x: x + c.dx, y: y + c.dy, grain: 1, lumiere: lumiere() }];
    if let Some(t) = v.z {
        let (dx, dy) = place_du_z(t, cw);
        l.push(SpriteGpu { image: ImageSprite::Libre(image_du_z(), 4, 4, cle(&Vue { image: usize::MAX, droite: false, z: None }, 0)), x: x + dx, y: y + dy, grain: GRAIN as i32, lumiere: lumiere() });
    }
    l
}

/// Le nom d'une image, pour toujours : le GPU garde celle qu'il a.
fn cle(v: &Vue, cw: i32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ("panthère", v.image, v.droite, cw).hash(&mut h);
    h.finish() | 1
}

/// La peint dans `pixels`, sous la lumière de la forge ; rend ce qu'elle a couvert.
#[allow(clippy::too_many_arguments)]
pub fn peindre(cat: &Chat, v: &Vue, e: Option<&Eclairage>, pixels: &mut [u32], w: usize, h: usize, x0: i32, cw: i32, ch: i32) -> Option<(i32, i32, i32, i32)> {
    let images = images(cw)?;
    let c = images.case(v)?;
    let (x, y) = pied(cat, x0, cw, ch);
    let mut couvert = pet::poser(c, x + c.dx, y + c.dy, e, 1.0, pixels, w, h, x0, cw, ch);
    if let Some(t) = v.z {
        let g = GRAIN;
        let z = image_du_z();
        let grand = Case { dx: 0, dy: 0, w: 4 * g, h: 4 * g, px: (0..16 * g * g).map(|i| z[i / (4 * g) / g * 4 + i % (4 * g) / g]).collect() };
        let (dx, dy) = place_du_z(t, cw);
        if let Some(r) = pet::poser(&grand, x + dx, y + dy, e, 1.0, pixels, w, h, x0, cw, ch) {
            couvert = Some(couvert.map_or(r, |a| (a.0.min(r.0), a.1.min(r.1), a.2.max(r.2), a.3.max(r.3))));
        }
    }
    couvert
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marche(x: i32, dir: i32, step: i64) -> Chat {
        Chat { mode: ModeChat::Walk, x, age: 5, dir: Some(dir), step: Some(step) }
    }

    /// Chaque image de la planche se lit, dans les deux sens, posée au sol et tenue dans la région dont on prend la lumière.
    #[test]
    fn toutes_ses_images_se_lisent() {
        for cw in [9, 13] {
            let t = images(cw).expect("la planche se décode");
            for image in 0..IMAGES {
                let (g, d) = (t.case(&Vue { image, droite: false, z: None }).unwrap(), t.case(&Vue { image, droite: true, z: None }).unwrap());
                assert!(g.w > 0 && g.h > 0, "image {image} vide");
                assert_eq!((g.w, g.h, g.dx + g.w as i32), (d.w, d.h, -d.dx), "image {image}");
                let bas = g.dy + g.h as i32;
                assert!((-cw..=cw / 3).contains(&bas), "image {image} : le bas à {bas}");
            }
            assert!(t.case(&Vue { image: IMAGES, droite: false, z: None }).is_none());
        }
    }

    /// Une patte posée ne glisse pas : d'une image de marche à la suivante, le sol recule d'une colonne sous elle, et les
    /// doigts de la patte qui porte restent au même endroit de l'écran, à un pixel près.
    #[test]
    fn les_pattes_posees_ne_glissent_pas() {
        let (cw, t) = (9, images(9).unwrap());
        // les appuis d'une image : les suites de pixels opaques du dernier rang plein, en colonnes de l'écran
        let appuis = |k: usize| -> Vec<(i32, i32)> {
            let c = t.case(&Vue { image: MARCHE.0 + k, droite: false, z: None }).unwrap();
            let y = (-2 - c.dy) as usize;
            let plein: Vec<bool> = c.px[y * c.w..(y + 1) * c.w].iter().map(|p| p >> 24 > 128).collect();
            let mut v = Vec::new();
            let mut i = 0;
            while i < c.w {
                let d = i;
                while i < c.w && plein[i] {
                    i += 1;
                }
                if i > d + 3 {
                    v.push((c.dx + d as i32 - k as i32 * cw, c.dx + i as i32 - k as i32 * cw));
                }
                i += 1;
            }
            v
        };
        for k in 0..7 {
            let (a, b) = (appuis(k), appuis(k + 1));
            assert!(a.iter().any(|p| b.iter().any(|q| (p.0 - q.0).abs() <= 1)), "images {k} et {} : {a:?} {b:?}", k + 1);
        }
    }

    /// Elle se retourne en trois images : ramassée, de face, ramassée de l'autre côté ; jamais quand on vient de la trouver.
    #[test]
    fn le_demi_tour_passe_de_face() {
        let mut s = Suivi::default();
        assert!(s.vue(&marche(20, -1, 3), 100).image < MARCHE.1);
        let v: Vec<(usize, bool)> = (0..4).map(|k| s.vue(&marche(21 + k, 1, 4 + k as i64), 101 + k as i64)).map(|v| (v.image, v.droite)).collect();
        assert_eq!(v[..3], [(TOURNE, false), (TOURNE + 1, false), (TOURNE, true)]);
        assert!(v[3].0 < MARCHE.1 && v[3].1);
        // trente tics sans la voir : elle est déjà tournée
        assert!(s.vue(&marche(20, -1, 9), 140).image < MARCHE.1);
    }

    /// Chaque allure joue ses images, et rien d'autre ; arrêtée, elle cligne et son oreille frémit.
    #[test]
    fn chaque_allure_joue_les_siennes() {
        let vues = |f: &dyn Fn(i64) -> Chat| -> std::collections::BTreeSet<usize> {
            let mut s = Suivi::default();
            (0..400).map(|t| s.vue(&f(t), t).image).collect()
        };
        assert_eq!(vues(&|t| marche(20, 1, t)), (0..8).collect());
        assert_eq!(vues(&|t| Chat { mode: ModeChat::Flee, ..marche(20, 1, t) }), (8..14).collect());
        assert_eq!(vues(&|t| Chat { step: None, age: t, ..marche(20, 1, 0) }), (14..36).collect());
        assert_eq!(vues(&|t| Chat { mode: ModeChat::Roof, age: t, ..marche(20, 1, 0) }), (38..50).collect());
    }

    /// Ce que coûte la panthère à une image entière, dans chaque décor : avec elle, moins sans elle.
    /// `cargo test --release banc_chat -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn banc_chat() {
        use super::super::monde::{Activite, Monde, Perso, Recadrage};
        use super::super::{Etat, SceneForge};
        use crate::scene::{Image, Scene};
        let (cw, ch) = (9u32, 20u32);
        let (w, h) = (144 * cw, 16 * ch);
        for (decor, perso) in [("forge", None), ("belvédère", Some(Perso::Galadriel))] {
            for (nom, mode) in [("sans", None), ("marche", Some(ModeChat::Walk)), ("dort", Some(ModeChat::Roof))] {
                let mut sf = SceneForge::new();
                let mut px = vec![0u32; (w * h) as usize];
                let mut t = Vec::new();
                for k in 0..600i64 {
                    let cat = mode.clone().map(|mode| Chat { mode, x: 20 + (k % 40) as i32, age: k, dir: Some(1), step: Some(k) });
                    let monde = Monde { perso, hour: 11.0, month: 7, day: 28, clock: 400 + k, x: -12, cat, ..Monde::default() };
                    sf.recevoir(Etat { recadrage: Recadrage::Full, extra: 72, lit: true, activite: Activite::Idle, tick: k, monde });
                    let d = std::time::Instant::now();
                    sf.peindre(&mut Image { pixels: &mut px, w, h, cellule: (cw, ch) }, 0.15, k == 0);
                    t.push(d.elapsed().as_secs_f64() * 1000.0);
                }
                let mut t = t.split_off(100);
                t.sort_by(f64::total_cmp);
                println!("{decor} {nom} : médiane {:.3} ms, 95 % {:.3} ms", t[t.len() / 2], t[t.len() * 95 / 100]);
            }
        }
    }
}
