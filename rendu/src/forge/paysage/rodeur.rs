//! Le rôdeur, hommage à Frank Miller (mort le 6 décembre 2026 ; user, 08-12 : « le petit personnage noir et blanc
//! avec l'écharpe rouge… que tu vas faire avancer… la journée, dans n'importe quel moment »).
//!
//! Une silhouette de *Sin City* : chapeau mou, profil éclairé sous le bord, l'œil qui luit, col relevé, long trench
//! noir cerné de blanc, et pour seule couleur une écharpe rouge qui flotte derrière lui. Ni la lumière du jour ni la
//! nuit ne le teintent : il reste à l'encre, noir et blanc purs, sur la cour en couleurs.
//!
//! Toutes les quatorze minutes environ, il traverse la cour d'un bord à l'autre, une fois dans un sens, la fois suivante
//! dans l'autre. Devant le puits (ou l'arbre, sans puits), il s'arrête, allume une cigarette à l'allumette, tire
//! quelques bouffées, puis repart, la braise au bec. Il ne vient pas pendant que le rat rod fait sa course.
//! Dessiné à la main en lettres, un pixel d'art par lettre, tourné vers la droite (retourné pour aller à gauche).

use super::*;

/// La largeur et la hauteur du rôdeur, en pixels d'art.
const L: usize = 18;
const H: usize = 31;

/// Chapeau, visage sous le bord, col relevé, écharpe, manteau jusqu'au genou (rangées 0 à 22). Le manteau tombe droit
/// devant et s'évase vers l'arrière seulement (user, 08-12 : la marche faisait « comme une forme de X »).
const HAUT: [&str; 23] = [
    "........kkkkk.....",
    ".......kkkkkkk....",
    ".......kkkkkkk....",
    ".....kkkkkkkkkkkw.",
    ".......kkkkkkw....",
    ".......kkkwkkww...",
    "......kkkkkkw.....",
    "......kkkkkww.....",
    "......kkkkkkk.....",
    ".....kkkRRRRRk....",
    "....kkkRRRRrRkk...",
    "...wkkkkkRRkkkkw..",
    "...wkkkkkkkkkkkw..",
    "...wkkkkkkkkkkkw..",
    "....wkkkkkkkkkkw..",
    "....wkkkkkkkkkkw..",
    "....wkkkkkkwkkkw..",
    "....wkkkkkkkkkkw..",
    "....wkkkkkkkkkkw..",
    "...wkkkkkkkkkkkw..",
    "...wkkkkkkkkkkkw..",
    "..wkkkkkkkkkkkkw..",
    "..kkkkkkkkkkkkkk..",
];

/// Les jambes sous le manteau (rangées 23 à 30), dessinées à la main, huit images par cycle : contact, charge, passage,
/// poussée, pour une jambe puis pour l'autre. La proche porte le liseré blanc et la semelle blanche, la lointaine est
/// toute noire.
const JAMBES: [[&str; 8]; 8] = [
    // contact : la proche devant, talon posé ; la lointaine derrière, sur la pointe
    [
        ".......kkkw.......",
        "......kk.kkw......",
        "......kk..kkw.....",
        ".....kk...kkw.....",
        ".....kk....kkw....",
        "....kk.....kkw....",
        "...kkk.....kkkkw..",
        "....kkk....wwwww..",
    ],
    // charge : la proche plie, la lointaine décolle
    [
        ".......kkkw.......",
        "......kk.kkw......",
        "......kk..kkw.....",
        ".....kkk..kkw.....",
        "....kkk...kkw.....",
        "..kkk.....kkw.....",
        ".kkk.....kkkkkw...",
        ".........wwwwww...",
    ],
    // passage : la proche droite sous le corps, la lointaine passe, genou plié
    [
        "........kkw.......",
        "........kkw.......",
        ".......kkkw.......",
        "......kkkkw.......",
        ".....kk.kkw.......",
        "....kkk.kkw.......",
        "....kk.kkkkkw.....",
        ".......wwwwww.....",
    ],
    // poussée : la proche part derrière, talon levé ; la lointaine passe devant, genou haut
    [
        "........kkkk......",
        ".......kkw.kk.....",
        ".......kkw..kk....",
        "......kkw...kk....",
        "......kkw..kkk....",
        ".....kkw...kkkk...",
        "....kkkw..........",
        ".....wwww.........",
    ],
    // contact : la lointaine devant, la proche derrière sur la pointe
    [
        ".......kkkk.......",
        "......kkw.kk......",
        "......kkw..kk.....",
        ".....kkw...kk.....",
        ".....kkw....kk....",
        "....kkw.....kk....",
        "...kkkw.....kkkk..",
        "....www.....kkkk..",
    ],
    // charge : la lointaine plie, la proche décolle
    [
        ".......kkkk.......",
        "......kkw.kk......",
        "......kkw..kk.....",
        ".....kkkw..kk.....",
        "....kkkw...kk.....",
        "..kkkw.....kk.....",
        ".kkkw.....kkkkk...",
        "..........kkkkk...",
    ],
    // passage : la lointaine droite, la proche passe devant elle, genou plié
    [
        "........kkw.......",
        "........kkw.......",
        ".......kkkkw......",
        "......kkkkkw......",
        ".....kkw.kk.......",
        "....kkw..kk.......",
        "....kw..kkkkk.....",
        "........kkkkk.....",
    ],
    // poussée : la lointaine part derrière ; la proche passe devant, genou haut
    [
        "........kkkkw.....",
        ".......kk.kkkw....",
        ".......kk...kkw...",
        "......kk....kkw...",
        "......kk...kkkw...",
        ".....kk....kkkkw..",
        "....kkk...........",
        ".....kkkk.........",
    ],
];

/// Les jambes à l'arrêt.
const JAMBES_DEBOUT: [&str; 8] = [
    "......kkkkw.......",
    "......kkkkw.......",
    "......kkkkw.......",
    "......kkkkw.......",
    "......kkkkw.......",
    "......kkkkw.......",
    ".....kkkkkkkw.....",
    ".....kkkwwwwww....",
];

/// Le haut du corps monte d'un pixel au passage.
const SAUT: [usize; 8] = [0, 0, 1, 1, 0, 0, 1, 1];

/// Un motif posé sur l'image : colonne, rangée, lignes (`.` laisse ce qu'il y a dessous).
type Motif = (usize, usize, &'static [&'static str]);

/// Le bras proche : en avant, le long du corps, en arrière.
const BRAS_AV: Motif = (10, 11, &["kw", "kw", "kw", "kkw", ".kw", ".kkw", "..ww"]);
const BRAS_MI: Motif = (9, 11, &["kw", "kw", "kw", "kw", "kw", "kw", "kw", "ww"]);
const BRAS_AR: Motif = (7, 11, &["kw", "kw", "kw", "kw", "wk", "wk", "ww"]);
/// Image par image, à l'opposé de la jambe proche : en arrière quand elle est devant.
const BRAS: [Motif; 8] = [BRAS_AR, BRAS_AR, BRAS_MI, BRAS_AV, BRAS_AV, BRAS_AV, BRAS_MI, BRAS_AR];

/// Le bras levé, la main à la bouche (pour allumer la cigarette, et à chaque bouffée).
const BRAS_LEVE: Motif = (9, 7, &["...ww", "..kw.", ".kw..", "kw...", "kw...", "kw..."]);

/// Le pan de l'écharpe qui flotte derrière lui ; immobile, il pend.
const ECHARPE: [Motif; 3] = [
    (1, 9, &["...RR", "RRRRr", "Rr..."]),
    (1, 9, &["..RRR", ".RRrr", "RR..."]),
    (3, 10, &["RR", "Rr", "R.", "r."]),
];

/// La bouche, là où se tient la cigarette (colonne, rangée), tourné vers la droite.
const BOUCHE: (usize, usize) = (13, 6);

/// La période de ses passages, en tics de 150 ms (14 minutes), et sa vitesse en pixels d'art par tic.
const PERIODE: i64 = 5600;
const VITESSE: f32 = 2.0;
/// La halte : s'arrêter, lever la main, l'allumette, puis les bouffées ; en tics.
const HALTE: i64 = 86;

fn poser(img: &mut [[u8; L]; H], (x, y, motif): Motif) {
    for (j, ligne) in motif.iter().enumerate() {
        for (i, l) in ligne.bytes().enumerate() {
            if l != b'.' && x + i < L && y + j < H {
                img[y + j][x + i] = l;
            }
        }
    }
}

/// Ce qu'il fait à un instant de son passage.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Geste {
    /// En marche, l'image du pas.
    Marche(usize),
    /// Arrêté, les bras le long du corps.
    Debout,
    /// La main à la bouche.
    Main,
}

/// L'image du rôdeur, tourné vers la droite.
fn image(geste: Geste, vent: usize) -> [[u8; L]; H] {
    let mut img = [[b'.'; L]; H];
    let (jambes, dy) = match geste {
        Geste::Marche(p) => (&JAMBES[p % 8], SAUT[p % 8]),
        _ => (&JAMBES_DEBOUT, 0),
    };
    for (j, l) in jambes.iter().enumerate() {
        img[HAUT.len() + j].copy_from_slice(l.as_bytes());
    }
    // au passage, le corps monte d'un pixel : le haut des jambes comble la rangée laissée
    if dy > 0 {
        img[HAUT.len() - 1].copy_from_slice(jambes[0].as_bytes());
    }
    let haut = |(x, y, m): Motif| (x, y - dy, m);
    for (j, l) in HAUT.iter().enumerate().skip(dy) {
        for (i, c) in l.bytes().enumerate() {
            if c != b'.' {
                img[j - dy][i] = c;
            }
        }
    }
    match geste {
        Geste::Marche(p) => {
            poser(&mut img, haut(ECHARPE[vent % 2]));
            poser(&mut img, haut(BRAS[p % 8]));
        }
        Geste::Debout => {
            poser(&mut img, ECHARPE[2]);
            poser(&mut img, BRAS_MI);
        }
        Geste::Main => {
            poser(&mut img, ECHARPE[2]);
            poser(&mut img, BRAS_LEVE);
        }
    }
    img
}

/// Un passage : où il en est (tics depuis son entrée), s'il va vers la droite.
struct Passage {
    e: i64,
    droite: bool,
}

/// Le tic où en est le passage du tour `tour`, `e` tics après son entrée (pour les films de vérification).
#[cfg(test)]
pub fn tic(tour: i64, e: i64) -> i64 {
    tour * PERIODE + (h(tour * 29 + 5) * 1400.0) as i64 + e
}

fn passage(tic: i64) -> Option<Passage> {
    let tour = tic.div_euclid(PERIODE);
    let debut = (h(tour * 29 + 5) * 1400.0) as i64;
    let e = tic.rem_euclid(PERIODE) - debut;
    (e >= 0).then_some(Passage { e, droite: tour.rem_euclid(2) == 0 })
}

/// Le rôdeur dans la cour, s'il passe à ce tic. `courses` : les sorties du rat rod (il ne vient pas pendant qu'il roule).
pub(super) fn rodeur(t: &mut Toile, c: &Cadre, plan: &Plan, temps: f32, courses: &[sortie::Course]) {
    let tic = temps as i64;
    let Some(Passage { e, droite }) = passage(tic) else { return };
    if courses.iter().any(|co| co.roule()) {
        return;
    }
    let large = c.x(c.to);
    if large < 60.0 {
        return;
    }
    // de bord à bord, entré et sorti hors de la toile
    let (depart, arrivee) = if droite { (-(L as f32) - 2.0, large + 2.0) } else { (large + 2.0, -(L as f32) - 2.0) };
    let longueur = (arrivee - depart).abs();
    // la halte, à gauche du puits ou de l'arbre, si elle tombe dans la cour
    let lieu = plan.well.map_or(plan.tree.0 as f32 - 5.0, |p| p as f32 - 4.0);
    let xh = c.x(lieu) - L as f32 / 2.0;
    let halte = (xh > 8.0 && xh < large - L as f32 - 8.0).then(|| (xh - depart).abs());
    let marche = (longueur / VITESSE).ceil() as i64;
    let duree = marche + if halte.is_some() { HALTE } else { 0 };
    if e >= duree {
        return;
    }
    // le chemin fait et le geste ; après l'allumette, la cigarette reste au bec jusqu'à la sortie
    let (chemin, geste, halte_e) = match halte {
        Some(dh) if e as f32 * VITESSE >= dh => {
            let a = (e as f32 - dh / VITESSE) as i64;
            if a < HALTE {
                let geste = match a {
                    6..22 => Geste::Main,
                    a if a >= 30 && (a - 30) % 24 < 5 && a < HALTE - 8 => Geste::Main,
                    _ => Geste::Debout,
                };
                (dh, geste, Some(a))
            } else {
                let em = e - HALTE;
                (em as f32 * VITESSE, Geste::Marche(em as usize), Some(HALTE))
            }
        }
        _ => (e as f32 * VITESSE, Geste::Marche(e as usize), None),
    };
    let x0 = (if droite { depart + chemin } else { depart - chemin }).round() as i32;
    let sol = c.y(30.0).round() as i32;
    let y0 = sol - H as i32;
    let vent = (e / 2) as usize;
    let img = image(geste, vent);
    let couleur = |l: u8| -> Option<Rgb> {
        Some(hex(match l {
            b'k' => 0x0a0a0c,
            b'w' => 0xf4f4ee,
            b'R' => 0xd6121a,
            b'r' => 0x80080e,
            _ => return None,
        }))
    };
    // tourné vers la droite ; retourné pour aller à gauche
    let px = |i: i32| if droite { x0 + i } else { x0 + L as i32 - 1 - i };
    for (j, rang) in img.iter().enumerate() {
        for (i, &l) in rang.iter().enumerate() {
            if let Some(col) = couleur(l) {
                t.poser(px(i as i32), y0 + j as i32, col, 1.0);
            }
        }
    }
    // l'allumette, la braise et la fumée
    let Some(a) = halte_e else { return };
    let (bx, by) = (BOUCHE.0 as i32, BOUCHE.1 as i32 + if let Geste::Marche(p) = geste { -(SAUT[p % 8] as i32) } else { 0 });
    if (14..22).contains(&a) {
        // la flamme de l'allumette, qui vacille contre la main
        let flamme = if a % 2 == 0 { 0xfff0a0 } else { 0xffb040 };
        t.poser(px(bx + 1), y0 + by, hex(flamme), 1.0);
        t.poser(px(bx + 1), y0 + by - 1, hex(0xff7a20), 1.0);
        return;
    }
    if a < 22 {
        return;
    }
    // la cigarette : le papier blanc, la braise au bout, qui rougeoie quand il tire
    let tire = geste == Geste::Main;
    t.poser(px(bx), y0 + by, hex(0xf4f4ee), 1.0);
    t.poser(px(bx + 1), y0 + by, hex(if tire { 0xffd040 } else { 0xff4a1a }), 1.0);
    // trois volutes qui montent du bout et s'effacent, poussées vers l'arrière quand il marche
    let recul = if let Geste::Marche(_) = geste { 1.0 } else { 0.25 };
    for k in 0..3i64 {
        let age = (a + k * 9 + if halte_e == Some(HALTE) { e } else { 0 }) % 27;
        let f = age as f32 / 27.0;
        let dx = (-(age as f32) * recul * 0.5 + (age as f32 * 0.5 + k as f32).sin() * 1.2).round() as i32;
        let dy = -(age as f32 * 0.6).round() as i32 - 1;
        let (x, y) = (px(bx + 1 + dx), y0 + by + dy);
        t.poser(x, y, hex(0xf4f4ee), 1.0 - f * 0.7);
        // une volute jeune est une boucle de deux pixels
        if f < 0.5 {
            t.poser(x, y - 1, hex(0xf4f4ee), 0.7 - f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque image a sa taille, et ses lettres sont dans la palette.
    #[test]
    fn les_images_du_rodeur_sont_entieres() {
        for g in (0..8).map(Geste::Marche).chain([Geste::Debout, Geste::Main]) {
            for vent in 0..2 {
                let img = image(g, vent);
                for rang in img {
                    assert!(rang.iter().all(|l| b".kwRr".contains(l)), "{g:?}");
                }
            }
        }
        assert!(HAUT.iter().chain(JAMBES.iter().flatten()).chain(JAMBES_DEBOUT.iter()).all(|l| l.len() == L));
    }

    /// Il passe une fois par période, et pas tout le temps.
    #[test]
    fn il_passe_de_temps_en_temps() {
        let la = (0..PERIODE * 4).filter(|&t| passage(t).is_some_and(|p| p.e < 600)).count() as i64;
        assert_eq!(la, 600 * 4);
        assert!(passage(0).is_none_or(|p| p.e < PERIODE));
    }
}
