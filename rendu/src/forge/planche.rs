//! La planche : chaque moment et le décor dans ses situations, comme tools/apercu.mts les
//! montre, mais peints par l'appli (glyphes compris), dans un PNG.
//!
//!   rendu.exe --planche <sortie.png> [--large <colonnes>]

use super::atelier::{anchor_of, GUEST_SPOT, ROWS};
use super::cellules::{peindre, Cible};
use super::monde::*;
use super::Forge;

const CW: i32 = 9;
const CH: i32 = 19;
const ECART: i32 = 8;

fn petit(seed: i64, age: i64, colour: u8) -> Petit {
    Petit { seed, colour: Lettre(colour), age, leaving: None }
}

/// Les scènes de la planche : (activité, tic, monde).
pub fn scenes() -> Vec<(Activite, i64, Monde)> {
    let calme = Monde::default;
    let avec = |f: &dyn Fn(&mut Monde)| {
        let mut w = calme();
        f(&mut w);
        w
    };
    let invite = Invite {
        x: GUEST_SPOT,
        walking: false,
        facing: -1,
        cape: [Lettre(b'N'), Lettre(b'L')],
        accessory: Accessoire::Lunettes,
        tick: 3,
        waving: true,
        perso: None,
    };
    let mut s: Vec<(Activite, i64, Monde)> = vec![
        (Activite::Idle, 0, calme()),
        (Activite::Thinking, 4, calme()),
        (Activite::Running, 3, calme()),
        (Activite::Running, 5, avec(&|w| { w.flavor = Saveur::Build; w.effort = 2; w.x = -8 })), // au soufflet
        (Activite::Review, 2, avec(&|w| w.flavor = Saveur::Web)),
        (Activite::Waiting, 1, calme()),
        (Activite::Failed, 2, calme()),
        (Activite::Jumping, 3, calme()),
        (Activite::Waving, 2, calme()),
        (Activite::Quench, 12, avec(&|w| { w.outcome = Some(Issue::Pass); w.flavor = Saveur::Test })),
        (Activite::Quench, 12, avec(&|w| { w.outcome = Some(Issue::Fail); w.flavor = Saveur::Test })),
        (Activite::Ship, 5, avec(&|w| { w.ship = Some(Envoi::Commit); w.flavor = Saveur::Git })),
        (Activite::Ship, 10, avec(&|w| { w.ship = Some(Envoi::Push); w.flavor = Saveur::Git })),
        (Activite::Sweep, 3, avec(&|w| w.ctx = 90.0)),
        (Activite::Sleep, 4, avec(&|w| { w.dream = Some(Reve::Fusee); w.hour = 23.0 })),
        (Activite::Waking, 2, calme()),
        (Activite::Idle, 1, avec(&|w| { w.x = -5; w.walking = true; w.facing = -1 })),
        (Activite::Idle, 2, avec(&|w| { w.x = 3; w.walking = true; w.facing = 1 })),
        (Activite::Idle, 13, avec(&|w| w.hour = 9.0)),
        (Activite::Idle, 5, avec(&|w| w.speaking = true)),
        (Activite::Idle, 0, avec(&|w| w.apprentices = vec![petit(3, 20, b'P'), petit(7, 33, b'b'), petit(11, 90, b'G')])),
        (Activite::Idle, 0, {
            let invite = invite.clone();
            let mut w = calme();
            w.guests = vec![invite];
            w.cat = Some(Chat { mode: ModeChat::Roof, x: 0, age: 3, dir: None, step: None });
            w
        }),
        (Activite::Idle, 0, avec(&|w| w.cat = Some(Chat { mode: ModeChat::Walk, x: 30, age: 3, dir: Some(-1), step: Some(1) }))),
        (Activite::Idle, 0, avec(&|w| {
            w.hour = 20.0;
            w.lantern_lit = true;
            w.rack = vec![Arme::Sword, Arme::Axe, Arme::Dagger, Arme::Mace];
            w.masterpiece = true;
            w.ctx = 80.0;
            w.fuel5h = Some(40.0);
            w.fuel7d = Some(70.0);
            w.usd = Some(6.0);
        })),
        (Activite::Idle, 0, avec(&|w| { w.weather = Some(Temps::Storm); w.pressure = 92.0 })),
        (Activite::Idle, 0, avec(&|w| {
            w.banquet = true;
            w.messenger = Some(Messager { kind: Nouvelle::Waiting, age: 12 });
            w.gift = Some(Don { kind: Cadeau::Coin, age: 1 });
        })),
        (Activite::Idle, 0, avec(&|w| { w.month = 1; w.hour = 11.0 })),
        (Activite::Idle, 0, avec(&|w| { w.rhum = Some(PhaseRhum::Avant); w.month = 10; w.day = 30; w.hour = 15.0 })),
        (Activite::Idle, 0, avec(&|w| { w.rhum = Some(PhaseRhum::Course); w.month = 11; w.day = 1; w.hour = 18.4 })),
        (Activite::Idle, 0, avec(&|w| { w.rhum = Some(PhaseRhum::Course); w.rhum_progress = Some(0.0); w.month = 11; w.day = 1; w.hour = 13.1 })),
        (Activite::Idle, 0, avec(&|w| { w.rhum = Some(PhaseRhum::Course); w.rhum_progress = Some(0.3); w.month = 11; w.day = 3; w.hour = 11.0 })),
        (Activite::Idle, 0, avec(&|w| { w.rhum = Some(PhaseRhum::Course); w.rhum_progress = Some(0.75); w.month = 11; w.day = 6; w.hour = 23.0 })),
        (Activite::Idle, 0, avec(&|w| {
            w.rhum = Some(PhaseRhum::Course);
            w.rhum_progress = Some(0.7);
            w.month = 11;
            w.day = 5;
            w.hour = 15.0;
            // un pointage d'exemple, pour voir la carte : la flotte étirée le long de la route
            w.rhum_flotte = Some(flotte_exemple());
            w.rhum_traces = Some(traces_exemple());
            w.rhum_tetes = Some(vec![[0, 0xf4f4f4, 0x2a8a3a], [2, 0x101018, 0xe0c020], [3, 0xd04a2a, 0xffffff]]);
            // ou un vrai pointage, au format du monde : RHUM_JSON=<fichier> (rhumFlotte, rhumTraces, rhumTetes)
            if let Some(v) = std::env::var("RHUM_JSON").ok().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()) {
                w.rhum_flotte = serde_json::from_value(v["rhumFlotte"].clone()).ok();
                w.rhum_traces = serde_json::from_value(v["rhumTraces"].clone()).ok();
                w.rhum_tetes = serde_json::from_value(v["rhumTetes"].clone()).ok();
            }
        })),
        (Activite::Idle, 0, avec(&|w| { w.rhum = Some(PhaseRhum::Course); w.rhum_progress = Some(0.95); w.month = 11; w.day = 8; w.hour = 16.0 })),
        (Activite::Idle, 0, avec(&|w| { w.rhum = Some(PhaseRhum::Course); w.rhum_progress = Some(0.95); w.month = 11; w.day = 8; w.hour = 22.0 })),
    ];
    let mut trois = calme();
    trois.hour = 19.0;
    trois.month = 10;
    trois.lantern_lit = true;
    trois.guests = vec![
        invite.clone(),
        Invite { x: GUEST_SPOT - 14, cape: [Lettre(b'C'), Lettre(b'D')], accessory: Accessoire::Bandeau, tick: 40, waving: false, ..invite.clone() },
        Invite { x: GUEST_SPOT - 14, cape: [Lettre(b'o'), Lettre(b'O')], accessory: Accessoire::Tablier, tick: 90, waving: false, ..invite },
    ];
    s.push((Activite::Idle, 0, trois));
    for (a, t, w) in &mut s {
        if let Some(x) = anchor_of(*a, w) {
            if !w.walking {
                w.x = x;
            }
        }
        w.clock = *t * 7 + 1;
    }
    s
}

/// Une flotte d'exemple, pour la planche : chaque classe étirée le long de la route, les plus
/// rapides devant (ce n'est pas un pointage).
fn flotte_exemple() -> Vec<[f32; 4]> {
    let mut f = Vec::new();
    for (classe, n, devant) in [(0u32, 6, 0.72f32), (1, 6, 0.55), (2, 30, 0.5), (3, 50, 0.4), (4, 10, 0.3), (5, 14, 0.28)] {
        for i in 0..n {
            let a = devant * (1.0 - 0.35 * i as f32 / n as f32);
            let j = super::pixels::hasard((classe * 97 + i) as i64) as f32 - 0.5;
            // un sur sept a abandonné, rentré vers la côte
            let rang = if i % 7 == 6 { 0.0 } else { (i + 1) as f32 };
            let a = if rang == 0.0 { 0.04 * a } else { a };
            f.push([classe as f32, 48.65 + (16.24 - 48.65) * a + j * 3.0, -2.02 + (-61.53 + 2.02) * a - j * 2.0, rang]);
        }
    }
    f
}

/// La trace d'exemple des premiers : de Saint-Malo à leur place, en louvoyant un peu.
fn traces_exemple() -> Vec<Vec<f32>> {
    [(0u32, 0.72f32), (2, 0.5), (3, 0.4)]
        .into_iter()
        .map(|(classe, devant)| {
            let mut t = vec![classe as f32];
            for k in 0..=24 {
                let a = devant * k as f32 / 24.0;
                let j = (k as f32 * 0.9 + classe as f32).sin() * 0.6 - 0.5;
                t.extend([48.65 + (16.24 - 48.65) * a + j * 3.0, -2.02 + (-61.53 + 2.02) * a - j * 2.0]);
            }
            t
        })
        .collect()
}

pub fn planche(sortie: &str, extra: i32) -> std::io::Result<()> {
    let mut forge = Forge::default();
    let mut baie = super::baie::Baie::default();
    let scenes = scenes();
    let cols = (super::atelier::SW + extra.clamp(0, super::atelier::GROW)) as usize;
    let (fw, fh) = (cols as i32 * CW, ROWS * CH);
    let par_ligne = 2;
    let lignes = scenes.len().div_ceil(par_ligne) as i32;
    let (w, h) = (ECART + (fw + ECART) * par_ligne as i32, ECART + (fh + ECART) * lignes);
    let mut pixels = vec![0xFF16_1616u32; (w * h) as usize];
    let pet = super::pet::cases(Perso::Scorpheus, CH as u32, b'O', Accessoire::Aucun).is_some();
    let mut scene = vec![0u32; (fw * fh) as usize];
    for (n, (a, t, monde)) in scenes.iter().enumerate() {
        // chaque scène peinte à part, Scorpheus par-dessus comme dans l'appli, puis posée
        let (cells, acteurs, _) = forge.image(Recadrage::Full, *a, *t, monde, true, extra, pet);
        scene.fill(0);
        peindre(&mut Cible { pixels: &mut scene, w: fw as usize, h: fh as usize }, &cells, None, cols, 0, 0, CW, CH);
        if let Some(cadre) = super::cadre_baie(monde, 0, cols, CW, CH, fh as usize) {
            baie.peindre(&mut scene, fw as usize, fh as usize, cadre, monde);
        }
        // JAUGES=1 : le panneau discret, les jauges au sol de chaque scène
        if std::env::var("JAUGES").is_ok_and(|v| v == "1") {
            let m = Monde { gauges: Some(true), ctx: 64.0, fuel5h: Some(27.0), fuel7d: Some(91.0), ..monde.clone() };
            super::jauges::peindre(&mut scene, fw as usize, fh as usize, CW, CH, &m);
        }
        for acteur in &acteurs {
            super::pet::peindre(acteur, &mut scene, fw as usize, fh as usize, 0, CW, CH);
        }
        let (ox, oy) = (ECART + (n % par_ligne) as i32 * (fw + ECART), ECART + (n / par_ligne) as i32 * (fh + ECART));
        for y in 0..fh {
            let d = ((oy + y) * w + ox) as usize;
            pixels[d..d + fw as usize].copy_from_slice(&scene[(y * fw) as usize..((y + 1) * fw) as usize]);
        }
    }
    // le fond du terminal, là où la scène est transparente
    for p in pixels.iter_mut() {
        if *p >> 24 == 0 {
            *p = 0xFF0C_0C0C;
        }
    }
    std::fs::write(sortie, png(&pixels, w as u32, h as u32))
}

/// Les moments de Galadriel dans son belvédère, peints par le vrai chemin de l'appli
/// (SceneForge), image après image : `planche.png` (une image par moment, l'une sous l'autre)
/// et, par moment, ses images d'affilée `film-<n>-<k>.png`, pour en faire une animation.
///
///   rendu.exe --galadriel <dossier> [--large <colonnes>]
/// `perso` : `None` pour Scorpheus ; `filtre` : ne peindre que les scènes dont le nom en contient un (vide : toutes).
pub fn galadriel(dossier: &str, extra: i32, perso: Option<Perso>, filtre: &[String]) -> std::io::Result<()> {
    use super::{Etat, SceneForge};
    use crate::scene::{Image, Scene};
    let gala = |f: &dyn Fn(&mut Monde)| {
        let mut w = Monde { perso, hour: 23.0, month: 10, day: 28, clock: 400, ..Monde::default() };
        w.rhum = Some(PhaseRhum::Course);
        w.rhum_progress = Some(0.3);
        f(&mut w);
        w
    };
    let aides = vec![petit(3, 20, b'P'), petit(7, 33, b'b')];
    let chat_marche = Chat { mode: ModeChat::Walk, x: 20, age: 30, dir: Some(1), step: Some(0) };
    let scenes: Vec<(&str, Activite, i64, Monde)> = vec![
        ("repos", Activite::Idle, 0, gala(&|_| {})),
        ("reflexion", Activite::Thinking, 0, gala(&|_| {})),
        ("travail", Activite::Running, 0, gala(&|w| { w.flavor = Saveur::Build; w.apprentices = aides.clone() })),
        ("relecture", Activite::Review, 0, gala(&|w| w.flavor = Saveur::Web)),
        ("attente", Activite::Waiting, 0, gala(&|_| {})),
        ("echec", Activite::Failed, 0, gala(&|_| {})),
        ("tests-reussis", Activite::Quench, 0, gala(&|w| { w.outcome = Some(Issue::Pass); w.apprentices = aides.clone() })),
        ("tests-rates", Activite::Quench, 0, gala(&|w| { w.outcome = Some(Issue::Fail); w.apprentices = aides.clone() })),
        ("commit", Activite::Ship, 0, gala(&|w| w.ship = Some(Envoi::Commit))),
        ("push", Activite::Ship, 0, gala(&|w| w.ship = Some(Envoi::Push))),
        ("joie", Activite::Jumping, 0, gala(&|_| {})),
        ("salut", Activite::Waving, 0, gala(&|_| {})),
        ("balai", Activite::Sweep, 0, gala(&|w| w.ctx = 90.0)),
        ("sommeil", Activite::Sleep, 0, gala(&|w| w.cat = Some(Chat { mode: ModeChat::Roof, x: 0, age: 4, dir: None, step: None }))),
        ("jour", Activite::Idle, 0, gala(&|w| { w.hour = 11.0; w.rhum = None; w.cat = Some(chat_marche.clone()) })),
        ("crepuscule", Activite::Idle, 0, gala(&|w| { w.hour = 19.6; w.messenger = Some(Messager { kind: Nouvelle::Waiting, age: 10 }) })),
        ("orage", Activite::Idle, 0, gala(&|w| w.weather = Some(Temps::Storm))),
        ("hiver", Activite::Idle, 0, gala(&|w| { w.hour = 14.0; w.month = 1; w.day = 12; w.rhum = None })),
        // dehors, dans la cour : la lumière du ciel, plus celle de la pièce
        ("dehors-jour", Activite::Idle, 0, gala(&|w| { w.hour = 11.0; w.rhum = None; w.x = 27 })),
        ("dehors-crepuscule", Activite::Idle, 0, gala(&|w| { w.hour = 19.6; w.rhum = None; w.x = 27 })),
        ("dehors-nuit", Activite::Idle, 0, gala(&|w| { w.rhum = None; w.x = 27 })),
        ("visite", Activite::Idle, 0, gala(&|w| {
            // deux invités à leurs places, comme le cerveau les y mène : le second tomberait sur elle
            let invite = Invite { x: GUEST_SPOT, walking: false, facing: -1, cape: [Lettre(b'N'), Lettre(b'L')], accessory: Accessoire::Lunettes, tick: 3, waving: true, perso: None };
            w.guests = vec![invite.clone(), Invite { x: GUEST_SPOT - 14, cape: [Lettre(b'C'), Lettre(b'D')], accessory: Accessoire::Bandeau, tick: 40, waving: false, ..invite }];
            w.x = 4;
        })),
        // le dragon qui passe au-dessus des monts, de jour puis de nuit
        ("dragon-jour", Activite::Idle, 0, gala(&|w| {
            w.hour = 11.0;
            w.rhum = None;
            w.rare = Some(super::monde::Rare { kind: super::monde::Rarete::Dragon, age: 0 });
        })),
        ("dragon-nuit", Activite::Idle, 0, gala(&|w| {
            w.hour = 23.0;
            w.rhum = None;
            w.rare = Some(super::monde::Rare { kind: super::monde::Rarete::Dragon, age: 0 });
        })),
        // et la nuit, au milieu de sa traversée, il crache le feu (paysage.rs : `f` entre 0,35 et 0,6)
        ("dragon-feu", Activite::Idle, 0, gala(&|w| {
            w.hour = 23.0;
            w.rhum = None;
            w.clock = 360;
            w.rare = Some(super::monde::Rare { kind: super::monde::Rarete::Dragon, age: 0 });
        })),
        // les dragonnets sur le toit du puits : Braise souffle un rond de fumée ; puis tous deux en vol au-dessus de la cour
        ("dragonnets", Activite::Idle, 0, gala(&|w| {
            w.hour = 11.0;
            w.rhum = None;
            w.clock = 446;
        })),
        ("dragonnets-vol", Activite::Idle, 0, gala(&|w| {
            w.hour = 11.0;
            w.rhum = None;
            w.clock = 1340;
        })),
        // les louveteaux au grand jour, à leurs corvées dans la cour
        ("aides-jour", Activite::Running, 0, gala(&|w| {
            w.hour = 11.0;
            w.rhum = None;
            w.flavor = Saveur::Build;
            w.apprentices = vec![petit(3, 20, b'P'), petit(7, 33, b'b'), petit(11, 52, b'G')];
        })),
        // la vie de la cour : le lapin, l'écureuil et le poisson sortent tous au début de leur cycle (paysage.rs)
        ("betes-ete", Activite::Idle, 0, gala(&|w| {
            w.hour = 11.0;
            w.month = 7;
            w.rhum = None;
            w.clock = 2;
        })),
        // les cadeaux des agents dans l'herbe de la cour, l'un après l'autre
        ("cadeau-pieces", Activite::Idle, 0, gala(&|w| { w.hour = 11.0; w.rhum = None; w.gift = Some(Don { kind: Cadeau::Coin, age: 1 }) })),
        ("cadeau-lembas", Activite::Idle, 0, gala(&|w| { w.hour = 11.0; w.rhum = None; w.gift = Some(Don { kind: Cadeau::Cookie, age: 1 }) })),
        ("cadeau-minerai", Activite::Idle, 0, gala(&|w| { w.hour = 11.0; w.rhum = None; w.gift = Some(Don { kind: Cadeau::Ore, age: 1 }) })),
        ("cadeau-mot", Activite::Idle, 0, gala(&|w| { w.hour = 20.5; w.rhum = None; w.gift = Some(Don { kind: Cadeau::Note, age: 1 }) })),
        // la chouette mécanique qui traverse le ciel de la cour, la nuit
        ("chouette-nuit", Activite::Idle, 0, gala(&|w| {
            w.hour = 22.0;
            w.rhum = None;
            w.clock = 460 + 90;
        })),
        // le râtelier plein, Andúril au-dessus, l'arme du jour encore rouge ; la nuit, Dard luit
        ("armes-jour", Activite::Idle, 0, gala(&|w| {
            w.hour = 11.0;
            w.rhum = None;
            w.rack = vec![Arme::Sword, Arme::Axe, Arme::Dagger, Arme::Mace, Arme::Sword, Arme::Axe, Arme::Mace];
            w.masterpiece = true;
            w.forging = true;
        })),
        ("armes-nuit", Activite::Running, 0, gala(&|w| {
            w.hour = 23.0;
            w.rhum = None;
            w.rack = vec![Arme::Sword, Arme::Axe, Arme::Dagger, Arme::Mace, Arme::Sword, Arme::Dagger, Arme::Axe];
            w.masterpiece = true;
        })),
    ];
    let cols = (super::atelier::SW + extra.clamp(0, super::atelier::GROW)) as usize;
    let (fw, fh) = (cols as i32 * CW, ROWS * CH);
    let mut planche = vec![0xFF16_1616u32; ((ECART + (fh + ECART) * scenes.len() as i32) * (fw + 2 * ECART)) as usize];
    let pw = fw + 2 * ECART;
    let images = 16;
    for (n, (nom, a, t, monde)) in scenes.iter().enumerate() {
        if !filtre.is_empty() && !filtre.iter().any(|f| nom.contains(f.as_str())) {
            continue;
        }
        // à son poste, comme Völund l'y mène (cerveau/acte.rs) : au soufflet pour une compilation
        let mut monde = monde.clone();
        if let Some(x) = anchor_of(*a, &monde).filter(|_| !monde.walking) {
            monde.x = x;
        }
        let mut sf = SceneForge::new();
        sf.recevoir(Etat { recadrage: Recadrage::Full, extra, lit: true, activite: *a, tick: *t, monde: monde.clone() });
        let mut px = vec![0u32; (fw * fh) as usize];
        for k in 0..images {
            sf.peindre(&mut Image { pixels: &mut px, w: fw as u32, h: fh as u32, cellule: (CW as u32, CH as u32) }, 0.15, k == 0);
            let vu: Vec<u32> = px.iter().map(|&p| if p >> 24 == 0 { 0xFF0C_0C0C } else { p }).collect();
            std::fs::write(format!("{dossier}/film-{n:02}-{nom}-{k:02}.png"), png(&vu, fw as u32, fh as u32))?;
            if k == 6 {
                let oy = ECART + n as i32 * (fh + ECART);
                for y in 0..fh {
                    let d = ((oy + y) * pw + ECART) as usize;
                    planche[d..d + fw as usize].copy_from_slice(&vu[(y * fw) as usize..((y + 1) * fw) as usize]);
                }
            }
        }
    }
    let ph = ECART + (fh + ECART) * scenes.len() as i32;
    std::fs::write(format!("{dossier}/planche.png"), png(&planche, pw as u32, ph as u32))
}

/// La panthère partout où elle vit : dans la forge et au belvédère, de jour et de nuit, chaque allure filmée tic par
/// tic comme le cerveau la mène (Völund, cerveau/monde.rs), à la taille de cellule donnée (9 × 20 à 100 %, 13 × 26 en grand).
///
///   rendu.exe --chat <dossier> [--cellule 9x20]
pub fn chat(dossier: &str, cellule: (i32, i32)) -> std::io::Result<()> {
    use super::{Etat, SceneForge};
    use crate::scene::{Image, Scene};
    let (cw, ch) = cellule;
    let cols = super::atelier::SW + 72;
    let (w, h) = (cols * cw, ROWS * ch);
    // (nom, images, le chat au tic k)
    type Film = (&'static str, i64, fn(i64) -> Chat);
    let films: [Film; 5] = [
        ("marche", 34, |k| {
            // elle entre vers la gauche, puis repart vers la droite : le demi-tour au milieu
            let (x, dir) = if k < 17 { (52 - k as i32, -1) } else { (36 + (k - 17) as i32, 1) };
            Chat { mode: ModeChat::Walk, x, age: 30 + k, dir: Some(dir), step: Some(40 + k) }
        }),
        ("fuite", 16, |k| Chat { mode: ModeChat::Flee, x: 18 + 2 * k as i32, age: k, dir: Some(1), step: Some(57 + k) }),
        ("arret-gauche", 48, |k| Chat { mode: ModeChat::Walk, x: 40, age: 60 + k, dir: Some(-1), step: None }),
        ("arret-droite", 4, |k| Chat { mode: ModeChat::Walk, x: 40, age: 60 + k, dir: Some(1), step: None }),
        ("dort", 40, |k| Chat { mode: ModeChat::Roof, x: 14, age: 200 + k, dir: None, step: None }),
    ];
    for (decor, perso) in [("forge", None), ("belvedere", Some(Perso::Galadriel))] {
        for (heure, hour) in [("jour", 11.0), ("nuit", 23.0)] {
            for (nom, n, f) in &films {
                let mut sf = SceneForge::new();
                let mut px = vec![0u32; (w * h) as usize];
                for k in 0..*n {
                    let monde = Monde { perso, hour, month: 10, day: 28, clock: 400 + k, x: if *nom == "dort" { 12 } else { -12 }, cat: Some(f(k)), ..Monde::default() };
                    sf.recevoir(Etat { recadrage: Recadrage::Full, extra: 72, lit: true, activite: Activite::Idle, tick: k, monde });
                    sf.peindre(&mut Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (cw as u32, ch as u32) }, 0.15, k == 0);
                    // de nuit, une image sur quatre suffit
                    if hour > 20.0 && k % 4 != 0 {
                        continue;
                    }
                    let vu: Vec<u32> = px.iter().map(|&p| if p >> 24 == 0 { 0xFF0C_0C0C } else { p }).collect();
                    std::fs::write(format!("{dossier}/{decor}-{heure}-{nom}-{k:02}.png"), png(&vu, w as u32, h as u32))?;
                }
            }
        }
    }
    Ok(())
}

/// Un PNG sans compression : des blocs « stockés » de deflate, assez pour regarder une planche.
pub(crate) fn png(pixels: &[u32], w: u32, h: u32) -> Vec<u8> {
    let mut brut = Vec::with_capacity(((w * 3 + 1) * h) as usize);
    for y in 0..h {
        brut.push(0);
        for x in 0..w {
            let p = pixels[(y * w + x) as usize];
            brut.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    let mut z = vec![0x78, 0x01];
    let blocs: Vec<&[u8]> = brut.chunks(65535).collect();
    for (i, b) in blocs.iter().enumerate() {
        z.push(if i + 1 == blocs.len() { 1 } else { 0 });
        let n = b.len() as u16;
        z.extend_from_slice(&n.to_le_bytes());
        z.extend_from_slice(&(!n).to_le_bytes());
        z.extend_from_slice(b);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &o in &brut {
        a = (a + o as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    for (t, d) in [(b"IHDR", &ihdr), (b"IDAT", &z), (b"IEND", &Vec::new())] {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        let mut corps = t.to_vec();
        corps.extend_from_slice(d);
        out.extend_from_slice(&corps);
        out.extend_from_slice(&crc32(&corps).to_be_bytes());
    }
    out
}

fn crc32(d: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &o in d {
        c ^= o as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

#[cfg(test)]
mod film {
    use super::super::monde::*;
    use super::super::{Etat, SceneForge};
    use crate::scene::{Image, Scene};

    /// Des images qui se suivent, comme l'appli les peint (le pet, la gerbe), côte à côte :
    /// FILM=<sortie.png> cargo test --release film -- --ignored
    /// MOMENT : frappe (par défaut), soufflet, trempe, envoi, balai, sommeil ; DEBUT : le tic de
    /// la première image (16 par défaut) ; IMAGES : combien (12) ; ACCESSOIRE : lunettes, tablier,
    /// bandeau (aucun par défaut)
    #[test]
    #[ignore]
    fn film() {
        let (cw, ch, cols) = (9i32, 19i32, 144i32);
        let (w, h) = (cols * cw, 16 * ch);
        let var = |n: &str, d: i32| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        let accessory = std::env::var("ACCESSOIRE").ok().and_then(|s| Accessoire::de(&s)).unwrap_or(Accessoire::Aucun);
        let mut monde = Monde { clock: 1, accessory, ..Monde::default() };
        let activite = match std::env::var("MOMENT").unwrap_or_default().as_str() {
            "soufflet" => {
                monde.flavor = Saveur::Build;
                monde.x = -8; // au soufflet (atelier.rs, BELLOWS_SPOT)
                Activite::Running
            }
            "trempe" => Activite::Quench,
            "envoi" => {
                monde.ship = Some(Envoi::Push);
                Activite::Ship
            }
            "balai" => Activite::Sweep,
            "sommeil" => Activite::Sleep,
            _ => Activite::Running,
        };
        let mut s = SceneForge::new();
        s.recevoir(Etat { recadrage: Recadrage::Full, extra: 72, lit: true, activite, tick: 0, monde });
        let mut px = vec![0u32; (w * h) as usize];
        let (debut, n) = (var("DEBUT", 16), var("IMAGES", 12));
        let (x0, vue) = (var("X0", 60), var("VUE", 300)); // le coin du four, de l'enclume et de Scorpheus
        let mut out = vec![0xFF16_1616u32; ((vue + 4) * n * h) as usize];
        for k in 0..debut + n {
            s.peindre(&mut Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (cw as u32, ch as u32) }, 0.15, k == 0);
            let i = k - debut;
            if i < 0 {
                continue;
            }
            for y in 0..h {
                for x in 0..vue {
                    let p = px[(y * w + x0 + x) as usize];
                    out[(y * (vue + 4) * n + i * (vue + 4) + x) as usize] = if p >> 24 == 0 { 0xFF0C_0C0C } else { p };
                }
            }
        }
        std::fs::write(std::env::var("FILM").unwrap(), super::png(&out, ((vue + 4) * n) as u32, h as u32)).unwrap();
    }

    /// La sortie du rat rod (paysage/sortie.rs), la cour seule, une image par âge de la sortie, l'une sous l'autre :
    /// FILM=<sortie.png> cargo test --release film_sortie -- --ignored
    /// GRAINE (0 : boucle, 1 : slalom, 2 : toupie), MOIS (7), HEURE (12.5), AGES (en secondes, séparés par des virgules),
    /// HAUT (le haut de la bande gardée, en pixels d'écran : 196)
    #[test]
    #[ignore]
    fn film_sortie() {
        let (cw, ch, cols) = (9i32, 19i32, 220i32);
        let (w, h) = (cols * cw, 16 * ch);
        let var = |n: &str, d: f64| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        let ages: Vec<f64> = std::env::var("AGES").unwrap_or("1,4,8,12,16,20,26,32".into()).split(',').filter_map(|s| s.parse().ok()).collect();
        let haut = var("HAUT", 196.0) as i32;
        let hv = h - haut;
        let mut out = vec![0xFF16_1616u32; (w * (hv + 4) * ages.len() as i32) as usize];
        for (i, age) in ages.iter().enumerate() {
            let rod = RatRod { sorties: vec![SortieRod { age: (age / 0.15).round() as i64, graine: var("GRAINE", 0.0) as u32 }], ..RatRod::default() };
            let monde = Monde { clock: 20_000, month: var("MOIS", 7.0) as i32, hour: var("HEURE", 12.5), rod: Some(rod), ..Monde::default() };
            let mut s = SceneForge::new();
            s.recevoir(Etat { recadrage: Recadrage::Full, extra: cols - 72, lit: true, activite: Activite::Running, tick: 0, monde });
            let mut px = vec![0u32; (w * h) as usize];
            s.peindre(&mut Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (cw as u32, ch as u32) }, 0.15, true);
            for y in 0..hv {
                for x in 0..w {
                    let p = px[((haut + y) * w + x) as usize];
                    out[((i as i32 * (hv + 4) + y) * w + x) as usize] = if p >> 24 == 0 { 0xFF0C_0C0C } else { p };
                }
            }
        }
        std::fs::write(std::env::var("FILM").unwrap(), super::png(&out, w as u32, ((hv + 4) * ages.len() as i32) as u32)).unwrap();
    }

    /// Le rôdeur (paysage/rodeur.rs), la cour seule, une image par instant de son passage, l'une sous l'autre :
    /// FILM=<rodeur.png> E=<tics depuis son entrée, séparés par des virgules> TOUR=<0 : vers la droite, 1 : vers la
    /// gauche> cargo test --release film_rodeur -- --ignored ; HEURE, MOIS, HAUT comme film_sortie
    #[test]
    #[ignore]
    fn film_rodeur() {
        let (cw, ch, cols) = (9i32, 19i32, 220i32);
        let (w, h) = (cols * cw, 16 * ch);
        let var = |n: &str, d: f64| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        let es: Vec<i64> = std::env::var("E").unwrap_or("20,21,22,23".into()).split(',').filter_map(|s| s.parse().ok()).collect();
        let tour = var("TOUR", 0.0) as i64;
        let haut = var("HAUT", 196.0) as i32;
        let hv = h - haut;
        let mut out = vec![0xFF16_1616u32; (w * (hv + 4) * es.len() as i32) as usize];
        for (i, e) in es.iter().enumerate() {
            let monde = Monde { clock: super::super::paysage::rodeur_tic(tour, *e), month: var("MOIS", 7.0) as i32, hour: var("HEURE", 12.5), ..Monde::default() };
            let mut s = SceneForge::new();
            s.recevoir(Etat { recadrage: Recadrage::Full, extra: cols - 72, lit: true, activite: Activite::Running, tick: 0, monde });
            let mut px = vec![0u32; (w * h) as usize];
            s.peindre(&mut Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (cw as u32, ch as u32) }, 0.15, true);
            for y in 0..hv {
                for x in 0..w {
                    let p = px[((haut + y) * w + x) as usize];
                    out[((i as i32 * (hv + 4) + y) * w + x) as usize] = if p >> 24 == 0 { 0xFF0C_0C0C } else { p };
                }
            }
        }
        std::fs::write(std::env::var("FILM").unwrap(), super::png(&out, w as u32, ((hv + 4) * es.len() as i32) as u32)).unwrap();
    }

    /// La scène dit à Völund quand sa voiture roule, pour qu'il la peigne à 30 images par seconde : sur le processeur
    /// comme sur le GPU, pendant la sortie, et plus après.
    #[test]
    fn la_scene_dit_quand_la_voiture_roule() {
        let (cw, ch, cols) = (9i32, 19i32, 220i32);
        let (w, h) = (cols * cw, 16 * ch);
        for gpu in [false, true] {
            for (age, roule) in [(10i64, true), (2000, false)] {
                let rod = RatRod { sorties: vec![SortieRod { age, graine: 0 }], ..RatRod::default() };
                let monde = Monde { clock: 20_000, rod: Some(rod), ..Monde::default() };
                let mut s = SceneForge::new();
                s.gpu = gpu;
                s.recevoir(Etat { recadrage: Recadrage::Full, extra: cols - 72, lit: true, activite: Activite::Running, tick: 0, monde });
                let mut px = vec![0u32; (w * h) as usize];
                s.peindre(&mut Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (cw as u32, ch as u32) }, 0.15, true);
                assert_eq!(s.voiture_roule(), roule, "gpu {gpu}, âge {age}");
            }
        }
    }

    /// Garée, la voiture bouge : au ralenti elle frémit toutes les 1,4 s ; au repos, moteur coupé, elle se tasse de
    /// temps en temps, plus rarement (user, 08-12 : « au repos, elle ne bouge plus… des petits à-coups »).
    #[test]
    fn la_voiture_garee_bouge_au_ralenti_comme_au_repos() {
        let (cw, ch, cols) = (9i32, 19i32, 220i32);
        let (w, h) = (cols * cw, 16 * ch);
        let haut = |rod: Option<RatRod>, clock: i64| -> Vec<u32> {
            let mut s = SceneForge::new();
            s.gpu = true;
            let monde = Monde { clock, rod, ..Monde::default() };
            s.recevoir(Etat { recadrage: Recadrage::Full, extra: cols - 72, lit: true, activite: Activite::Running, tick: 0, monde });
            let mut px = vec![0u32; (w * h) as usize];
            s.peindre(&mut Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (cw as u32, ch as u32) }, 0.15, true);
            s.couches().and_then(|k| k.cour_gpu.map(|g| g.haut.to_vec())).unwrap()
        };
        for repos in [None, Some(400)] {
            let rod = RatRod { repos, ..RatRod::default() };
            let base = haut(Some(rod.clone()), 20_000);
            let masque: Vec<bool> = base.iter().zip(&haut(None, 20_000)).map(|(a, b)| a != b).collect();
            // sur une minute, les tics où la caisse a bougé (plus de 60 pixels de la voiture changés)
            let coups = (20_000i64..20_400).filter(|&k| haut(Some(rod.clone()), k).iter().zip(&base).zip(&masque).filter(|((a, b), m)| **m && a != b).count() > 60).count();
            match repos {
                None => assert!(coups > 40, "au ralenti : {coups} tics"),
                Some(_) => assert!((8..=40).contains(&coups), "au repos : {coups} tics"),
            }
        }
    }

    /// Le spectacle de la Route du Rhum au lancement d'une session, une image tous les AGES tics,
    /// l'une sous l'autre : SPECTACLE=start|finish FILM=<sortie.png> cargo test --release film_rhum -- --ignored
    /// HEURE : l'heure du jour (11 par défaut) ; COURSE=1 : le vrai départ déjà donné
    #[test]
    #[ignore]
    fn film_rhum() {
        let (cw, ch, cols) = (9i32, 19i32, 144i32);
        let (w, h) = (cols * cw, 16 * ch);
        let arrivee = std::env::var("SPECTACLE").is_ok_and(|s| s == "finish");
        let heure = std::env::var("HEURE").ok().and_then(|v| v.parse().ok()).unwrap_or(11.0);
        let course = arrivee || std::env::var("COURSE").is_ok_and(|s| s == "1");
        let mut monde = Monde { clock: 1, month: 10, day: 26, hour: heure, ..Monde::default() };
        monde.rhum = Some(if course { PhaseRhum::Course } else { PhaseRhum::Avant });
        monde.rhum_progress = course.then_some(if arrivee { 0.97 } else { 0.4 });
        monde.rhum_fete = Some(SpectacleRhum { kind: if arrivee { FeteRhum::Arrivee } else { FeteRhum::Depart }, age: 0 });
        let mut s = SceneForge::new();
        s.recevoir(Etat { recadrage: Recadrage::Full, extra: 72, lit: true, activite: Activite::Idle, tick: 0, monde });
        let mut px = vec![0u32; (w * h) as usize];
        let pas = std::env::var("AGES").ok().and_then(|v| v.parse().ok()).unwrap_or(15);
        let (x0, vue) = (super::super::atelier::YARD * cw - 60, cols * cw - super::super::atelier::YARD * cw + 60);
        let ages: Vec<i64> = (0..super::super::baie::FETE + 30).step_by(pas).collect();
        let mut out = vec![0xFF16_1616u32; (vue * (h + 4) * ages.len() as i32) as usize];
        let mut k = 0;
        for age in 0..super::super::baie::FETE + 30 {
            s.peindre(&mut Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (cw as u32, ch as u32) }, 0.15, age == 0);
            if age % pas as i64 != 0 {
                continue;
            }
            for y in 0..h {
                for x in 0..vue {
                    let p = px[(y * w + x0 + x) as usize];
                    out[((k * (h + 4) + y) * vue + x) as usize] = if p >> 24 == 0 { 0xFF0C_0C0C } else { p };
                }
            }
            k += 1;
        }
        std::fs::write(std::env::var("FILM").unwrap(), super::png(&out, vue as u32, ((h + 4) * ages.len() as i32) as u32)).unwrap();
    }

    /// Ce que coûte une image de la session de la course telle qu'elle tourne le 30 octobre : la
    /// flotte réelle au port (115 bateaux, tous à Saint-Malo), forge et belvédère, avant le
    /// départ et pendant le spectacle : cargo test --release chrono_rhum_reel -- --ignored --nocapture
    #[test]
    #[ignore]
    fn chrono_rhum_reel() {
        use std::time::Instant;
        let (cw, ch, n) = (9i32, 19i32, 200);
        let (w, h) = (149 * cw, 16 * ch);
        let mut px = vec![0u32; (w * h) as usize];
        let flotte: Vec<[f32; 4]> = [(0, 8), (1, 10), (2, 22), (3, 49), (4, 13), (5, 13)].iter().flat_map(|&(c, k)| (0..k).map(move |r| [c as f32, 48.65, -2.02, r as f32 + 1.0])).collect();
        for (nom, gala, flotte, fete) in [("forge, sans flotte", false, None, false), ("forge, 115 au port", false, Some(flotte.clone()), false), ("forge, spectacle", false, Some(flotte.clone()), true), ("belvédère, sans flotte", true, None, false), ("belvédère, 115 au port", true, Some(flotte.clone()), false), ("belvédère, spectacle", true, Some(flotte.clone()), true)] {
            let mut monde = Monde { hour: 11.3, month: 10, day: 30, clock: 400, ..Monde::default() };
            monde.rhum = Some(PhaseRhum::Avant);
            monde.rhum_flotte = flotte;
            if gala {
                monde.perso = Some(Perso::Galadriel);
            }
            if fete {
                monde.rhum_fete = Some(SpectacleRhum { kind: FeteRhum::Depart, age: 0 });
            }
            let mut s = SceneForge::new();
            s.recevoir(Etat { recadrage: Recadrage::Full, extra: 77, lit: true, activite: Activite::Idle, tick: 0, monde });
            let mut image = Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (cw as u32, ch as u32) };
            s.peindre(&mut image, 0.15, true);
            let t = Instant::now();
            for _ in 0..n {
                std::hint::black_box(s.peindre(&mut image, 0.15, false));
            }
            println!("{nom} : {:.3} ms l'image", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
        }
    }

    /// Ce que coûte une image de la Route du Rhum, baie comprise, à côté de la cour ordinaire,
    /// scène par scène de la planche : cargo test --release chrono_baie -- --ignored --nocapture
    #[test]
    #[ignore]
    fn chrono_baie() {
        use std::time::Instant;
        let n = 200;
        for (cw, ch) in [(9i32, 19i32), (14, 30)] {
            let (w, h) = (144 * cw, 16 * ch);
            let mut px = vec![0u32; (w * h) as usize];
            for (i, (activite, tick, monde)) in super::scenes().into_iter().enumerate() {
                if monde.rhum.is_none() && i != 0 {
                    continue;
                }
                let mut s = SceneForge::new();
                s.recevoir(Etat { recadrage: Recadrage::Full, extra: 72, lit: true, activite, tick, monde });
                let mut image = Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (cw as u32, ch as u32) };
                s.peindre(&mut image, 0.15, true);
                let t = Instant::now();
                for _ in 0..n {
                    std::hint::black_box(s.peindre(&mut image, 0.15, false));
                }
                println!("{cw}×{ch}, scène {i} : {:.3} ms l'image", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
            }
        }
    }
}

#[cfg(test)]
mod chrono {
    use super::super::cellules::{peindre, Cible};
    use super::super::monde::*;
    use super::super::Forge;
    use std::time::Instant;

    /// Où passe le temps d'une image : cargo test --release chrono -- --ignored --nocapture
    #[test]
    #[ignore]
    fn chrono() {
        let mut w = Monde { clock: 1, ..Monde::default() };
        w.apprentices = (0..3).map(|i| Petit { seed: 3 + 4 * i, colour: Lettre(b'P'), age: 20 + 30 * i, leaving: None }).collect();
        let mut f = Forge::default();
        let n = 300;
        for (nom, lit) in [("sans lumière", false), ("avec lumière", true)] {
            let t = Instant::now();
            for k in 0..n {
                let w = w.plus_tard(k);
                std::hint::black_box(f.frame(Recadrage::Full, Activite::Running, k, &w, lit, 72));
            }
            println!("frame {nom} : {:.3} ms", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
        }
        let mut cour = super::super::cour::Cour::default();
        let t = Instant::now();
        for k in 0..n {
            std::hint::black_box(cour.outdoors(&w.plus_tard(k), true, 54, 144));
        }
        println!("dont la cour : {:?} pixels mobiles", cour.mobiles());
        println!("dont la cour : {:.3} ms", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
        let (cw, ch, cols) = (9, 19, 144usize);
        let mut px = vec![0u32; cols * 9 * 16 * 19];
        let mut avant: Option<Vec<u32>> = None;
        let (mut tp, mut aire, mut nz) = (0.0, 0i64, 0usize);
        for k in 0..n {
            let cells = f.frame(Recadrage::Full, Activite::Running, k, &w.plus_tard(k), true, 72);
            let t = Instant::now();
            let mut cible = Cible { pixels: &mut px, w: cols * 9, h: 16 * 19 };
            if let Some((a, b, c, d)) = peindre(&mut cible, &cells, avant.as_deref(), cols, 0, 0, cw, ch) {
                aire += ((c - a) * (d - b)) as i64;
                nz += 1;
            }
            tp += t.elapsed().as_secs_f64();
            avant = Some(cells);
        }
        // les cellules qui changent vraiment, par activité, et leurs colonnes extrêmes
        for a in [Activite::Idle, Activite::Running] {
            let (mut av, mut ch, mut tot) = (None::<Vec<u32>>, 0usize, 0usize);
            let mut parcol = vec![0usize; cols];
            for k in 0..n {
                let c = f.frame(Recadrage::Full, a, k, &w.plus_tard(k), true, 72);
                if let Some(av) = &av {
                    for (i, (x, y)) in c.chunks(3).zip(av.chunks(3)).enumerate() {
                        tot += 1;
                        if x != y {
                            ch += 1;
                            parcol[i % cols] += 1;
                        }
                    }
                }
                av = Some(c);
            }
            let bandes: Vec<String> = parcol.chunks(8).map(|b| format!("{}", b.iter().sum::<usize>() * 100 / (n as usize * 16 * 8))).collect();
            println!("{a:?} : {:.0} % des cellules changent ; par tranche de 8 colonnes (%) : {}", 100.0 * ch as f64 / tot as f64, bandes.join(" "));
        }
        println!("peindre : {:.3} ms, {:.1} zones, {:.0} % de l'image", tp * 1000.0 / n as f64, nz as f64 / n as f64, 100.0 * aire as f64 / n as f64 / (cols * 9 * 16 * 19) as f64);
        // Scorpheus d'après son pet : l'image avec lui, puis lui seul peint
        let (mut ti, mut tpet) = (0.0, 0.0);
        for k in 0..n {
            let t = Instant::now();
            let (_, a, _) = f.image(Recadrage::Full, Activite::Running, k, &w.plus_tard(k), true, 72, true);
            ti += t.elapsed().as_secs_f64();
            let t = Instant::now();
            super::super::pet::peindre(&a[0], &mut px, cols * 9, 16 * 19, 0, cw, ch);
            tpet += t.elapsed().as_secs_f64();
        }
        println!("image avec le pet : {:.3} ms ; le pet peint : {:.3} ms", ti * 1000.0 / n as f64, tpet * 1000.0 / n as f64);
    }
}
