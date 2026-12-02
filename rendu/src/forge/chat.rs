//! La panthère de la forge au pixel d'art de la cour (user, 03-11 : « le chat panthère aurait bien besoin d'être à
//! jour », puis « pixel art fin »). Elle remplace le dessin en lettres d'atelier.rs quand les personnages se
//! peignent au pixel (`pet`) : à la même place, de la même taille (14 × 7 pixels de forge debout, 9 × 5 roulée
//! sur l'appui), mais tracée en formes au pixel d'art de 4 pixels d'écran (`paysage::GRAIN`) : la tête et ses
//! oreilles, le museau crème, le poitrail, le corps, la croupe, quatre pattes qui marchent l'amble du chat (la
//! patte arrière, puis l'avant du même côté), la longue queue qui pend et remonte du bout. Puis les couleurs :
//! l'or éclairé sur le dos, ombré dessous, le ventre crème, les rosettes, l'œil vert ; et le contour sombre du
//! pixel art. Enfin la lumière de la forge, comme sur les personnages (`pet::Eclairage`).

use super::atelier::{CAT_FLOOR_Y, CAT_SILL};
use super::monde::{Chat, ModeChat};
use super::paysage::GRAIN;
use super::pet::{Eclairage, ImageSprite, LumiereSprite, SpriteGpu};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::f32::consts::PI;

/// Où elle se tient, en pixels de forge : la gauche, le haut, la largeur, la hauteur ; le bas est le sol (ou
/// l'appui, roulée).
pub fn emprise(cat: &Chat) -> (i32, i32, i32, i32) {
    if cat.mode == ModeChat::Roof {
        // l'appui sous l'ancien dessin (cinq rangées dès CAT_SILL.1) ; trois de plus au-dessus pour le z
        (CAT_SILL.0, CAT_SILL.1 - 3, 11, 8)
    } else {
        (cat.x, CAT_FLOOR_Y, 14, 7)
    }
}

const VIDE: u8 = 0;
const POIL: u8 = 1;
const LOIN: u8 = 2; // les pattes de l'autre côté, plus sombres
const CREME: u8 = 3;
const QUEUE: u8 = 4;
const PATTE: u8 = 5; // les pattes de ce côté : de l'or, pas le crème du ventre
const TETE: u8 = 6;

/// De l'avant à l'arrière : la partie de derrière prend le trait sombre là où celle de devant la touche (le pixel
/// art cerne chaque partie, pas seulement la silhouette). Roulée, la queue passe devant tout.
fn profondeur(f: u8, dort: bool) -> u8 {
    match (f, dort) {
        (QUEUE, true) => 0,
        (PATTE, _) => 1,
        (TETE | CREME, _) => 2,
        (POIL, _) => 3,
        (QUEUE, false) => 4,
        _ => 5,
    }
}

fn hex(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32]
}

fn hache(n: i64) -> f32 {
    let x = (n.wrapping_mul(0x9E37_79B9) ^ (n >> 7)).wrapping_mul(0x85EB_CA6B) as u64;
    ((x >> 11) & 0xFFFF) as f32 / 65535.0
}

fn ell(u: f32, v: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> bool {
    let (a, b) = ((u - cx) / rx, (v - cy) / ry);
    a * a + b * b <= 1.0
}

fn capsule(u: f32, v: f32, a: (f32, f32), b: (f32, f32), r: f32) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((u - a.0) * dx + (v - a.1) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    let (px, py) = (a.0 + dx * t - u, a.1 + dy * t - v);
    px * px + py * py <= r * r
}

fn tri(u: f32, v: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let s = |p: (f32, f32), q: (f32, f32)| (q.0 - p.0) * (v - p.1) - (q.1 - p.1) * (u - p.0);
    let (d1, d2, d3) = (s(a, b), s(b, c), s(c, a));
    !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
}

fn bezier(p: [(f32, f32); 4], t: f32) -> (f32, f32) {
    let m = 1.0 - t;
    let (a, b, c, d) = (m * m * m, 3.0 * m * m * t, 3.0 * m * t * t, t * t * t);
    (a * p[0].0 + b * p[1].0 + c * p[2].0 + d * p[3].0, a * p[0].1 + b * p[1].1 + c * p[2].1 + d * p[3].1)
}

/// Une queue : des capsules le long d'une courbe, de plus en plus fines.
fn le_long(u: f32, v: f32, p: [(f32, f32); 4], r0: f32, r1: f32) -> bool {
    let n = 14;
    let mut avant = p[0];
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let q = bezier(p, t);
        if capsule(u, v, avant, q, r0 + (r1 - r0) * t) {
            return true;
        }
        avant = q;
    }
    false
}

/// Ce qu'il y a en (u, v), en pixels de forge dans son emprise, tournée vers la gauche : debout ou en marche.
/// `phase` : le pas, en tours ; `None`, arrêtée. `ondule` : où en est la queue, de −1 à 1.
fn debout(u: f32, v: f32, phase: Option<f32>, ondule: f32) -> u8 {
    let sol = 7.0;
    let marche = phase.is_some();
    let ph = phase.unwrap_or(0.0);
    let hoche = if marche { (ph * 4.0 * PI).sin() * 0.08 } else { 0.0 };
    // les pattes : (hanche, décalage dans le pas, avant ?, de l'autre côté ?)
    let pattes = [((5.2, 4.1), 0.75, true, true), ((10.9, 3.9), 0.5, false, true), ((4.5, 4.2), 0.25, true, false), ((10.2, 3.9), 0.0, false, false)];
    // 1 : l'épaule ou la cuisse, fondue dans le corps ; 2 : la patte qui en descend
    let patte = |loin: bool| -> u8 {
        for &(hanche, dec, avant, cote) in &pattes {
            if cote != loin {
                continue;
            }
            let a = (ph + dec) * 2.0 * PI;
            let (balance, leve) = if marche { (a.sin() * 0.34, a.cos().max(0.0) * 0.5) } else { (0.0, 0.0) };
            let l = sol - hanche.1;
            let pied = (hanche.0 - balance.sin() * l, sol - 0.25 - leve);
            let (haut, bas) = if avant {
                (ell(u, v, hanche.0, hanche.1 - 0.15, 0.6, 0.8), capsule(u, v, hanche, pied, 0.34))
            } else {
                // la cuisse, le jarret en arrière, puis le canon jusqu'au pied
                let jarret = ((hanche.0 + pied.0) * 0.5 + 0.55, hanche.1 + l * 0.55 - leve * 0.5);
                (ell(u, v, hanche.0 - 0.1, hanche.1, 0.95, 1.1), capsule(u, v, hanche, jarret, 0.55) || capsule(u, v, jarret, pied, 0.36))
            };
            // dans le corps, la patte n'est que du corps : elle ne se cerne qu'en dessous
            if (bas && v > 4.75) || ell(u, v, pied.0 - 0.15, pied.1, 0.48, 0.25) {
                return 2;
            }
            if haut || bas {
                return 1;
            }
        }
        0
    };
    match patte(false) {
        2 => return PATTE,
        1 => return POIL,
        _ => {}
    }
    // la tête, ses oreilles, le museau
    let (tv, tu) = (hoche, 0.0);
    if ell(u, v, 1.15 + tu, 3.05 + tv, 0.95, 0.7) || ell(u, v, 1.6 + tu, 3.45 + tv, 0.8, 0.45) {
        return CREME;
    }
    if ell(u, v, 2.4 + tu, 2.5 + tv, 1.45, 1.3)
        || tri(u, v, (1.7, 1.7 + tv), (2.0, 0.45 + tv), (2.75, 1.4 + tv))
        || tri(u, v, (2.8, 1.4 + tv), (3.35, 0.5 + tv), (3.75, 1.75 + tv))
    {
        return TETE;
    }
    // le cou, le poitrail, le corps, la croupe
    if capsule(u, v, (2.9, 2.9 + tv), (4.4, 3.3), 1.1) || ell(u, v, 4.4, 3.7, 1.7, 1.45) || ell(u, v, 7.5, 3.55, 4.2, 1.4) || ell(u, v, 10.6, 3.5, 1.55, 1.55) {
        return POIL;
    }
    // la queue : elle pend, et son bout remonte ; elle ondule
    let q = [(11.7, 3.0), (13.3, 3.1), (13.7 + ondule * 0.15, 6.2), (12.9 + ondule * 0.4, 5.3 - ondule * 0.2)];
    if le_long(u, v, q, 0.42, 0.3) {
        return QUEUE;
    }
    // de l'autre côté, seule la patte dépasse sous le corps : sa cuisse n'ajouterait que des traits
    if patte(true) == 2 {
        return LOIN;
    }
    VIDE
}

/// Roulée en boule sur l'appui (l'emprise de 11 × 8, l'appui en bas) : elle respire.
fn roulee(u: f32, v: f32, souffle: f32) -> u8 {
    let souffle = 0.1 * souffle;
    // la tête posée sur les pattes de devant, le museau crème, deux oreilles
    if ell(u, v, 1.0, 6.55, 0.7, 0.5) {
        return CREME;
    }
    if ell(u, v, 2.0, 6.0, 1.35, 1.15) || tri(u, v, (1.1, 5.3), (1.35, 4.05), (2.15, 5.0)) || tri(u, v, (2.2, 4.95), (2.95, 4.0), (3.25, 5.3)) {
        return TETE;
    }
    // la queue ramenée devant, jusque sous le menton
    if le_long(u, v, [(8.9, 7.0), (10.3, 8.1), (5.5, 8.35), (2.6, 7.8)], 0.42, 0.3) {
        return QUEUE;
    }
    // la patte de devant, repliée sous la tête
    if ell(u, v, 3.0, 7.55, 1.1, 0.42) {
        return PATTE;
    }
    // le dos rond, qui respire ; la croupe
    if ell(u, v, 5.6, 6.5 - souffle, 3.3, 1.55 + souffle) || ell(u, v, 8.0, 6.6, 1.6, 1.45) {
        return POIL;
    }
    VIDE
}

/// La peint, au pixel d'art, en pixels d'écran ; `x0` la première colonne de forge montrée. Rend ce qu'elle a
/// couvert.
#[allow(clippy::too_many_arguments)]
/// Une pose du chat sans lumière (Völund, CHANTIER_DIORAMA_GPU.md, étape 1) : ses couleurs au pixel d'art, `nx` ×
/// `ny`, la hauteur `haut` de son premier rang dans l'emprise (en pixels de forge), son dernier rang peint, et son image
/// pour le GPU (opaque, 0 où elle n'est pas) que `cle` nomme.
pub struct Pose {
    nx: usize,
    ny: usize,
    haut: f32,
    bas: Option<usize>,
    col: Vec<Option<[f32; 3]>>,
    image: Arc<Vec<u32>>,
    cle: u64,
}

/// La pose du chat à ce tic, déjà faite si elle l'a été : la queue et le souffle au huitième de leur course (ses
/// formes ne bougent qu'au pixel d'art), le pas modulo 4 (les jambes et la tête n'en lisent que des sinus d'un tour), le
/// z qui monte. Le processeur la refaisait à chaque tic, rosettes comprises (0,28 ms, la capture Tracy du 02-12).
fn pose(cat: &Chat, cw: i32, ch: i32) -> Arc<Pose> {
    use std::hash::{Hash, Hasher};
    let dort = cat.mode == ModeChat::Roof;
    let droite = !dort && cat.dir.unwrap_or(if cat.mode == ModeChat::Flee { 1 } else { -1 }) > 0;
    let pas = match cat.step {
        Some(s) if s >= 0 => Some(s.rem_euclid(4)),
        _ => None,
    };
    let age = cat.age as f32;
    let huitieme = |x: f32| (x * 8.0).round() / 8.0;
    let ondule = if dort { 0.0 } else { huitieme((age * if pas.is_some() { 0.5 } else { 0.18 }).sin()) };
    let souffle = if dort { huitieme((age * 0.35).sin()) } else { 0.0 };
    let z = if dort && cat.age % 40 < 12 { cat.age % 40 } else { -1 };
    let (_, _, ew, eh) = emprise(cat);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (dort, droite, pas, ondule.to_bits(), souffle.to_bits(), z, cw, ch, ew, eh).hash(&mut h);
    let cle = h.finish() | 1;
    static POSES: OnceLock<Mutex<HashMap<u64, Arc<Pose>>>> = OnceLock::new();
    let poses = POSES.get_or_init(Default::default);
    if let Some(p) = poses.lock().ok().and_then(|m| m.get(&cle).cloned()) {
        return p;
    }
    let p = Arc::new(faire_pose(cat, cw, ch, pas, ondule, souffle, cle));
    // toutes les poses tiennent : endormi, 17 souffles × 13 « z » ; éveillé, 2 sens × 5 pas × 17 ondulations (à 64, le
    // cache se vidait en boucle et la pose se refaisait à chaque tic, 87 µs ; CHANTIER_DIORAMA_GPU.md, étape 3)
    if let Ok(mut m) = poses.lock() {
        if m.len() >= 512 {
            m.clear();
        }
        m.insert(cle, p.clone());
    }
    p
}

fn faire_pose(cat: &Chat, cw: i32, ch: i32, pas: Option<i64>, ondule: f32, souffle: f32, cle: u64) -> Pose {
    let (_, _, ew, eh) = emprise(cat);
    let g = GRAIN as f32;
    let (cwf, demi) = (cw as f32, ch as f32 / 2.0);
    let (nx, ny) = ((ew as f32 * cwf / g).ceil() as usize, (eh as f32 * demi / g).ceil() as usize);
    let dort = cat.mode == ModeChat::Roof;
    let droite = !dort && cat.dir.unwrap_or(if cat.mode == ModeChat::Flee { 1 } else { -1 }) > 0;
    let phase = pas.map(|s| s as f32 / 4.0);
    // la silhouette, pixel d'art par pixel d'art (le bas aligné sur le sol)
    let haut = eh as f32 - ny as f32 * g / demi;
    let mut forme = vec![VIDE; nx * ny];
    for ay in 0..ny {
        let v = haut + (ay as f32 + 0.5) * g / demi;
        for ax in 0..nx {
            let mut u = (ax as f32 + 0.5) * g / cwf;
            if droite {
                u = ew as f32 - u;
            }
            forme[ay * nx + ax] = if dort { roulee(u, v, souffle) } else { debout(u, v, phase, ondule) };
        }
    }
    let a = |x: i32, y: i32| if x < 0 || y < 0 || x >= nx as i32 || y >= ny as i32 { VIDE } else { forme[y as usize * nx + x as usize] };
    // les couleurs, avant la lumière
    let (or, clair, ombre, loin) = (hex(0xc99a3c), hex(0xe8c272), hex(0x9a6e24), hex(0x9a7428));
    let (creme, creme_ombre) = (hex(0xf2dea6), hex(0xcfb27a));
    let (pale, pale_ombre) = (hex(0xe4c47e), hex(0xb89450)); // le ventre, d'un or pâle
    let (tache, coeur, cerne) = (hex(0x3a2410), hex(0xa87428), hex(0x24140a));
    let mut col: Vec<Option<[f32; 3]>> = vec![None; nx * ny];
    for ay in 0..ny as i32 {
        let v = haut + (ay as f32 + 0.5) * g / demi;
        for ax in 0..nx as i32 {
            let f = a(ax, ay);
            let i = ay as usize * nx + ax as usize;
            if f == VIDE {
                // le contour du pixel art, d'un pixel autour
                if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| a(ax + dx, ay + dy) != VIDE) {
                    col[i] = Some(cerne);
                }
                continue;
            }
            // les rosettes suivent le corps (en coordonnées de dessin, tournées avec lui)
            let sx = if droite { nx as i32 - 1 - ax } else { ax };
            let (dessus, dessous) = (a(ax, ay - 1) == VIDE, a(ax, ay + 1) == VIDE);
            // au grain fin, le modelé tient sur deux pixels d'art : le dos éclairé, le flanc ombré (sur un seul, elle
            // paraissait découpée à plat)
            let epais = if GRAIN <= 2 { 2 } else { 1 };
            let dessus_l = (1..=epais).any(|k| a(ax, ay - k) == VIDE);
            let dessous_l = (1..=epais).any(|k| a(ax, ay + k) == VIDE);
            let ventre = !dort && v > 4.3 && f == POIL && {
                let u = (sx as f32 + 0.5) * g / cwf;
                u > 3.0 && u < 11.5
            };
            let mut c = match f {
                CREME => {
                    if dessous {
                        creme_ombre
                    } else {
                        creme
                    }
                }
                LOIN => loin,
                PATTE if dessous => ombre,
                PATTE => or,
                _ if ventre => {
                    if dessous {
                        pale_ombre
                    } else {
                        pale
                    }
                }
                _ if dessus => clair,
                _ if dessous => ombre,
                _ if dessus_l => hex(0xdcb35a),
                _ if dessous_l => hex(0xb08232),
                _ => or,
            };
            if f != CREME && !ventre && !dessus {
                // des rosettes semées : taille calée sur l'écran (8 × 6 à GRAIN 2, 4 × 3 à GRAIN 4), une sur cinq manque ;
                // sur le corps un anneau ouvert au cœur ambré, ailleurs (tête, pattes, queue) une petite tache
                let petite = f == LOIN || f == QUEUE || f == PATTE || (!dort && (sx as f32 + 0.5) * g / cwf < 3.8);
                let fin = GRAIN <= 2;
                let (gx, gy) = if fin { (8, 6) } else { (4, 3) };
                let (cx, cy) = (sx.div_euclid(gx), ay.div_euclid(gy));
                for (kx, ky) in [(cx, cy), (cx - 1, cy), (cx, cy - 1), (cx - 1, cy - 1)] {
                    let n = (kx * 7919 + ky * 104729) as i64;
                    if hache(n) < 0.2 {
                        continue;
                    }
                    let (ox, oy) = (kx * gx + (hache(n + 1) * gx as f32) as i32, ky * gy + (hache(n + 2) * gy as f32) as i32);
                    let (dx, dy) = (sx - ox, ay - oy);
                    if petite {
                        if dx == 0 && dy == 0 || (fin && dx == 1 && dy == 0) {
                            c = tache;
                        }
                    } else if fin {
                        // en 2×2 : un cœur ambré de 2×2 cerné d'un croissant brun ouvert d'un côté
                        let ouverture = (hache(n + 3) * 4.0) as i32;
                        if (0..=1).contains(&dx) && (0..=1).contains(&dy) {
                            c = coeur;
                        } else if (-1..=2).contains(&dx) && (-1..=2).contains(&dy) {
                            let coin = (dx == -1 || dx == 2) && (dy == -1 || dy == 2);
                            let ouvert = match ouverture {
                                0 => dy == -1,
                                1 => dx == 2,
                                2 => dy == 2,
                                _ => dx == -1,
                            };
                            if !coin && !ouvert {
                                c = tache;
                            }
                        }
                    } else {
                        // l'anneau : quatre à six pixels autour du cœur, un ou deux qui manquent
                        let trou = (hache(n + 3) * 6.0) as i32;
                        let anneau = [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (-1, 1)];
                        let large = hache(n + 4) > 0.5;
                        for (j, &(ax2, ay2)) in anneau.iter().enumerate().take(if large { 6 } else { 4 }) {
                            if j as i32 != trou && dx == ax2 && dy == ay2 {
                                c = tache;
                            }
                        }
                        if dx == 0 && dy == 0 {
                            c = coeur;
                        }
                    }
                }
            }
            // le trait entre les parties : celle de derrière le prend
            let p = profondeur(f, dort);
            if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                let q = a(ax + dx, ay + dy);
                q != VIDE && profondeur(q, dort) < p && !(q == CREME && f == TETE) && !(q == TETE && f == CREME)
            }) {
                c = cerne;
            }
            col[i] = Some(c);
        }
    }
    // l'œil vert et la pupille, le nez, le dedans des oreilles ; roulée, l'œil fermé et le z qui monte
    let pixel = |u: f32, v: f32| -> (i32, i32) {
        let u = if droite { ew as f32 - u } else { u };
        ((u * cwf / g).floor() as i32, ((v - haut) * demi / g).floor() as i32)
    };
    let mut pose = |p: (i32, i32), c: [f32; 3]| {
        if p.0 >= 0 && p.1 >= 0 && (p.0 as usize) < nx && (p.1 as usize) < ny {
            col[p.1 as usize * nx + p.0 as usize] = Some(c);
        }
    };
    let devant = if droite { 1 } else { -1 };
    let fin = GRAIN <= 2;
    if dort {
        let o = pixel(1.75, 5.85);
        for d in 0..=if fin { 2 } else { 1 } {
            pose((o.0 - d * devant, o.1), cerne);
        }
        let nez = pixel(0.35, 6.45);
        pose(nez, hex(0x3a1c12));
        if fin {
            pose((nez.0 - devant, nez.1), hex(0x3a1c12));
        }
        if cat.age % 40 < 12 {
            let k = (cat.age % 40) as f32 / 12.0;
            let z = pixel(8.8 + k * 0.6, 3.6 - k * 2.2);
            if fin {
                for (dx, dy) in [
                    (0, 0), (1, 0), (2, 0), (3, 0),
                    (2, 1),
                    (1, 2),
                    (0, 3), (1, 3), (2, 3), (3, 3),
                ] {
                    pose((z.0 + dx, z.1 + dy), hex(0xe8eef8));
                }
            } else {
                for (dx, dy) in [(0, 0), (1, 0), (2, 0), (1, 1), (0, 2), (1, 2), (2, 2)] {
                    pose((z.0 + dx, z.1 + dy), hex(0xe8eef8));
                }
            }
        }
    } else {
        let hoche = phase.map_or(0.0, |p| (p * 4.0 * PI).sin() * 0.08);
        let o = pixel(1.85, 2.35 + hoche);
        if fin {
            // œil félin en 2×2 : iris émeraude, pupille fendue vers l'avant, cil sombre dessus
            pose(o, hex(0x8ae04a));
            pose((o.0 - devant, o.1), hex(0xd4ff8a));
            pose((o.0, o.1 + 1), hex(0x6ac838));
            pose((o.0 + devant, o.1), hex(0x101010));
            pose((o.0 + devant, o.1 + 1), hex(0x101010));
            for d in -1..=1 {
                pose((o.0 + d, o.1 - 1), cerne);
            }
            let nez = pixel(0.35, 2.9 + hoche);
            pose(nez, hex(0x3a1c12));
            pose((nez.0 - devant, nez.1), hex(0x3a1c12));
            for &(eu, ev) in &[(2.15, 1.25), (3.3, 1.3)] {
                let ep = pixel(eu, ev + hoche);
                pose(ep, hex(0xd08a6a));
                pose((ep.0, ep.1 + 1), hex(0xb87256));
            }
        } else {
            pose(o, hex(0x8ae04a));
            pose((o.0 - devant, o.1), hex(0x101010));
            pose((o.0, o.1 - 1), cerne);
            pose((o.0 - devant, o.1 - 1), cerne);
            pose(pixel(0.3, 2.9 + hoche), hex(0x3a1c12));
            pose(pixel(2.15, 1.25 + hoche), hex(0xd08a6a));
            pose(pixel(3.3, 1.3 + hoche), hex(0xd08a6a));
        }
    }
    let bas = (0..ny).rev().find(|&ay| (0..nx).any(|ax| col[ay * nx + ax].is_some()));
    let image = col.iter().map(|c| c.map_or(0, |c| 0xFF00_0000 | (c[0].clamp(0.0, 255.0) as u32) << 16 | (c[1].clamp(0.0, 255.0) as u32) << 8 | c[2].clamp(0.0, 255.0) as u32)).collect();
    Pose { nx, ny, haut, bas, col, image: Arc::new(image), cle }
}

/// Le haut de la pose en pixels de l'image : roulée, son dernier rang peint (le trait compris) se pose sur l'appui tel
/// qu'interieur.rs le trace, au pixel près (user, 13-11 : « elle semble être 1 pixel au-dessus du bord ») ; debout, le
/// bas sur le sol.
fn dessus(p: &Pose, dort: bool, ey: i32, demi: f32) -> i32 {
    let g = GRAIN as i32;
    match p.bas.filter(|_| dort) {
        Some(bas) => ((super::interieur::V_APPUI * demi / g as f32).round() as i32) * g - (bas as i32 + 1) * g,
        None => (ey as f32 * demi + p.haut * demi).round() as i32,
    }
}

/// Le chat pour le GPU : sa pose sans lumière, posée comme `peindre` la pose, et sa lumière au pixel de forge.
pub fn sprite(cat: &Chat, e: Option<&Eclairage>, x0: i32, cw: i32, ch: i32) -> Option<SpriteGpu> {
    let p = pose(cat, cw, ch);
    if p.nx == 0 || p.ny == 0 {
        return None;
    }
    let (ex, ey, _, _) = emprise(cat);
    let (cwf, demi) = (cw as f32, ch as f32 / 2.0);
    let g = GRAIN as i32;
    let dort = cat.mode == ModeChat::Roof;
    let lumiere = match e {
        Some(e) => LumiereSprite::Proche { a: (ex - e.x0) as f32, b: ey as f32 + p.haut - e.y0 as f32, pas: (g as f32 / cwf, g as f32 / demi), e: e.clone() },
        None => LumiereSprite::Aucune,
    };
    Some(SpriteGpu { image: ImageSprite::Libre(p.image.clone(), p.nx as u32, p.ny as u32, p.cle), x: (ex - x0) * cw, y: dessus(&p, dort, ey, demi), grain: g, lumiere })
}

pub fn peindre(cat: &Chat, e: Option<&Eclairage>, pixels: &mut [u32], w: usize, h: usize, x0: i32, cw: i32, ch: i32) -> Option<(i32, i32, i32, i32)> {
    let p = pose(cat, cw, ch);
    let (nx, ny, haut, col) = (p.nx, p.ny, p.haut, &p.col);
    let (ex, ey, _, _) = emprise(cat);
    let (cwf, demi) = (cw as f32, ch as f32 / 2.0);
    let dort = cat.mode == ModeChat::Roof;
    // posée en pixels d'écran sous la lumière de la forge, lue au pixel de forge
    let gauche = (ex - x0) * cw;
    let g = GRAIN as i32;
    let dessus = dessus(&p, dort, ey, demi);
    let mut couvert: Option<(i32, i32, i32, i32)> = None;
    for ay in 0..ny {
        for ax in 0..nx {
            let Some(c) = col[ay * nx + ax] else { continue };
            let (sx, sy) = (gauche + ax as i32 * g, dessus + ay as i32 * g);
            let k = e.map_or([1.0; 3], |e| {
                let fx = (ex as f32 + (ax as f32 + 0.5) * g as f32 / cwf).floor() as i32 - e.x0;
                let fy = (ey as f32 + haut + (ay as f32 + 0.5) * g as f32 / demi).floor() as i32 - e.y0;
                e.k[(fy.clamp(0, e.h - 1) * e.w + fx.clamp(0, e.w - 1)) as usize]
            });
            let p = 0xFF00_0000 | ((c[0] * k[0]).clamp(0.0, 255.0) as u32) << 16 | ((c[1] * k[1]).clamp(0.0, 255.0) as u32) << 8 | (c[2] * k[2]).clamp(0.0, 255.0) as u32;
            let (x1, y1) = ((sx + g).min(w as i32), (sy + g).min(h as i32));
            for y in sy.max(0)..y1 {
                for x in sx.max(0)..x1 {
                    pixels[y as usize * w + x as usize] = p;
                }
            }
            if sx.max(0) < x1 && sy.max(0) < y1 {
                couvert = Some(couvert.map_or((sx.max(0), sy.max(0), x1, y1), |z| (z.0.min(sx.max(0)), z.1.min(sy.max(0)), z.2.max(x1), z.3.max(y1))));
            }
        }
    }
    couvert
}
