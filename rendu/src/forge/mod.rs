//! La forge de Scorpheus, dessinée par l'appli : le monde changé en cellules (des demi-blocs
//! et des glyphes plus fins, à la couleur près), comme hooks/themes/forge.ts les dessinait
//! pour le terminal. Völund la compile telle quelle ; son cerveau (`src/cerveau/`) lui donne
//! le monde de chaque session (`Etat`). Les fichiers `hooks/…` et `tools/*.mts` que citent les
//! en-têtes sont ceux de l'ancien mod d'où la forge a été portée : retirés le 15-11-2026,
//! l'historique les garde jusqu'au commit 2fa375b.

pub mod accessoires;
pub mod atelier;
pub mod baie;
pub mod bateaux;
pub mod belvedere;
pub mod cellules;
pub mod chat;
pub mod cour;
pub mod gerbe;
pub mod interieur;
pub mod jauges;
pub mod lumiere;
pub mod cadeau;
pub mod chouette;
pub mod dragon;
pub mod dragonnet;
pub mod louveteau;
pub mod paysage;
pub mod monde;
pub mod pet;
pub mod pixels;
pub mod planche;
pub mod poses;
pub mod trace;


use atelier::{compose, Contexte, C, GROW, IMPACT, ROWS, SH, SW, YARD};
use monde::{Activite, Monde, Perso, Recadrage};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Faites sur le GPU, les couches gardent aussi l'image aplatie du processeur, pour la comparer à la relecture du GPU
/// (`ctl gpu scenes`, §15.144).
pub static VERIFIER: AtomicBool = AtomicBool::new(false);
/// Toutes les colonnes en lettres, l'intérieur fin compris (le test de l'étape 2 s'y compare).
static TOUTES_LES_LETTRES: AtomicBool = AtomicBool::new(false);
/// Les sprites peints dans le calque comme avant l'étape 1, sans liste (le test de la liste s'y compare).
static SPRITES_DANS_SUR: AtomicBool = AtomicBool::new(false);
/// Les images faites la cour seule en lettres (le même test vérifie qu'il en a fait).
#[cfg(test)]
static COUR_SEULE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Où se pose une couche faite à la résolution d'art (§15.144) : le pixel d'écran `(px, py)` de `zone` prend le pixel
/// d'art `((px + dx) / grain, py / grain)` s'il tombe dans les colonnes `gx`, sur `aw` × `ah` pixels d'art.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceArt {
    pub aw: usize,
    pub ah: usize,
    pub grain: usize,
    pub dx: i32,
    pub gx: (usize, usize),
    pub zone: (i32, i32, i32, i32),
}

/// Une rangée d'art `ay` agrandie au plus proche dans `ligne` (l'écran), sur les colonnes de la zone de `p`.
fn etaler(ligne: &mut [u32], art: &[u32], p: &PlaceArt, ay: usize) {
    let (x0, x1) = (p.zone.0.max(0) as usize, (p.zone.2.max(0) as usize).min(ligne.len()));
    if ay >= p.ah || p.grain == 0 {
        ligne[x0.min(x1)..x1].fill(0);
        return;
    }
    let source = &art[ay * p.aw..(ay + 1) * p.aw];
    let (ga, gb) = (p.gx.0, p.gx.1.min(p.aw));
    let debut = (x0 as i32 + p.dx).max(0) as usize;
    let (mut g, mut r) = (debut / p.grain, debut % p.grain);
    for d in &mut ligne[x0.min(x1)..x1] {
        *d = if g >= ga && g < gb { source[g] } else { 0 };
        r += 1;
        if r == p.grain {
            r = 0;
            g += 1;
        }
    }
}

/// L'image aplatie (§15.144) dans la zone `(x0, y0, x1, y1)` de `pixels` : chaque pixel prend sa cellule si elle est
/// opaque, sinon ce que les couches d'art posent dessous (l'intérieur, la cour), puis les détails fins par-dessus.
/// `w` × `h` pixels.
fn aplatir_dans(pixels: &mut [u32], cellules: &[u32], w: usize, h: usize, couches: &[(&[u32], &PlaceArt)], details: &[(usize, u32)], zone: (usize, usize, usize, usize)) {
    let (zx0, zy0, zx1, zy1) = (zone.0.min(w), zone.1.min(h), zone.2.min(w), zone.3.min(h));
    if zx0 >= zx1 || zy0 >= zy1 {
        return;
    }
    let mut ligne = vec![0u32; w];
    for py in zy0..zy1 {
        for (art, p) in couches {
            if art.len() < p.aw * p.ah {
                continue;
            }
            let (y0, y1) = (p.zone.1.max(0) as usize, p.zone.3.max(0) as usize);
            if py >= y0 && py < y1 {
                if py == y0 || py == zy0 || py % p.grain.max(1) == 0 {
                    etaler(&mut ligne, art, p, py / p.grain.max(1));
                }
            } else if py == y1 || py == zy0 {
                let (x0, x1) = (p.zone.0.max(0) as usize, (p.zone.2.max(0) as usize).min(w));
                ligne[x0.min(x1)..x1].fill(0);
            }
        }
        let (source, sortie) = (&cellules[py * w + zx0..py * w + zx1], &mut pixels[py * w + zx0..py * w + zx1]);
        for ((o, &c), &a) in sortie.iter_mut().zip(source).zip(&ligne[zx0..zx1]) {
            *o = if c >> 24 != 0 { c } else { a };
        }
    }
    for &(i, c) in details {
        let (x, y) = (i % w.max(1), i / w.max(1));
        if x >= zx0 && x < zx1 && y >= zy0 && y < zy1 {
            if let Some(d) = pixels.get_mut(i) {
                *d = c;
            }
        }
    }
}

/// Efface la zone `(l, t, r, b)` de `px` (`w` × `h`).
fn effacer(px: &mut [u32], w: usize, h: usize, (l, t, r, b): (i32, i32, i32, i32)) {
    let (x0, x1) = (l.clamp(0, w as i32) as usize, r.clamp(0, w as i32) as usize);
    for y in t.clamp(0, h as i32) as usize..b.clamp(0, h as i32) as usize {
        px[y * w + x0..y * w + x1.max(x0)].fill(0);
    }
}

/// Les cellules qui changent de `avant` à `cells` (`cols` par rangée, `cw` × `ch` pixels), en rectangles : les suites
/// d'une rangée, prolongées sur la rangée d'en dessous quand elles y sont les mêmes. Toutes, sans `avant`.
fn cellules_changees(cells: &[u32], avant: Option<&[u32]>, cols: usize, cw: i32, ch: i32) -> Vec<(i32, i32, i32, i32)> {
    let mut rects: Vec<(i32, i32, i32, i32)> = Vec::new();
    let rows = cells.len() / 3 / cols.max(1);
    let mut dessus: Vec<usize> = Vec::new();
    for row in 0..rows {
        let mut ici = Vec::new();
        let mut debut: Option<usize> = None;
        for col in 0..=cols {
            let change = col < cols && {
                let n = row * cols + col;
                avant.is_none_or(|a| a.get(3 * n..3 * n + 3) != Some(&cells[3 * n..3 * n + 3]))
            };
            match (change, debut) {
                (true, None) => debut = Some(col),
                (false, Some(d)) => {
                    debut = None;
                    let (x0, x1, y) = (d as i32 * cw, col as i32 * cw, row as i32 * ch);
                    if let Some(&i) = dessus.iter().find(|&&i| rects[i].0 == x0 && rects[i].2 == x1 && rects[i].3 == y) {
                        rects[i].3 += ch;
                        ici.push(i);
                    } else {
                        rects.push((x0, y, x1, y + ch));
                        ici.push(rects.len() - 1);
                    }
                }
                _ => {}
            }
        }
        dessus = ici;
    }
    rects
}

/// Les couches de la dernière image faite en couches (§15.144), telles que Völund les pose sur le GPU : les cellules
/// (et ce qui en a changé), l'intérieur et la cour à la résolution d'art, et les rectangles du dessus, où l'image finie
/// fait foi (sprites, lumière, détails fins de la pièce).
#[allow(dead_code)]
pub struct Couches<'a> {
    pub cellules: &'a [u32],
    pub cellules_zones: &'a [(i32, i32, i32, i32)],
    /// les cellules en mots (le caractère, l'encre, le fond ; `cellules_cols` par rangée), de `cellule` pixels chacune :
    /// ce que le shader `CELLULES` de Völund dessine (CHANTIER_DIORAMA_GPU.md, étape 2). `cellules` n'a de pixels que
    /// sous `VERIFIER`
    pub cellules_mots: &'a [u32],
    pub cellules_cols: usize,
    pub cellule: (i32, i32),
    pub interieur: Option<(&'a [u32], PlaceArt)>,
    pub cour: Option<(&'a [u32], PlaceArt)>,
    /// l'intérieur pour le shader (étape 3), à la place de `interieur`
    pub interieur_gpu: Option<InterieurGpu<'a>>,
    /// la cour coupée pour le GPU (étape 5) : `cour` n'a que ce qui passe derrière l'arbre
    pub cour_gpu: Option<CourGpu<'a>>,
    /// les sprites et les détails fins, posés par-dessus (prémultipliés, transparents ailleurs), et ce qui en a changé
    pub sur: &'a [u32],
    pub sur_sales: &'a [(i32, i32, i32, i32)],
    /// la gerbe d'étincelles, ajoutée, et ce qui en a changé
    pub ajout: &'a [u32],
    pub ajout_sales: &'a [(i32, i32, i32, i32)],
    /// la lumière dans l'air, que le GPU ajoute
    pub lumiere: &'a lumiere::LumiereGpu,
    /// les sprites, posés par-dessus `sur` dans cet ordre (Völund, CHANTIER_DIORAMA_GPU.md, étape 1)
    pub sprites: &'a [pet::SpriteGpu],
}

/// L'intérieur que le GPU projette (§15.144, étape 3) : ses matériaux à la résolution d'art (0xMMRRGGBB, `MM` le mode
/// d'éclairage : mur, sol, plein, lueur), ses trois grilles de lumière (`YARD` × `SH` chacune, l'une sous l'autre), et
/// de quoi refaire les poids de la projection (`interieur.rs`, `peindre_en`).
#[allow(dead_code)]
pub struct InterieurGpu<'a> {
    pub mat: &'a [u32],
    /// le tic où chaque tuile de `mat` (`tuile` pixels de côté, `tx` par rangée) a pu changer, et le tic en cours
    /// (`interieur::Tuiles`) : Völund ne compare que les tuiles plus jeunes que son dernier envoi
    pub tics: &'a [u64],
    pub tic: u64,
    pub tx: i32,
    pub tuile: i32,
    pub grilles: &'a [[f32; 4]],
    pub place: PlaceArt,
    pub grain: f32,
    pub cw: f32,
    pub demi: f32,
    pub yard: i32,
    pub sh: i32,
}

/// La cour coupée pour le GPU (§15.144, étape 5) : la forme de l'arbre au repos (et sa version, qui avance quand
/// elle est refaite), son balancement, et ce qui passe devant lui, à la place de la cour (`Couches::cour`).
#[allow(dead_code)]
pub struct CourGpu<'a> {
    pub arbre: &'a [u32],
    pub arbre_version: u64,
    pub balance: paysage::ArbreGpu,
    pub haut: &'a [u32],
    /// le tic où chaque tuile de `haut` (`haut_tuile` de côté, `haut_tx` par rangée) a pu changer, et le tic en cours
    pub haut_tics: &'a [u64],
    pub haut_tic: u64,
    pub haut_tx: usize,
    pub haut_tuile: usize,
    /// la roue du moulin pour son shader : sa table (et sa version), et la roue de l'image
    pub roue: Option<(&'a [[f32; 4]], u64, paysage::RoueGpu)>,
    /// la version du fond immobile (`Couches::cour`), ses masques, le ciel et les cascades pour leurs shaders, et les
    /// oiseaux sur leur calque avec ce qui en a changé
    pub fond_version: u64,
    pub masques: &'a [u32],
    pub ciel: &'a paysage::CielGpu,
    pub cascades: &'a [paysage::CascadeGpu],
    pub derriere: &'a [u32],
    pub derriere_sales: &'a [(i32, i32, i32, i32)],
}

/// Les couches de la forge, chronométrées (§15.144, étape 0), dans l'ordre de `TEMPS`.
pub const COUCHES: [&str; 8] = ["forge:image", "forge:cellules", "forge:interieur", "forge:cour", "forge:belvedere", "forge:sprites", "forge:lumiere", "forge:aplatir"];
/// Le temps passé dans chaque couche depuis le lancement, en ns : Völund le montre dans `ctl compteurs`.
pub static TEMPS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];

struct Chrono(usize, std::time::Instant, #[allow(dead_code)] Zone);

/// Un profileur branché par l'appli qui compile la forge (Völund : Tracy, CHANTIER_DIORAMA_GPU.md) : `profil` ouvre une
/// zone de sa frise, fermée en tombant. Sans profileur, une lecture atomique et rien d'autre.
static ZONES: std::sync::OnceLock<fn(&'static str) -> Box<dyn std::any::Any>> = std::sync::OnceLock::new();

/// Branche le profileur de l'appli : `ouvrir` rend la zone ouverte, qui se ferme quand elle tombe.
#[allow(dead_code)]
pub fn brancher_zones(ouvrir: fn(&'static str) -> Box<dyn std::any::Any>) {
    let _ = ZONES.set(ouvrir);
}

/// Une zone de la frise du profileur, s'il y en a un.
pub struct Zone(#[allow(dead_code)] Option<Box<dyn std::any::Any>>);

#[inline]
pub fn profil(nom: &'static str) -> Zone {
    Zone(ZONES.get().map(|f| f(nom)))
}

impl Drop for Chrono {
    fn drop(&mut self) {
        TEMPS[self.0].fetch_add(self.1.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }
}

fn chrono(couche: usize) -> Chrono {
    Chrono(couche, std::time::Instant::now(), profil(COUCHES[couche]))
}

/// Le temps passé dans chaque couche, en µs.
#[allow(dead_code)]
pub fn temps() -> impl Iterator<Item = (&'static str, u64)> {
    COUCHES.iter().zip(&TEMPS).map(|(n, t)| (*n, t.load(Ordering::Relaxed) / 1000))
}

/// D'elle au plus proche de ses invités, en pixels de forge : sa demi-largeur, robes comprises,
/// et celle d'un loup.
const A_COTE: f32 = 21.0;

/// Les fenêtres sur la scène, de la plus large : le bandeau montre la plus large qui tient.
pub const fn crop(c: Recadrage) -> (i32, i32) {
    match c {
        Recadrage::Full => (0, SW),
        Recadrage::Compact => (14, SW), // l'enclume, Scorpheus et la cour
        Recadrage::Solo => (29, YARD),  // Scorpheus seul
    }
}

/// Ce que la forge garde d'une image à l'autre : la cour immobile, la chute des lampes.
#[derive(Default)]
pub struct Forge {
    ctx: Contexte,
    cour: cour::Cour,
    chutes: lumiere::Chutes,
    /// les lueurs de la dernière image, que SceneForge pose au vrai pixel (lumiere::halos)
    pub lueurs: Vec<lumiere::Lueur>,
    /// le jour qui entre par la fenêtre à la dernière image (lumiere::rai)
    pub jour: Option<([f32; 3], f32)>,
    /// la panthère de la dernière image, ce qu'elle montre et la lumière sur elle, que SceneForge peint (chat.rs) quand
    /// les personnages se peignent au pixel ; chez Galadriel, son belvédère la peint
    pub chat: Option<(monde::Chat, chat::Vue, Option<pet::Eclairage>)>,
    /// de quel côté elle allait, pour son demi-tour
    suivi_chat: chat::Suivi,
    /// les louveteaux de la dernière image et la lumière sur eux, peints au pixel d'art comme elle (louveteau.rs)
    pub louveteaux: Vec<(louveteau::Vu, Option<pet::Eclairage>)>,
    /// les chouettes messagères mécaniques de la dernière image et la lumière sur elles (chouette.rs)
    pub chouettes: Vec<(chouette::Vol, Option<pet::Eclairage>)>,
    /// le cadeau des agents dans la cour et la lumière sur lui (cadeau.rs)
    pub cadeaux: Vec<(monde::Don, Option<pet::Eclairage>)>,
    /// leur coin de cour (le milieu de l'enclume) et la lumière dessus
    pub coin: Option<(i32, Option<pet::Eclairage>)>,
    /// carte d'éclairage continu de la pièce pour `interieur.rs`
    pub grille_lumiere: Option<lumiere::GrilleLumiere>,
    /// dernière pose calculée pour `interieur.rs`
    pub pose: Option<poses::Pose>,
}

impl Forge {
    /// Les cellules d'une image : trois mots par cellule (caractère, encre, fond), rangée après
    /// rangée. `extra` : les colonnes que la fenêtre a en plus, pour un recadrage qui finit
    /// par la cour : elle s'élargit d'autant (GROW au plus).
    #[cfg(test)]
    pub fn frame(&mut self, c: Recadrage, activity: Activite, tick: i64, world: &Monde, lit: bool, extra: i32) -> Vec<u32> {
        self.image(c, activity, tick, world, lit, extra, false).0
    }

    /// Comme `frame` ; avec `pet`, la scène sans Scorpheus en lettres ni étincelles en lettres,
    /// et ce qui se peint par-dessus : lui et ses invités tels que pet.rs les peint (la case du
    /// moment, la place, la lumière autour), et le coup de marteau qui tombe à ce tic (combien
    /// d'étincelles).
    #[allow(clippy::too_many_arguments)]
    pub fn image(&mut self, c: Recadrage, activity: Activite, tick: i64, world: &Monde, lit: bool, extra: i32, pet: bool) -> (Vec<u32>, Vec<pet::Acteur>, Option<usize>) {
        let gala = world.galadriel();
        let interieur_fin = lit && self.cour.fin && !(gala && pet) && pet;
        self.ctx.pet = pet;
        self.ctx.interieur_fin = interieur_fin;
        self.lueurs.clear();
        self.jour = None;
        self.grille_lumiere = None;
        self.chat = if pet && !gala { world.cat.clone().map(|c| (c.clone(), self.suivi_chat.vue(&c, world.clock), None)) } else { None };
        let (x0, x1) = crop(c);
        let width = if x1 == SW { SW + extra.clamp(0, GROW) } else { SW };
        let _z = profil("image:pose");
        let p = poses::pose_of(activity, tick, world);
        self.pose = Some(p);
        drop(_z);
        self.ctx.louveteaux.borrow_mut().clear();
        self.ctx.chouettes.borrow_mut().clear();
        self.ctx.cadeaux.borrow_mut().clear();
        let _z = profil("image:compose");
        let scene = compose(&mut self.ctx, &mut self.cour, &p, world, tick, false, width);
        drop(_z);
        self.louveteaux = self.ctx.louveteaux.borrow_mut().drain(..).map(|c| (c, None)).collect();
        self.chouettes = self.ctx.chouettes.borrow_mut().drain(..).map(|c| (c, None)).collect();
        self.cadeaux = self.ctx.cadeaux.borrow_mut().drain(..).map(|c| (c, None)).collect();
        self.coin = self.ctx.coin.get().map(|s| (s, None));
        let fin = if x1 == SW { width } else { x1 };
        let coup = if pet && p.sparks_age == Some(0) { p.spark_count.map(|n| n as usize) } else { None };
        // au milieu de la place du personnage en lettres (16 de large), les pattes au sol ; ses
        // invités ensuite, par-dessus lui, comme la scène les dessinait
        // chacun dans son corps : Galadriel chez elle comme en visite (le monde d'un invité porte
        // le sien, atelier.rs), Scorpheus sinon
        let acteur = |a: Activite, t: i64, w: &Monde, x: i32| {
            if w.galadriel() {
                // elle flotte : un pixel d'écran de haut en bas, lentement
                let (rangee, image) = pet::moment_galadriel(a, t, w);
                let houle = 0.5 + 0.5 * (w.clock as f32 * 0.35).sin();
                return pet::Acteur { rangee, image, x: (x + 8) as f32, y: SH as f32 - 0.7 - 0.45 * houle, eclairage: None, cape: b'O', accessoire: monde::Accessoire::Aucun, perso: Perso::Galadriel };
            }
            let (rangee, image) = pet::moment(a, t, w);
            pet::Acteur { rangee, image, x: (x + 8) as f32 + pet::decalage(a, w), y: SH as f32, eclairage: None, cape: w.cape[1].0, accessoire: w.accessory, perso: Perso::Scorpheus }
        };
        let _z = profil("image:acteurs");
        let mut acteurs: Vec<pet::Acteur> = Vec::new();
        if pet {
            // la session qui montre la Route du Rhum : lui en ciré jaune, ses invités dans leurs capes
            let cire = world.rhum.is_some();
            if !world.absent && gala {
                acteurs.push(acteur(activity, tick, world, C.0 + world.x));
            } else if !world.absent {
                let mut lui = acteur(activity, tick, world, C.0 + world.x);
                if cire {
                    lui.cape = CIRE;
                }
                acteurs.push(lui);
            }
            let mut invites: Vec<_> = self.ctx.invites.iter().map(|v| acteur(v.activite, v.tick, &v.monde, v.x)).collect();
            // ses robes sont larges : un invité dont la place tomberait sur elle se tient à côté,
            // et les autres d'autant, pour garder leur rang
            if let Some(elle) = acteurs.first().filter(|a| a.perso == Perso::Galadriel).map(|a| a.x) {
                let d = invites.iter().map(|a| elle + A_COTE - a.x).fold(0.0, f32::max);
                for a in &mut invites {
                    a.x += d;
                }
            }
            acteurs.extend(invites);
        }
        drop(_z);
        // chez Galadriel, le belvédère se peint au vrai pixel sur les colonnes de la forge : ses
        // cellules restent vides, ni dessinées ni éclairées
        let debut = if gala && pet { x0.max(belvedere::FIN).min(fin) } else { x0 };
        if !lit {
            return (vides_avant(pixels::to_cells(&scene, &accessoires::PALETTE, debut, fin, None), debut - x0, fin - debut), acteurs, coup);
        }
        let _z = profil("image:dehors");
        let actor = if pet { pixels::Grille::new(SW, SH) } else { compose(&mut self.ctx, &mut self.cour, &p, world, tick, true, SW) };
        let dehors = self.cour.outdoors(world, activity == Activite::Running, YARD, width);
        drop(_z);
        // ce qui porte une ombre : l'enclume et ce qui pose dessus, et ceux qui se tiennent dans la pièce
        let corps: Vec<f32> = acteurs.iter().map(|a| a.x).collect();
        let _z = profil("image:ombres");
        let ombre = lumiere::ombres(&scene, &actor, &corps, &p, interieur_fin);
        drop(_z);
        let _z = profil("image:lumiere");
        let mut lumiere = lumiere::LumiereForge::new(&mut self.chutes, &p, world, tick, &actor, &dehors, ombre, interieur_fin);
        drop(_z);
        let _z = profil("image:grille");
        // chez Galadriel, son belvédère couvre la forge : pas de foyer à faire luire
        if !(gala && pet) {
            self.lueurs = lumiere.lueurs();
            self.jour = lumiere.jour();
            if interieur_fin {
                self.grille_lumiere = Some(lumiere.grille());
            }
        }
        drop(_z);
        let _z = profil("image:eclairages");
        let (ciel, porte) = cour::lumiere_dehors(world);
        for a in &mut acteurs {
            let mut e = lumiere.eclairage(a.x as i32 - 15, 0, 30, SH);
            dehors_au_ciel(&mut e, ciel, porte, a.perso);
            a.eclairage = Some(e);
        }
        if let Some((s, e)) = self.coin.as_mut() {
            let (x, y, w, h) = louveteau::emprise_coin(*s, SH);
            let mut l = lumiere.eclairage(x, y, w, h);
            dehors_au_ciel(&mut l, ciel, porte, Perso::Scorpheus);
            *e = Some(l);
        }
        for (c, e) in self.cadeaux.iter_mut() {
            let (x, y, w, h) = cadeau::emprise(c);
            let mut l = lumiere.eclairage(x, y, w, h);
            dehors_au_ciel(&mut l, ciel, porte, Perso::Scorpheus);
            *e = Some(l);
        }
        for (c, e) in self.chouettes.iter_mut() {
            let (x, y, w, h) = chouette::emprise(c);
            let mut l = lumiere.eclairage(x, y, w, h);
            dehors_au_ciel(&mut l, ciel, porte, Perso::Scorpheus);
            *e = Some(l);
        }
        for (c, e) in self.louveteaux.iter_mut() {
            let (x, y, w, h) = louveteau::emprise(c);
            let mut l = lumiere.eclairage(x, y, w, h);
            dehors_au_ciel(&mut l, ciel, porte, Perso::Scorpheus);
            *e = Some(l);
        }
        if let Some((cat, _, e)) = self.chat.as_mut() {
            let (x, y, w, h) = chat::emprise(cat);
            let mut l = lumiere.eclairage(x, y, w, h);
            dehors_au_ciel(&mut l, ciel, porte, Perso::Scorpheus);
            *e = Some(l);
        }
        drop(_z);
        let _z = profil("image:to_cells");
        // l'intérieur fin se peint sous des cellules vides : s'il n'y a aucune lettre, seule la cour se fait en lettres
        // (le montant de la porte, la neige ; CHANTIER_DIORAMA_GPU.md, étape 2)
        let interieur = YARD.clamp(debut, fin);
        let debut = if interieur_fin && !TOUTES_LES_LETTRES.load(Ordering::Relaxed) && pixels::colonnes_vides(&scene, &accessoires::PALETTE, debut, interieur) {
            #[cfg(test)]
            COUR_SEULE.fetch_add(1, Ordering::Relaxed);
            interieur
        } else {
            debut
        };
        (vides_avant(pixels::to_cells(&scene, &accessoires::PALETTE, debut, fin, Some(&mut lumiere)), debut - x0, fin - debut), acteurs, coup)
    }
}

/// Un peintre du processeur saisi dans une image à lui (CHANTIER_DIORAMA_GPU.md, étape 1) : sa place commence à la
/// colonne de forge `gx` et en a `large`, deux de marge de chaque côté ; il peint comme dans l'image entière, la
/// première colonne montrée devenant la sienne. Rend le sprite de ce qu'il a couvert, déjà éclairé.
fn saisir(h: usize, x0: i32, cw: i32, gx: i32, large: i32, peindre: impl FnOnce(&mut [u32], usize, i32) -> Option<(i32, i32, i32, i32)>) -> Option<pet::SpriteGpu> {
    let gauche = gx - 2;
    let w = ((large + 4) * cw).max(1) as usize;
    let mut px = vec![0u32; w * h];
    let (l, t, r, b) = peindre(&mut px, w, gauche)?;
    let (l, t, r, b) = (l.max(0), t.max(0), r.min(w as i32), b.min(h as i32));
    if l >= r || t >= b {
        return None;
    }
    let mut v = Vec::with_capacity(((r - l) * (b - t)) as usize);
    for y in t..b {
        v.extend_from_slice(&px[y as usize * w + l as usize..y as usize * w + r as usize]);
    }
    Some(pet::SpriteGpu { image: pet::ImageSprite::Libre(std::sync::Arc::new(v), (r - l) as u32, (b - t) as u32, 0), x: (gauche - x0) * cw + l, y: t, grain: 1, lumiere: pet::LumiereSprite::Aucune })
}

/// Les sprites de l'image pour le GPU, dans l'ordre où `peindre_sprites` les peint après les jauges : les cadeaux, le
/// chat, les louveteaux, les acteurs, les chouettes, les chapeaux. Le chat et les acteurs partent sans lumière (leur
/// pose, leur case), le GPU l'applique ; les autres, rares, sont saisis déjà peints.
#[allow(clippy::too_many_arguments)]
fn sprites_gpu(forge: &Forge, acteurs: &[pet::Acteur], fete: Option<monde::Fete>, monde: &Monde, h: usize, x0: i32, cw: i32, ch: i32) -> Vec<pet::SpriteGpu> {
    let mut l = Vec::new();
    let _z = profil("sp:cadeaux");
    for (c, e) in &forge.cadeaux {
        let (x, _, large, _) = cadeau::emprise(c);
        l.extend(saisir(h, x0, cw, x, large, |px, w, g| cadeau::peindre(c, e.as_ref(), px, w, h, g, cw, ch)));
    }
    drop(_z);
    let _z = profil("sp:chat");
    if let Some((cat, v, e)) = &forge.chat {
        l.extend(chat::sprites(cat, v, e.as_ref(), x0, cw, ch));
    }
    drop(_z);
    let _z = profil("sp:louveteaux");
    if let Some((s, e)) = &forge.coin {
        let (x, _, large, _) = louveteau::emprise_coin(*s, SH);
        l.extend(saisir(h, x0, cw, x, large, |px, w, g| louveteau::peindre_coin(*s, SH, monde.clock, e.as_ref(), px, w, h, g, cw, ch)));
    }
    for (c, e) in &forge.louveteaux {
        let (x, _, large, _) = louveteau::emprise(c);
        l.extend(saisir(h, x0, cw, x, large, |px, w, g| louveteau::peindre(c, e.as_ref(), px, w, h, g, cw, ch)));
    }
    drop(_z);
    let _z = profil("sp:acteurs");
    l.extend(acteurs.iter().filter_map(|a| pet::sprite(a, x0, cw, ch)));
    drop(_z);
    let _z = profil("sp:chouettes");
    for (c, e) in &forge.chouettes {
        let (x, _, large, _) = chouette::emprise(c);
        l.extend(saisir(h, x0, cw, x, large, |px, w, g| chouette::peindre(c, e.as_ref(), px, w, h, g, cw, ch)));
    }
    drop(_z);
    let _z = profil("sp:chapeaux");
    if fete.is_some() {
        for a in acteurs {
            l.extend(saisir(h, x0, cw, a.x as i32 - 15, 30, |px, w, g| interieur::peindre_chapeau_acteur(a, fete, px, w, h, g, cw, ch)));
        }
    }
    l
}

/// Dehors, la lumière du ciel : passé la porte, celle de la pièce (bornée à son dernier pixel)
/// s'efface en quatre pixels de forge, et seule en reste la part qui passe la porte. Galadriel a
/// sa lueur à elle : la nuit ne l'éteint pas.
fn dehors_au_ciel(e: &mut pet::Eclairage, ciel: [f32; 3], porte: f32, perso: Perso) {
    let lueur = if perso == Perso::Galadriel { [0.66, 0.7, 0.86] } else { [0.0; 3] };
    for (i, k) in e.k.iter_mut().enumerate() {
        let x = e.x0 + (i as i32 % e.w);
        if x < YARD {
            continue;
        }
        let t = ((x - YARD + 1) as f32 / 4.0).min(1.0);
        let t = t * t * (3.0 - 2.0 * t);
        for c in 0..3 {
            let dehors = ciel[c] + (k[c] - ciel[c]).max(0.0) * porte * 0.5;
            k[c] = (k[c] + (dehors - k[c]) * t).max(lueur[c] * t);
        }
    }
}

/// Des cellules vides (transparentes) devant chaque rangée : `n` colonnes, puis les `large` données.
fn vides_avant(cells: Vec<u32>, n: i32, large: i32) -> Vec<u32> {
    if n <= 0 {
        return cells;
    }
    let (n, large) = (n as usize, large.max(0) as usize);
    let rows = if large == 0 { ROWS as usize } else { cells.len() / 3 / large };
    let mut out = Vec::with_capacity((n + large) * rows * 3);
    for r in 0..rows {
        for _ in 0..n {
            out.extend_from_slice(&[0x20, pixels::DEFAUT, pixels::DEFAUT]);
        }
        out.extend_from_slice(&cells[r * large * 3..(r + 1) * large * 3]);
    }
    out
}

/// Où se peint la baie de la Route du Rhum dans le bandeau : la cour, de la porte au bord ;
/// rien quand le monde ne la montre pas ou que le recadrage n'a pas de cour.
pub fn cadre_baie(monde: &Monde, x0: i32, cols: usize, cw: i32, ch: i32, h: usize) -> Option<baie::Cadre> {
    monde.rhum?;
    cadre_cour(x0, cols, cw, ch, h)
}

/// Où se peint la cour au vrai pixel (la baie, ou la cour fine) : de la porte au bord ; rien sans cour.
pub fn cadre_cour(x0: i32, cols: usize, cw: i32, ch: i32, h: usize) -> Option<baie::Cadre> {
    let debut = YARD - x0;
    if debut < 0 || debut >= cols as i32 {
        return None;
    }
    Some(baie::Cadre {
        left: debut * cw,
        w: ((cols as i32 - debut) * cw) as usize,
        h: ((ROWS * ch) as usize).min(h),
        cw: cw as f32,
        demi: ch as f32 / 2.0,
        from: YARD as f32,
        to: (x0 + cols as i32) as f32,
    })
}

impl Monde {
    /// Le monde `e` tics plus tard, tel que l'appli le voit passer entre deux messages du
    /// cerveau : l'horloge et tous les âges avancent (le pendant de `later` de l'ancien register.tsx ;
    /// un écart entre les deux ne coûte qu'un message de plus).
    pub fn plus_tard(&self, e: i64) -> Monde {
        let mut w = self.clone();
        if e == 0 {
            return w;
        }
        w.clock += e;
        if w.turn_ticks > 0 {
            w.turn_ticks += e;
        }
        w.bell_age = w.bell_age.map(|a| a + e);
        for c in &mut w.apprentices {
            match c.leaving.as_mut() {
                Some(l) => *l += e,
                None => c.age += e,
            }
        }
        for g in &mut w.guests {
            g.tick += e;
        }
        if let Some(c) = w.cat.as_mut() {
            c.age += e;
        }
        if let Some(g) = w.gift.as_mut() {
            g.age += e;
        }
        if let Some(m) = w.messenger.as_mut() {
            m.age += e;
        }
        if let Some(a) = w.cable.as_mut() {
            *a += e;
        }
        if let Some(a) = w.soupape.as_mut() {
            *a += e;
        }
        if let Some(r) = w.rod.as_mut() {
            for a in [r.repos.as_mut(), r.gaz.as_mut(), r.cale.as_mut(), r.reprise.as_mut().map(|x| &mut x.0)].into_iter().flatten() {
                *a += e;
            }
            for s in &mut r.sorties {
                s.age += e;
            }
        }
        if let Some(r) = w.rare.as_mut() {
            r.age += e;
        }
        if let Some(f) = w.rhum_fete.as_mut() {
            f.age += e;
        }
        w
    }
}

/// Ce que le cerveau dit du bandeau d'une session : le recadrage, la lumière, le moment.
pub struct Etat {
    pub recadrage: Recadrage,
    pub extra: i32,
    pub lit: bool,
    pub activite: Activite,
    pub tick: i64,
    pub monde: Monde,
}

#[cfg(test)]
impl Etat {
    /// « <recadrage> <extra> <lumière 0|1> <moment> <tic> <monde en JSON> » : la ligne de l'ancien mod,
    /// gardée pour que les essais décrivent un monde en une ligne.
    fn lire(texte: &str) -> Result<Etat, String> {
        let mut m = texte.splitn(6, ' ');
        let mut mot = || m.next().ok_or_else(|| "ligne courte".to_string());
        let recadrage = Recadrage::de(mot()?).ok_or("recadrage inconnu")?;
        let extra = mot()?.parse::<i32>().map_err(|e| e.to_string())?;
        let lit = mot()? == "1";
        let activite = Activite::de(mot()?).ok_or("moment inconnu")?;
        let tick = mot()?.parse::<i64>().map_err(|e| e.to_string())?;
        let monde = serde_json::from_str::<Monde>(mot()?).map_err(|e| e.to_string())?;
        Ok(Etat { recadrage, extra, lit, activite, tick, monde })
    }
}

/// La lettre du ciré jaune (accessoires::PALETTE) : sa tenue pendant la Route du Rhum.
const CIRE: u8 = b'7';

/// Un tic du monde, en secondes : celui du cerveau (Völund, `cerveau::TICK_MS`).
const TIC: f32 = 0.15;
/// Au-delà de cet écart (en tics) entre l'horloge montrée et celle du cerveau, on la recale.
const ECART_MAX: f64 = 100.0;

/// La forge d'un bandeau : le dernier état reçu, avancé d'un tic toutes les 150 ms, et les cellules
/// déjà peintes (seules celles qui changent sont repeintes, et celles sous Scorpheus).
pub struct SceneForge {
    forge: Forge,
    etat: Option<Etat>,
    /// les secondes passées depuis le dernier état reçu : le monde avance d'un tic toutes les
    /// TIC secondes, au temps réel et non à l'image peinte. Une appli qui peint un peu moins vite
    /// que le cerveau ne compte pas (WM_TIMER à 150 ms en donne moins de 6,67 par seconde) : sinon
    /// chaque état reçu la ramenait de quelques tics en avant, et la baie sautait.
    temps: f32,
    /// l'horloge montrée, en tics : elle suit celle du cerveau sans jamais sauter. Le cerveau compte
    /// ses tics à son minuteur, qui peut prendre du retard ; l'appli compte au temps réel. Recalée
    /// d'un coup à chaque état reçu, la baie sautait de quelques tics, en avant ou en arrière :
    /// elle rattrape l'écart en douceur, et ne recule jamais.
    lisse: Option<f64>,
    /// la dernière horloge montrée, et quand l'appli a dit un saut au journal
    montree: Option<i64>,
    pub saute: Option<(i64, i64)>,
    avant: Vec<u32>,
    gerbe: gerbe::Gerbe,
    baie: baie::Baie,
    /// la cour au vrai pixel, hors Route du Rhum (paysage.rs)
    paysage: paysage::Paysage,
    /// l'intérieur de la forge au pixel d'art `2×2` (interieur.rs)
    interieur: interieur::Interieur,
    belvedere: belvedere::Belvedere,
    /// la vision qui monte de la vasque de Galadriel (belvedere::Vision), posée par l'appli
    pub vision: Option<belvedere::Vision>,
    /// le dragon de Lara, dans le coin du belvédère (belvedere::Dragon), suivi par l'appli
    pub dragon: belvedere::Dragon,
    /// le tic du dernier coup de marteau : un état du cerveau qui le redonne ne frappe pas deux fois
    frappe: i64,
    pub images: u64,
    /// les cellules seules, jamais repeintes par un fond ni un sprite (§15.144) : seules celles qui changent se
    /// repeignent, et l'image s'aplatit de là
    cellules: Vec<u32>,
    /// la dernière image a été faite en couches (hors Galadriel et Route du Rhum)
    en_couches: bool,
    /// ce que les sprites et la lumière ont peint à la dernière image : effacé à celle-ci
    dessus_avant: Option<(i32, i32, i32, i32)>,
    /// les cellules repeintes à la dernière image
    cellules_zones: Vec<(i32, i32, i32, i32)>,
    /// les couches se font pour le GPU (§15.144, étapes 4 et 6) : les sprites sur leur calque, la gerbe sur le sien, la
    /// lumière en paramètres ; l'image aplatie ne se fait plus (sauf `VERIFIER`)
    pub gpu: bool,
    /// le calque des sprites, ses rectangles de la dernière image, et ce qui en a changé à celle-ci
    sur: Vec<u32>,
    sur_rects: Vec<(i32, i32, i32, i32)>,
    sur_sales: Vec<(i32, i32, i32, i32)>,
    /// de même, la gerbe
    ajout: Vec<u32>,
    ajout_rects: Vec<(i32, i32, i32, i32)>,
    ajout_sales: Vec<(i32, i32, i32, i32)>,
    lumiere_gpu: lumiere::LumiereGpu,
    /// les sprites de la dernière image, pour le GPU (étape 1 de Völund), dans l'ordre où ils se posent
    sprites: Vec<pet::SpriteGpu>,
    /// les pixels de `cellules` suivent les mots de `avant` (faux quand seuls les mots sont partis au GPU)
    cellules_a_jour: bool,
    /// les colonnes des cellules de la dernière image
    cols: usize,
    /// la taille des cellules de la dernière image
    cw: i32,
    ch: i32,
}

impl SceneForge {
    /// Le pixel d'art de la cour fine, en pixels d'écran (paysage.rs ; 0 : `paysage::GRAIN`).
    pub fn grain_cour(&mut self, n: usize) {
        self.paysage.grain = n;
    }

    pub fn new() -> Self {
        SceneForge { forge: Forge { cour: cour::Cour::fine(), ..Forge::default() }, paysage: paysage::Paysage::default(), interieur: interieur::Interieur::default(), etat: None, temps: 0.0, lisse: None, montree: None, saute: None, avant: Vec::new(), gerbe: gerbe::Gerbe::default(), baie: baie::Baie::default(), belvedere: belvedere::Belvedere::default(), vision: None, dragon: belvedere::Dragon::default(), frappe: i64::MIN, images: 0, cellules: Vec::new(), en_couches: false, dessus_avant: None, cellules_zones: Vec::new(), gpu: false, sur: Vec::new(), sur_rects: Vec::new(), sur_sales: Vec::new(), ajout: Vec::new(), ajout_rects: Vec::new(), ajout_sales: Vec::new(), lumiere_gpu: Default::default(), sprites: Vec::new(), cellules_a_jour: false, cols: 0, cw: 0, ch: 0 }
    }

    /// Les couches de la dernière image, si elle a été faite en couches (hors Galadriel et Route du Rhum).
    #[allow(dead_code)]
    /// La voiture de la cour roule (ou ce qu'elle a soulevé retombe) : Völund peint alors cette scène à chaque image de
    /// son horloge, et non à sa cadence de 150 ms (user, 08-12 : « plus de FPS » quand elle roule).
    pub fn voiture_roule(&self) -> bool {
        self.paysage.vive
    }

    pub fn couches(&self) -> Option<Couches<'_>> {
        if !self.en_couches || !self.gpu {
            return None;
        }
        Some(Couches {
            cellules: &self.cellules,
            cellules_zones: &self.cellules_zones,
            cellules_mots: &self.avant,
            cellules_cols: self.cols,
            cellule: (self.cw, self.ch),
            interieur: self.interieur.place.filter(|_| !self.interieur.pour_gpu).map(|p| (&self.interieur.art[..], p)),
            interieur_gpu: self.interieur.place.filter(|_| self.interieur.pour_gpu).map(|p| InterieurGpu {
                mat: &self.interieur.mat,
                tics: &self.interieur.mat_tics,
                tic: self.interieur.mat_tic,
                tx: self.interieur.mat_tx,
                tuile: interieur::TUILE,
                grilles: &self.interieur.grilles,
                place: p,
                grain: p.grain as f32,
                cw: self.cw as f32,
                demi: self.ch as f32 / 2.0,
                yard: YARD,
                sh: SH,
            }),
            cour: self.paysage.place.map(|p| (self.paysage.art(), p)),
            cour_gpu: self.paysage.place.filter(|_| self.paysage.coupee).map(|_| CourGpu {
                arbre: &self.paysage.arbre,
                arbre_version: self.paysage.arbre_version,
                balance: self.paysage.balance,
                haut: &self.paysage.haut,
                haut_tics: &self.paysage.haut_tics,
                haut_tic: self.paysage.haut_tic,
                haut_tx: self.paysage.haut_tx,
                haut_tuile: paysage::TUILE_COUR,
                roue: self.paysage.roue_gpu.roue.map(|r| (&self.paysage.roue_gpu.table[..], self.paysage.roue_gpu.version, r)),
                fond_version: self.paysage.fond_version,
                masques: &self.paysage.masques,
                ciel: &self.paysage.ciel_gpu,
                cascades: &self.paysage.cascades_gpu,
                derriere: &self.paysage.derriere,
                derriere_sales: &self.paysage.derriere_sales,
            }),
            sur: &self.sur,
            sur_sales: &self.sur_sales,
            ajout: &self.ajout,
            ajout_sales: &self.ajout_sales,
            lumiere: &self.lumiere_gpu,
            sprites: &self.sprites,
        })
    }

    /// L'image de la dernière composition, dans `pixels` (`w` × `h`) : les cellules, l'intérieur et la cour agrandis au
    /// plus proche sous les transparentes, les détails fins de la pièce par-dessus.
    pub fn aplatir(&self, pixels: &mut [u32], w: usize, h: usize) {
        self.aplatir_zone(pixels, w, h, (0, 0, w, h));
    }

    /// Le banc des shaders de la cour (§15.144, étape 5) : la cour garde aussi ce que le processeur aurait peint à la
    /// place du ciel, des cascades et de la roue, sur des calques à part.
    #[allow(dead_code)]
    pub fn reference_cour(&mut self, oui: bool) {
        self.paysage.reference = oui;
    }

    /// Ces calques de la dernière image.
    #[allow(dead_code)]
    pub fn references_cour(&self) -> &[(&'static str, Vec<u32>)] {
        &self.paysage.references
    }

    /// De même, dans la seule zone `(x0, y0, x1, y1)`.
    fn aplatir_zone(&self, pixels: &mut [u32], w: usize, h: usize, zone: (usize, usize, usize, usize)) {
        let mut couches: Vec<(&[u32], &PlaceArt)> = Vec::new();
        if let Some(p) = &self.interieur.place {
            couches.push((&self.interieur.art, p));
        }
        if let Some(p) = &self.paysage.place {
            couches.push((self.paysage.art(), p));
        }
        let details: &[(usize, u32)] = if self.interieur.place.is_some() { &self.interieur.details } else { &[] };
        aplatir_dans(pixels, &self.cellules, w, h, &couches, details, zone);
    }

    pub fn recevoir(&mut self, etat: Etat) {
        // un écart de plus de 15 s (une session reprise, une appli rechargée) : on la recale
        if self.lisse.is_some_and(|l| (etat.monde.clock as f64 - l).abs() > ECART_MAX) {
            self.lisse = None;
            self.montree = None;
        }
        self.etat = Some(etat);
        self.temps = 0.0;
    }

    /// L'horloge montrée à cette image : celle du cerveau avancée au temps réel, rejointe en
    /// douceur (l'écart comblé en 1,5 s, de 4 fois moins vite à 3 fois plus vite que le temps).
    fn horloge_lisse(&mut self, cible: f64, dt: f32) -> i64 {
        let pas = (dt / TIC) as f64;
        let l = match self.lisse {
            None => cible,
            Some(l) => l + (pas + (cible - l) * (dt as f64 / 1.5).min(1.0)).clamp(pas * 0.25, pas * 3.0),
        };
        self.lisse = Some(l);
        (l + 1e-3).floor() as i64
    }

    /// Les tics passés depuis le dernier état reçu (le millième rattrape la somme des dt en f32).
    fn depuis(&self) -> i64 {
        (self.temps / TIC + 1e-3).floor() as i64
    }

    /// L'horloge du monde à la prochaine image, telle que l'appli l'a avancée depuis le dernier
    /// état ; rien pour un bandeau qu'elle n'a pas peint depuis (caché, il n'avance pas).
    #[cfg(test)]
    pub fn horloge(&self) -> Option<i64> {
        self.etat.as_ref().filter(|_| self.temps > 0.0).map(|e| e.monde.clock + self.depuis())
    }
}

impl crate::scene::Scene for SceneForge {
    fn peindre(&mut self, image: &mut crate::scene::Image, dt: f32, neuve: bool) -> Option<windows::Win32::Foundation::RECT> {
        let etat = self.etat.as_ref()?;
        let e = self.depuis();
        let cible = etat.monde.clock as f64 + (self.temps / TIC) as f64;
        self.temps += dt;
        let mut monde = etat.monde.plus_tard(e);
        let horloge = self.horloge_lisse(cible, dt);
        if let Some(avant) = self.montree.filter(|&a| horloge < a || horloge > a + 10) {
            self.saute = Some((avant, horloge));
        }
        self.montree = Some(horloge);
        monde.clock = horloge;
        let etat = self.etat.as_ref()?;
        let (cw, ch) = (image.cellule.0 as i32, image.cellule.1 as i32);
        (self.cw, self.ch) = (cw, ch);
        let tick = etat.tick + e;
        let gala = monde.galadriel();
        // les cases du pet, faites une fois par hauteur de cellule et par cape
        let pet = pet::cases(if gala { Perso::Galadriel } else { Perso::Scorpheus }, image.cellule.1, b'O', monde::Accessoire::Aucun).is_some();
        // chez Galadriel, le chat, la messagère et les aides se peignent dans son belvédère : la
        // scène en lettres ne les dessine pas
        let cellulaire = if gala && pet {
            let mut m = monde.clone();
            m.cat = None;
            m.messenger = None;
            m.apprentices.clear();
            m
        } else {
            monde.clone()
        };
        let (cells, mut acteurs, coup) = {
            let _c = chrono(0);
            self.forge.image(etat.recadrage, etat.activite, tick, &cellulaire, etat.lit, etat.extra, pet)
        };
        let gala = gala && pet;
        let coup = coup.filter(|_| !gala);
        let (x0, x1) = crop(etat.recadrage);
        // le coup tombe sur l'enclume : la gerbe part de là, et retombe au sol de la forge
        let hb = (ROWS * ch) as f32;
        if let Some(n) = coup.filter(|_| tick != self.frappe) {
            self.frappe = tick;
            self.gerbe.frapper(((IMPACT.0 + 1 - x0) * cw) as f32 + cw as f32 / 2.0, IMPACT.1 as f32 * ch as f32 / 2.0, hb, n * 4);
        }
        self.gerbe.avancer(dt, hb, (SH - 1) as f32 * ch as f32 / 2.0);
        let cols = if x1 == SW { (SW + etat.extra.clamp(0, GROW) - x0) as usize } else { (x1 - x0) as usize };
        // un autre recadrage, une autre largeur : tout à repeindre
        let neuve = neuve || self.avant.len() != cells.len();
        let (w, h) = (image.w as usize, image.h as usize);
        let cadre_rhum = cadre_baie(&monde, x0, cols, cw, ch, h);
        // en couches (§15.144) : les cellules dans leur tampon, l'intérieur et la cour à la résolution d'art, puis
        // l'image aplatie ; chez Galadriel et sur la Route du Rhum, l'image d'un seul tenant d'avant
        let couches = !gala && cadre_rhum.is_none() && image.pixels.len() >= w * h;
        let mut cells = cells;
        let mut zone;
        if couches {
            let neuve = neuve || !self.en_couches || self.avant.len() != cells.len() || self.cellules.len() != w * h;
            if self.cellules.len() != w * h {
                self.cellules = vec![0; w * h];
                self.cellules_a_jour = false;
            }
            self.cellules_zones = cellules_changees(&cells, if neuve { None } else { Some(&self.avant) }, cols, cw, ch);
            // étape 2 (CHANTIER_DIORAMA_GPU.md) : pour le GPU, les cellules partent en mots (`Couches::cellules_mots`) et
            // son shader les dessine ; leurs pixels ne se peignent que pour l'aplati de `VERIFIER`
            let mots = self.gpu && !VERIFIER.load(Ordering::Relaxed);
            zone = {
                let _c = chrono(1);
                if mots {
                    self.cellules_a_jour = false;
                    self.cellules_zones.iter().fold(None, |z: Option<(i32, i32, i32, i32)>, &r| Some(z.map_or(r, |a| (a.0.min(r.0), a.1.min(r.1), a.2.max(r.2), a.3.max(r.3)))))
                } else {
                    let avant = (!neuve && self.cellules_a_jour).then_some(&self.avant[..]);
                    self.cellules_a_jour = true;
                    let mut cible = cellules::Cible { pixels: &mut self.cellules, w, h };
                    cellules::peindre(&mut cible, &cells, avant, cols, 0, 0, cw, ch)
                }
            };
            self.cols = cols;
            // ce que les sprites ont couvert à la dernière image redevient ce que disent les couches
            if let Some(z) = self.dessus_avant.take() {
                zone = Some(zone.map_or(z, |a| (a.0.min(z.0), a.1.min(z.1), a.2.max(z.2), a.3.max(z.3))));
            }
            self.interieur.place = None;
            if self.forge.ctx.interieur_fin {
                if let (Some(pose), Some(grille)) = (&self.forge.pose, &self.forge.grille_lumiere) {
                    let _c = chrono(2);
                    let verifier = VERIFIER.load(Ordering::Relaxed);
                    if let Some(z) = self.interieur.composer(self.gpu, !self.gpu || verifier, w, h, x0, cols, cw, ch, &monde, etat.activite, pose, tick, grille) {
                        zone = Some(zone.map_or(z, |a| (a.0.min(z.0), a.1.min(z.1), a.2.max(z.2), a.3.max(z.3))));
                    }
                }
            }
            self.paysage.place = None;
            if let Some(cadre) = cadre_cour(x0, cols, cw, ch, h).filter(|_| self.forge.cour.fin) {
                let _c = chrono(3);
                let plan = self.forge.cour.layout(YARD, cadre.to as i32).clone();
                let couper = self.gpu && !VERIFIER.load(Ordering::Relaxed);
                // la voiture en sortie se place à l'horloge lisse, entre deux tics du monde (SORTIE_RAT_ROD_20261208.md)
                let monde_tic = etat.monde.clock + e;
                self.paysage.decalage = self.lisse.map_or(0.0, |l| (l - monde_tic as f64).clamp(-3.0, 3.0)) as f32;
                if let Some(z) = self.paysage.composer(couper, w, h, cadre, &monde, &plan, etat.activite == Activite::Running) {
                    zone = Some(zone.map_or(z, |a| (a.0.min(z.0), a.1.min(z.1), a.2.max(z.2), a.3.max(z.3))));
                }
                if couper {
                    // le balancement à l'horloge lisse, que le GPU fait suivre l'écran (§15.144, étape 7)
                    let frac = self.lisse.map_or(0.0, |l| (l - horloge as f64).clamp(0.0, 1.0)) as f32;
                    self.paysage.balance_lisse(frac, TIC);
                }
            }
            if !self.gpu || VERIFIER.load(Ordering::Relaxed) {
                let _c = chrono(7);
                self.aplatir(image.pixels, w, h);
            }
        } else {
            let neuve = neuve || self.en_couches;
            self.cellules = Vec::new();
            self.dessus_avant = None;
            let mut cible = cellules::Cible { pixels: image.pixels, w, h };
            zone = {
                let _c = chrono(1);
                cellules::peindre(&mut cible, &cells, if neuve { None } else { Some(&self.avant) }, cols, 0, 0, cw, ch)
            };
            // l'intérieur fin, au pixel d'art `2×2`, sous les cellules transparentes de `0..YARD`
            if self.forge.ctx.interieur_fin {
                if let (Some(pose), Some(grille)) = (&self.forge.pose, &self.forge.grille_lumiere) {
                    let _c = chrono(2);
                    if let Some(z) = self.interieur.peindre(image.pixels, w, h, x0, cols, cw, ch, &monde, etat.activite, pose, tick, grille) {
                        zone = Some(zone.map_or(z, |a| (a.0.min(z.0), a.1.min(z.1), a.2.max(z.2), a.3.max(z.3))));
                    }
                    let fin_int = (YARD - x0).clamp(0, cols as i32) as usize;
                    for rangee in cells.chunks_mut(cols * 3) {
                        for cell in rangee.chunks_mut(3).take(fin_int) {
                            cell[0] = u32::MAX;
                        }
                    }
                }
            }
            // la Route du Rhum : la baie, au vrai pixel, sous les cellules que la cour laisse
            // transparentes ; elle bouge à chaque image, ces cellules se repeignent donc toujours
            if let Some(cadre) = cadre_rhum {
                let _c = chrono(4);
                if let Some(z) = self.baie.peindre(image.pixels, w, h, cadre, &monde) {
                    zone = Some(zone.map_or(z, |a| (a.0.min(z.0), a.1.min(z.1), a.2.max(z.2), a.3.max(z.3))));
                }
                let debut = ((if gala { belvedere::FIN } else { YARD }) - x0).max(0) as usize;
                for rangee in cells.chunks_mut(cols * 3) {
                    for cell in rangee.chunks_mut(3).skip(debut) {
                        cell[0] = u32::MAX;
                    }
                }
            } else if let Some(cadre) = cadre_cour(x0, cols, cw, ch, h).filter(|_| self.forge.cour.fin) {
                // la cour fine, au vrai pixel, de même sous les cellules transparentes ; elle bouge à chaque image
                let plan = self.forge.cour.layout(YARD, cadre.to as i32).clone();
                let _c = chrono(3);
                if let Some(z) = self.paysage.peindre(image.pixels, w, h, cadre, &monde, &plan, etat.activite == Activite::Running) {
                    zone = Some(zone.map_or(z, |a| (a.0.min(z.0), a.1.min(z.1), a.2.max(z.2), a.3.max(z.3))));
                }
                let debut = ((if gala { belvedere::FIN } else { YARD }) - x0).max(0) as usize;
                for rangee in cells.chunks_mut(cols * 3) {
                    for cell in rangee.chunks_mut(3).skip(debut) {
                        cell[0] = u32::MAX;
                    }
                }
            }
        }
        // le belvédère de Galadriel, sur les cellules vides de la forge
        let fin_belvedere = (belvedere::FIN - x0).clamp(0, cols as i32);
        // une vision posée monte à la première image peinte ; trop vieille, ou finie, elle s'oublie
        if let Some(v) = &mut self.vision {
            match v.age() {
                None if v.posee.elapsed() > belvedere::VISION_ATTENTE => self.vision = None,
                None if gala => v.nee = Some(std::time::Instant::now()),
                Some(a) if a >= belvedere::VISION_S => self.vision = None,
                _ => {}
            }
        }
        if gala {
            let elle = acteurs.first().filter(|a| a.perso == Perso::Galadriel).map(|a| a.x);
            let vue = belvedere::Vue { monde: &monde, activite: etat.activite, tick, x0, cols: cols as i32, cw, ch, elle, vision: self.vision.as_ref(), dragon: Some(&self.dragon) };
            let _c = chrono(4);
            let (z, dehors) = self.belvedere.peindre(image.pixels, w, h, &vue, neuve);
            if let Some(z) = z {
                zone = Some(zone.map_or(z, |a| (a.0.min(z.0), a.1.min(z.1), a.2.max(z.2), a.3.max(z.3))));
            }
            // ce qui a débordé sur la cour : ses cellules se repeignent à l'image suivante
            if let Some((l, t, r, b)) = dehors {
                zone = Some(zone.map_or((l, t, r, b), |a| (a.0.min(l), a.1.min(t), a.2.max(r), a.3.max(b))));
                let rows = (cells.len() / 3 / cols.max(1)) as i32;
                for cy in (t / ch).max(0)..((b + ch - 1) / ch).min(rows) {
                    for cx in (l / cw).max(fin_belvedere)..((r + cw - 1) / cw).min(cols as i32) {
                        cells[(cy as usize * cols + cx as usize) * 3] = u32::MAX;
                    }
                }
            }
            // la lumière du belvédère sur qui s'y tient
            for a in &mut acteurs {
                if (a.x as i32) < belvedere::FIN {
                    if let Some(e) = self.belvedere.eclairage(a.x as i32 - 15, 30) {
                        a.eclairage = Some(e);
                    }
                }
            }
        }
        // les jauges au sol, sous lui quand il passe dessus
        let sprites = chrono(5);
        let fete = monde.fete();
        let forge = &self.forge;
        let peindre_sprites = |px: &mut [u32]| -> Vec<(i32, i32, i32, i32)> {
            let _z = profil("sprites:jauges");
            let mut peints: Vec<_> = jauges::peindre(px, w, h, cw, ch, &monde).into_iter().collect();
            drop(_z);
            // le cadeau des agents, dans l'herbe
            let _z = profil("sprites:cadeaux");
            for (c, e) in &forge.cadeaux {
                peints.extend(cadeau::peindre(c, e.as_ref(), px, w, h, x0, cw, ch));
            }
            drop(_z);
            // la panthère, derrière lui et ses invités
            if let Some((cat, v, e)) = &forge.chat {
                let _z = profil("sprites:chat");
                peints.extend(chat::peindre(cat, v, e.as_ref(), px, w, h, x0, cw, ch));
            }
            // les louveteaux, au pixel d'art comme elle, et leur coin de cour derrière eux
            let _z = profil("sprites:louveteaux");
            if let Some((s, e)) = &forge.coin {
                peints.extend(louveteau::peindre_coin(*s, SH, monde.clock, e.as_ref(), px, w, h, x0, cw, ch));
            }
            for (c, e) in &forge.louveteaux {
                peints.extend(louveteau::peindre(c, e.as_ref(), px, w, h, x0, cw, ch));
            }
            drop(_z);
            let _z = profil("sprites:acteurs");
            peints.extend(acteurs.iter().filter_map(|a| pet::peindre(a, px, w, h, x0, cw, ch)));
            drop(_z);
            // les chouettes messagères, au-dessus de tout le monde
            let _z = profil("sprites:chouettes");
            for (c, e) in &forge.chouettes {
                peints.extend(chouette::peindre(c, e.as_ref(), px, w, h, x0, cw, ch));
            }
            drop(_z);
            let _z = profil("sprites:chapeaux");
            peints.extend(acteurs.iter().filter_map(|a| interieur::peindre_chapeau_acteur(a, fete, px, w, h, x0, cw, ch)));
            drop(_z);
            peints
        };
        let plat = !couches || !self.gpu || VERIFIER.load(Ordering::Relaxed);
        let mut peints = if plat { peindre_sprites(image.pixels) } else { Vec::new() };
        if plat {
            peints.extend(self.gerbe.peindre(image.pixels, w, h));
        }
        if couches && self.gpu {
            // §15.144, étape 4 : les sprites sur leur calque, transparent ailleurs ; les détails fins de la pièce dessous.
            // Les jauges et la lueur du brasero se mêlent à ce qui est dessous : leur fond y est aplati d'abord
            let mut sur = std::mem::take(&mut self.sur);
            if sur.len() != w * h {
                sur = vec![0; w * h];
                self.sur_rects.clear();
            }
            self.sur_sales.clear();
            let _z = profil("sprites:effacer");
            for r in std::mem::take(&mut self.sur_rects) {
                effacer(&mut sur, w, h, r);
                self.sur_sales.push(r);
            }
            drop(_z);
            let _z = profil("sprites:details");
            let mut rects = Vec::new();
            if self.interieur.place.is_some() {
                for &(i, c) in &self.interieur.details {
                    if let Some(d) = sur.get_mut(i) {
                        *d = c;
                        rects.push(((i % w) as i32, (i / w) as i32, (i % w) as i32 + 1, (i / w) as i32 + 1));
                    }
                }
            }
            drop(_z);
            let _z = profil("sprites:fonds");
            let mut fonds = Vec::new();
            if monde.gauges == Some(true) {
                fonds.push((((YARD - x0) * cw).max(0), h as i32 - ch - 3, w as i32, h as i32));
            }
            if let Some((s, _)) = &self.forge.coin {
                fonds.push(louveteau::lueur_coin(*s, SH, x0, cw, ch, w, h));
            }
            for &(l, t, r, b) in &fonds {
                if l < r && t < b {
                    self.aplatir_zone(&mut sur, w, h, (l.max(0) as usize, t.max(0) as usize, r.max(0) as usize, b.max(0) as usize));
                    rects.push((l, t, r, b));
                }
            }
            drop(_z);
            // étape 1 (CHANTIER_DIORAMA_GPU.md) : les jauges seules restent dans le calque ; les sprites partent en liste,
            // que le GPU pose par-dessus dans l'ordre des peintres, la lumière comprise
            if SPRITES_DANS_SUR.load(Ordering::Relaxed) {
                rects.extend(peindre_sprites(&mut sur));
                self.sprites.clear();
            } else {
                rects.extend(jauges::peindre(&mut sur, w, h, cw, ch, &monde));
                let _z = profil("sprites:liste");
                self.sprites = sprites_gpu(&self.forge, &acteurs, fete, &monde, h, x0, cw, ch);
            }
            self.sur_sales.extend(&rects);
            self.sur_rects = rects;
            self.sur = sur;
            // la gerbe, à ajouter
            let _z = profil("sprites:gerbe");
            let mut ajout = std::mem::take(&mut self.ajout);
            if ajout.len() != w * h {
                ajout = vec![0; w * h];
                self.ajout_rects.clear();
            }
            self.ajout_sales.clear();
            for r in std::mem::take(&mut self.ajout_rects) {
                effacer(&mut ajout, w, h, r);
                self.ajout_sales.push(r);
            }
            let rects: Vec<_> = self.gerbe.peindre(&mut ajout, w, h).into_iter().collect();
            self.ajout_sales.extend(&rects);
            self.ajout_rects = rects;
            self.ajout = ajout;
            drop(_z);
        }
        // chez Galadriel, ce qui passe devant elle
        if gala {
            let elle = acteurs.first().filter(|a| a.perso == Perso::Galadriel).map(|a| a.x);
            let vue = belvedere::Vue { monde: &monde, activite: etat.activite, tick, x0, cols: cols as i32, cw, ch, elle, vision: self.vision.as_ref(), dragon: Some(&self.dragon) };
            let (z, dehors) = self.belvedere.devant(image.pixels, &vue);
            if let Some(z) = z {
                zone = Some(zone.map_or(z, |a| (a.0.min(z.0), a.1.min(z.1), a.2.max(z.2), a.3.max(z.3))));
            }
            peints.extend(dehors);
        }
        drop(sprites);
        // la lumière dans l'air, par-dessus tout ce qui est peint dans la pièce ; pour le GPU, ses nombres (étape 6)
        if couches && self.gpu {
            let _c = chrono(6);
            let bord = (YARD - x0) * cw;
            self.lumiere_gpu = lumiere::LumiereGpu {
                halos: lumiere::halos_gpu(w, h, &self.forge.lueurs, x0, cw, ch, bord),
                rai: self.forge.jour.and_then(|jour| lumiere::rai_gpu(w, h, jour, monde.heure_ciel(), monde.clock, x0, cw, ch, bord)),
            };
        }
        if !gala && plat {
            let _c = chrono(6);
            if let Some(jour) = self.forge.jour {
                peints.extend(lumiere::rai(image.pixels, w, h, jour, monde.heure_ciel(), monde.clock, x0, cw, ch, (YARD - x0) * cw));
            }
            peints.extend(lumiere::halos(image.pixels, w, h, &self.forge.lueurs, x0, cw, ch, (YARD - x0) * cw));
        }
        for (l, t, r, b) in peints {
            zone = Some(zone.map_or((l, t, r, b), |z| (z.0.min(l), z.1.min(t), z.2.max(r), z.3.max(b))));
            if couches {
                // l'image se refait des couches à chaque fois : rien à repeindre dessous, seulement à effacer
                self.dessus_avant = Some(self.dessus_avant.map_or((l, t, r, b), |z| (z.0.min(l), z.1.min(t), z.2.max(r), z.3.max(b))));
                continue;
            }
            // sous lui et sous la gerbe, les cellules ne sont plus ce que `cells` en dit : à
            // l'image suivante elles se repeignent, qu'il soit resté ou parti
            let rows = (cells.len() / 3 / cols.max(1)) as i32;
            // chez Galadriel, sous elle le belvédère se reprend de son fond ; ses cellules vides
            // n'ont pas à se repeindre
            let premiere = if gala {
                if l < fin_belvedere * cw {
                    self.belvedere.salir((l, t, r, b));
                }
                fin_belvedere
            } else {
                0
            };
            for cy in (t / ch).max(0)..((b + ch - 1) / ch).min(rows) {
                for cx in (l / cw).max(premiere)..((r + cw - 1) / cw).min(cols as i32) {
                    cells[(cy as usize * cols + cx as usize) * 3] = u32::MAX;
                }
            }
        }
        self.avant = cells;
        self.en_couches = couches;
        self.images += 1;
        zone.map(|(left, top, right, bottom)| windows::Win32::Foundation::RECT { left, top, right, bottom })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une appli qui peint moins d'images que de tics ne prend pas de retard sur le cerveau : le
    /// monde avance au temps réel (deux tics pour une image de 0,3 s), pas à l'image.
    #[test]
    fn le_monde_avance_au_temps_reel_et_non_a_l_image() {
        use crate::scene::{Image, Scene};
        let mut s = SceneForge::new();
        s.recevoir(Etat { recadrage: Recadrage::Full, extra: 0, lit: false, activite: Activite::Idle, tick: 0, monde: Monde { clock: 100, ..Monde::default() } });
        let (w, h) = (SW as usize * 9, ROWS as usize * 19);
        let mut px = vec![0u32; w * h];
        for k in 0..3 {
            s.peindre(&mut Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (9, 19) }, 0.3, k == 0);
        }
        assert_eq!(s.horloge(), Some(106));
    }

    /// Un cerveau en retard ou en avance sur le temps réel : l'horloge montrée ne recule jamais et
    /// n'avance jamais de plus de 3 tics d'une image à l'autre, puis rejoint la sienne.
    #[test]
    fn l_horloge_montree_rejoint_celle_du_cerveau_sans_sauter() {
        use crate::scene::{Image, Scene};
        let mut s = SceneForge::new();
        let etat = |clock| Etat { recadrage: Recadrage::Full, extra: 0, lit: false, activite: Activite::Idle, tick: 0, monde: Monde { clock, ..Monde::default() } };
        let (w, h) = (SW as usize * 9, ROWS as usize * 19);
        let mut px = vec![0u32; w * h];
        let mut montree = Vec::new();
        s.recevoir(etat(1000));
        for k in 0..40 {
            // le cerveau, ses tics en retard : 1 tic tous les 0,2 s, redit toutes les 4 images
            if k > 0 && k % 4 == 0 {
                s.recevoir(etat(1000 + k * 3 / 4));
            }
            s.peindre(&mut Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (9, 19) }, 0.15, k == 0);
            montree.push(s.montree.unwrap());
        }
        s.recevoir(etat(1060)); // puis en avance
        for _ in 0..40 {
            s.peindre(&mut Image { pixels: &mut px, w: w as u32, h: h as u32, cellule: (9, 19) }, 0.15, false);
            montree.push(s.montree.unwrap());
        }
        for p in montree.windows(2) {
            assert!(p[1] >= p[0] && p[1] <= p[0] + 3, "saut de {} à {}", p[0], p[1]);
        }
        assert!((montree.last().unwrap() - (1060 + 40)).abs() <= 2, "{:?}", montree.last());
        assert_eq!(s.saute, None);
    }

    /// Un monde au format de `Etat::lire`, tel que l'ancien mod l'envoyait.
    const LIGNE: &str = r#"full 0 1 idle 993 {"hour":14,"month":10,"day":2,"hammer":"sledge","effort":0,"x":-12,"walking":false,"facing":1,"apprentices":[],"cape":["Z","v"],"accessory":"aucun","absent":false,"guests":[],"banquet":false,"cat":{"mode":"roof","x":14,"age":84},"lanternLit":false,"personality":"reveur","masterpiece":false,"rack":[],"forging":false,"banner":{"cloth":"E","emblem":"s","bits":259},"speaking":false,"duck":false,"exhausted":false,"tea":false,"flavor":"forge","pressure":0,"ctx":0,"hourglasses":0,"turnTicks":0,"clock":1012}"#;

    #[test]
    fn le_monde_se_lit_et_se_dessine() {
        let etat = Etat::lire(LIGNE).expect("la ligne se lit");
        assert_eq!((etat.recadrage, etat.extra, etat.lit, etat.activite, etat.tick), (Recadrage::Full, 0, true, Activite::Idle, 993));
        assert_eq!((etat.monde.x, etat.monde.clock, etat.monde.cape[0].0), (-12, 1012, b'Z'));
        let cells = Forge::default().frame(etat.recadrage, etat.activite, etat.tick, &etat.monde, etat.lit, etat.extra);
        assert_eq!(cells.len(), (SW * atelier::ROWS * 3) as usize);
        // le chat dort sur l'appui, et le temps passe sans message : son âge avance avec l'horloge
        let plus = etat.monde.plus_tard(10);
        assert_eq!((plus.clock, plus.cat.map(|c| c.age)), (1022, Some(94)));
    }

    /// Peinte par morceaux image après image, la forge est celle qu'on peindrait en entier : rien
    /// de lui ni de ses invités ne reste où ils étaient, quand il marche ou qu'ils passent.
    /// Ce que le calque des cellules montre encore quand la forge se fait pour le GPU (CHANTIER_DIORAMA_GPU.md,
    /// étape 2) : par monde, les colonnes de forge où une cellule est opaque, et ses pixels opaques.
    /// `cargo test --release banc_cellules_visibles -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn banc_cellules_visibles() {
        use crate::scene::{Image, Scene};
        use monde::{Messager, Nouvelle, Petit, Temps};
        let (cw, ch) = (12u32, 26u32);
        let mondes: Vec<(&str, Box<dyn Fn(&mut Etat)>)> = vec![
            ("base", Box::new(|_| {})),
            ("au travail", Box::new(|e| e.activite = Activite::Running)),
            ("nuit", Box::new(|e| e.monde.hour = 23.0)),
            ("aube", Box::new(|e| e.monde.hour = 6.5)),
            ("orage", Box::new(|e| e.monde.weather = Some(Temps::Storm))),
            ("arc-en-ciel", Box::new(|e| e.monde.weather = Some(Temps::Rainbow))),
            ("noel", Box::new(|e| (e.monde.month, e.monde.day) = (12, 20))),
            ("halloween nuit", Box::new(|e| (e.monde.month, e.monde.day, e.monde.hour) = (10, 30, 22.0))),
            ("hiver", Box::new(|e| (e.monde.month, e.monde.day) = (1, 15))),
            ("apprentis", Box::new(|e| e.monde.apprentices = (0..3).map(|i| Petit { seed: i, colour: e.monde.cape[0], age: 40, leaving: None }).collect())),
            ("messagere", Box::new(|e| e.monde.messenger = Some(Messager { kind: Nouvelle::Done, age: 20 }))),
            ("lanterne", Box::new(|e| e.monde.lantern_lit = true)),
            ("dehors", Box::new(|e| e.monde.x = 30)),
            ("non allumee", Box::new(|e| e.lit = false)),
            ("compact", Box::new(|e| e.recadrage = Recadrage::Compact)),
            ("large", Box::new(|e| e.extra = 12)),
        ];
        for (nom, changer) in &mondes {
            let mut etat = Etat::lire(LIGNE).unwrap();
            changer(&mut etat);
            let (x0, x1) = crop(etat.recadrage);
            let cols = if x1 == SW { SW + etat.extra.clamp(0, GROW) - x0 } else { x1 - x0 };
            let (w, h) = (cols as u32 * cw, atelier::ROWS as u32 * ch);
            let mut f = SceneForge::new();
            f.gpu = true;
            f.recevoir(etat);
            let mut px = vec![0u32; (w * h) as usize];
            let mut colonnes = std::collections::BTreeMap::new();
            let (mut aire, mut boite) = (0i64, (i32::MAX, i32::MAX, 0, 0));
            for i in 0..12 {
                f.peindre(&mut Image { pixels: &mut px, w, h, cellule: (cw, ch) }, 0.15, i == 0);
                if i > 0 {
                    for &(l, t, r, b) in &f.cellules_zones {
                        aire += ((r - l) * (b - t)) as i64;
                        boite = (boite.0.min(l), boite.1.min(t), boite.2.max(r), boite.3.max(b));
                    }
                }
            }
            println!("  cellules changées : {} px par image, dans {:?}", aire / 11, boite);
            if !f.en_couches {
                println!("{nom:<16}: pas en couches");
                continue;
            }
            // les mots partent au GPU : leurs pixels se peignent ici, comme le shader `CELLULES` les dessine
            let mut cel = vec![0u32; (w * h) as usize];
            cellules::peindre(&mut cellules::Cible { pixels: &mut cel, w: w as usize, h: h as usize }, &f.avant, None, f.cols, 0, 0, cw as i32, ch as i32);
            for (i, &p) in cel.iter().enumerate() {
                if p >> 24 != 0 {
                    *colonnes.entry((i as u32 % w) / cw + x0 as u32).or_insert(0u32) += 1;
                }
            }
            let total: u32 = colonnes.values().sum();
            println!("{nom:<16}: {total:6} px opaques, colonnes {:?}", colonnes.keys().collect::<Vec<_>>());
        }
    }

    /// Seule la cour en lettres quand l'intérieur fin n'en a aucune (CHANTIER_DIORAMA_GPU.md, étape 2) : les mêmes
    /// cellules que toutes les colonnes faites, au fil des tics, par tous les temps.
    #[test]
    fn la_cour_seule_en_lettres_donne_les_memes_cellules() {
        use monde::{Messager, Nouvelle, Temps};
        let mondes: [fn(&mut Etat); 7] = [
            |_| {},
            |e| e.activite = Activite::Running,
            |e| e.monde.hour = 23.0,
            |e| e.monde.weather = Some(Temps::Storm),
            |e| (e.monde.month, e.monde.day) = (1, 15),
            |e| e.monde.messenger = Some(Messager { kind: Nouvelle::Done, age: 20 }),
            |e| e.recadrage = Recadrage::Compact,
        ];
        let avant = COUR_SEULE.load(Ordering::Relaxed);
        for changer in mondes {
            let mut etat = Etat::lire(LIGNE).unwrap();
            changer(&mut etat);
            let faire = |toutes: bool| {
                TOUTES_LES_LETTRES.store(toutes, Ordering::Relaxed);
                let mut f = Forge { cour: cour::Cour::fine(), ..Forge::default() };
                let v: Vec<Vec<u32>> = (0..30).map(|t| f.image(etat.recadrage, etat.activite, etat.tick + t, &etat.monde.plus_tard(t), true, etat.extra, true).0).collect();
                (v, f.ctx.interieur_fin)
            };
            let ((a, fin), (b, _)) = (faire(false), faire(true));
            TOUTES_LES_LETTRES.store(false, Ordering::Relaxed);
            assert_eq!(a, b, "les cellules diffèrent");
            assert!(fin, "l'intérieur fin n'a pas été fait : le test serait creux");
        }
        let courtes = COUR_SEULE.load(Ordering::Relaxed) - avant;
        assert!(courtes >= 7 * 30, "la cour seule en lettres n'a servi qu'à {courtes} images sur 210");
    }

    /// Les sprites de la liste posés comme le shader `SPRITE` de Völund les pose (passes.rs), par-dessus `sur`.
    fn poser_liste(sur: &mut [u32], w: usize, h: usize, liste: &[pet::SpriteGpu]) {
        let canal = |v: u32, k: u32| ((v >> k) & 255) as f32 / 255.0;
        for sp in liste {
            let Some((px, iw, ih, _)) = sp.image.pixels() else { continue };
            let g = sp.grain.max(1);
            for py in sp.y..sp.y + ih as i32 * g {
                for qx in sp.x..sp.x + iw as i32 * g {
                    if qx < 0 || py < 0 || qx >= w as i32 || py >= h as i32 {
                        continue;
                    }
                    let (tx, ty) = ((qx - sp.x).div_euclid(g), (py - sp.y).div_euclid(g));
                    let s = px[(ty * iw as i32 + tx) as usize];
                    let a = canal(s, 24);
                    if a <= 0.0 {
                        continue;
                    }
                    let rgb = [canal(s, 16), canal(s, 8), canal(s, 0)];
                    let c = match &sp.lumiere {
                        pet::LumiereSprite::Aucune => rgb,
                        pet::LumiereSprite::Bilineaire { x0, cw, demi, relief, e } => {
                            let k = |x: i32, y: i32| e.k[(y * e.w + x) as usize];
                            let fx = qx as f32 / cw + x0 - 0.5 - e.x0 as f32;
                            let fy = py as f32 / demi - 0.5 - e.y0 as f32;
                            let ix = (fx.floor() as i32).clamp(0, (e.w - 2).max(0));
                            let iy = (fy.floor() as i32).clamp(0, (e.h - 2).max(0));
                            let (sx, sy) = ((fx - ix as f32).clamp(0.0, 1.0), (fy - iy as f32).clamp(0.0, 1.0));
                            let (ix1, iy1) = ((ix + 1).min(e.w - 1), (iy + 1).min(e.h - 1));
                            std::array::from_fn(|n| {
                                let gch = k(ix, iy)[n] + (k(ix, iy1)[n] - k(ix, iy)[n]) * sy;
                                let dr = k(ix1, iy)[n] + (k(ix1, iy1)[n] - k(ix1, iy)[n]) * sy;
                                (rgb[n] * (gch + (dr - gch) * sx) * relief).min(a)
                            })
                        }
                        pet::LumiereSprite::Proche { a: pa, b, pas, e } => {
                            let fx = ((pa + (tx as f32 + 0.5) * pas.0).floor() as i32).clamp(0, e.w - 1);
                            let fy = ((b + (ty as f32 + 0.5) * pas.1).floor() as i32).clamp(0, e.h - 1);
                            let k = e.k[(fy * e.w + fx) as usize];
                            std::array::from_fn(|n| (rgb[n] * k[n]).clamp(0.0, 1.0))
                        }
                    };
                    let d = &mut sur[py as usize * w + qx as usize];
                    let o = |v: f32, k: u32| ((v + canal(*d, k) * (1.0 - a)) * 255.0).round().clamp(0.0, 255.0) as u32;
                    *d = o(a, 24) << 24 | o(c[0], 16) << 16 | o(c[1], 8) << 8 | o(c[2], 0);
                }
            }
        }
    }

    /// Le banc des zones sans l'appli (CHANTIER_DIORAMA_GPU.md, étape 3) : la forge faite pour le GPU, à la taille de
    /// la scène du banc de Völund, 300 images à la cadence, le temps de chaque zone `profil` (zones imbriquées
    /// comprises) par image. Plus rapide à relancer qu'une capture Tracy pour chercher où va le temps d'un peintre.
    /// `cargo test --release banc_zones_gpu -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn banc_zones_gpu() {
        use crate::scene::{Image, Scene};
        use std::collections::HashMap;
        use std::sync::Mutex;
        static T: Mutex<Option<HashMap<&'static str, (u64, u64)>>> = Mutex::new(None);
        struct Garde(&'static str, std::time::Instant);
        impl Drop for Garde {
            fn drop(&mut self) {
                let mut t = T.lock().unwrap();
                let e = t.get_or_insert_with(HashMap::new).entry(self.0).or_default();
                e.0 += self.1.elapsed().as_nanos() as u64;
                e.1 += 1;
            }
        }
        let _ = ZONES.set(|nom| Box::new(Garde(nom, std::time::Instant::now())));
        // la scène de l'appli au banc page_cpu : 1782 × 320 pixels, cellules de 12 × 20
        let (cw, ch) = (12u32, 20u32);
        let (w, h) = (148 * cw, atelier::ROWS as u32 * ch);
        for (nom, heure, mois) in [("midi d'octobre", 14.0, 10), ("nuit de juillet", 22.5, 7)] {
            let mut f = SceneForge::new();
            f.gpu = true;
            let mut e = Etat::lire(LIGNE).unwrap();
            (e.monde.month, e.monde.hour) = (mois, heure);
            e.activite = Activite::Idle;
            // la cour entière, moulin et puits compris : 148 colonnes
            e.extra = 148 - SW;
            f.recevoir(e);
            let mut px = vec![0u32; (w * h) as usize];
            // une longue chauffe : les poses du chat et les caches des peintres en régime établi
            for i in 0..2000 {
                f.peindre(&mut Image { pixels: &mut px, w, h, cellule: (cw, ch) }, 0.15, i == 0);
            }
            *T.lock().unwrap() = None;
            let n = 300;
            let d = std::time::Instant::now();
            for _ in 0..n {
                f.peindre(&mut Image { pixels: &mut px, w, h, cellule: (cw, ch) }, 0.15, false);
            }
            let total = d.elapsed().as_secs_f64() * 1e6 / n as f64;
            let t = T.lock().unwrap().take().unwrap_or_default();
            let mut v: Vec<_> = t.into_iter().collect();
            v.sort_by_key(|(_, (ns, _))| std::cmp::Reverse(*ns));
            println!("== {nom} : {total:.0} µs par image (peindre entier)");
            for (z, (ns, k)) in v.iter().take(40) {
                println!("  {z:28} {:7.1} µs  x{:.1}", *ns as f64 / 1000.0 / n as f64, *k as f64 / n as f64);
            }
        }
    }

    /// Le calque de la cour suivi par tuiles (CHANTIER_DIORAMA_GPU.md, étape 3) redonne le calque vidé en entier à chaque
    /// tic, et chaque tuile qui change est notée du tic : le jour, l'orage, l'arc-en-ciel, la neige, la nuit d'été et ses
    /// lucioles, l'automne, le banquet.
    #[test]
    fn la_cour_suivie_par_tuiles_redonne_la_cour_videe() {
        use crate::scene::{Image, Scene};
        use monde::Temps;
        let (cw, ch) = (12u32, 26u32);
        let (w, h) = (SW as u32 * cw + 40 * cw, atelier::ROWS as u32 * ch);
        let (mut notees, mut tuiles) = (0usize, 0usize);
        for (heure, mois, temps, banquet) in [
            (15.0, 7, None, false),
            (14.0, 7, Some(Temps::Storm), false),
            (11.0, 4, Some(Temps::Rainbow), false),
            (12.0, 1, None, false),
            (22.5, 7, None, false),
            (17.0, 10, None, true),
        ] {
            let etat_de = |i: usize| {
                let mut e = Etat::lire(LIGNE).unwrap();
                e.activite = if (i / 12) % 2 == 0 { Activite::Running } else { Activite::Idle };
                (e.monde.month, e.monde.hour, e.monde.weather, e.monde.banquet) = (mois, heure, temps, banquet);
                e.monde.clock += i as i64;
                e
            };
            let mut a = SceneForge::new();
            let mut b = SceneForge::new();
            a.gpu = true;
            b.gpu = true;
            b.paysage.tout_refaire = true;
            let mut px = vec![0u32; (w * h) as usize];
            let mut avant: Vec<u32> = Vec::new();
            for i in 0..40 {
                if i % 4 == 0 {
                    a.recevoir(etat_de(i));
                    b.recevoir(etat_de(i));
                }
                a.peindre(&mut Image { pixels: &mut px, w, h, cellule: (cw, ch) }, 0.15, i == 0);
                b.peindre(&mut Image { pixels: &mut px, w, h, cellule: (cw, ch) }, 0.15, i == 0);
                let (ha, hb) = (&a.paysage.haut, &b.paysage.haut);
                assert!(!ha.is_empty() && ha == hb, "heure {heure} mois {mois} image {i} : le calque suivi diffère");
                let p = a.paysage.place.unwrap();
                if avant.len() == ha.len() {
                    let (tx, q) = (a.paysage.haut_tx, paysage::TUILE_COUR);
                    for (k, &t) in a.paysage.haut_tics.iter().enumerate() {
                        let (x0, y0) = ((k % tx) * q, (k / tx) * q);
                        let x1 = (x0 + q).min(p.aw);
                        let change = (y0..(y0 + q).min(p.ah)).any(|y| ha[y * p.aw + x0..y * p.aw + x1] != avant[y * p.aw + x0..y * p.aw + x1]);
                        assert!(!change || t == a.paysage.haut_tic, "heure {heure} mois {mois} image {i} : la tuile {k} a changé sans être notée");
                        tuiles += 1;
                        notees += (t == a.paysage.haut_tic) as usize;
                    }
                }
                avant = ha.clone();
            }
        }
        println!("tuiles de la cour notées : {notees} sur {tuiles}");
    }

    /// La pièce suivie par tuiles (CHANTIER_DIORAMA_GPU.md, étape 3) redonne la pièce refaite en entier à chaque tic, et
    /// chaque tuile qui change est bien notée du tic : au travail, au repos la nuit, la soupape, l'hiver, l'activité qui
    /// change en cours de route.
    #[test]
    fn la_piece_suivie_par_tuiles_redonne_la_piece_refaite() {
        use crate::scene::{Image, Scene};
        let (cw, ch) = (12u32, 26u32);
        let (w, h) = (SW as u32 * cw, atelier::ROWS as u32 * ch);
        let (mut notees, mut tuiles) = (0usize, 0usize);
        for (heure, mois) in [(15.0, 7), (22.0, 1), (9.5, 12)] {
            let etat_de = |i: usize| {
                let mut e = Etat::lire(LIGNE).unwrap();
                e.activite = if (i / 10) % 2 == 0 { Activite::Running } else { Activite::Idle };
                (e.monde.month, e.monde.hour) = (mois, heure);
                e.monde.soupape = (i % 20 >= 10).then_some((i % 10) as i64);
                e.monde.lantern_lit = heure > 20.0;
                e
            };
            let mut a = SceneForge::new();
            let mut b = SceneForge::new();
            a.gpu = true;
            b.gpu = true;
            b.interieur.tout_refaire = true;
            let mut px = vec![0u32; (w * h) as usize];
            let mut avant: Vec<u32> = Vec::new();
            for i in 0..48 {
                if i % 5 == 0 {
                    a.recevoir(etat_de(i));
                    b.recevoir(etat_de(i));
                }
                a.peindre(&mut Image { pixels: &mut px, w, h, cellule: (cw, ch) }, 0.15, i == 0);
                b.peindre(&mut Image { pixels: &mut px, w, h, cellule: (cw, ch) }, 0.15, i == 0);
                let (ma, mb) = (&a.interieur.mat, &b.interieur.mat);
                assert!(!ma.is_empty() && ma == mb, "heure {heure} mois {mois} image {i} : la pièce suivie diffère");
                let p = a.interieur.place.unwrap();
                if avant.len() == ma.len() {
                    let tx = a.interieur.mat_tx as usize;
                    for (k, &t) in a.interieur.mat_tics.iter().enumerate() {
                        let (x0, y0) = ((k % tx) * interieur::TUILE as usize, (k / tx) * interieur::TUILE as usize);
                        let change = (y0..(y0 + interieur::TUILE as usize).min(p.ah))
                            .any(|y| ma[y * p.aw + x0..y * p.aw + (x0 + interieur::TUILE as usize).min(p.aw)] != avant[y * p.aw + x0..y * p.aw + (x0 + interieur::TUILE as usize).min(p.aw)]);
                        assert!(!change || t == a.interieur.mat_tic, "heure {heure} image {i} : la tuile {k} a changé sans être notée");
                        tuiles += 1;
                        notees += (t == a.interieur.mat_tic) as usize;
                    }
                }
                avant = ma.clone();
            }
        }
        println!("tuiles notées : {notees} sur {tuiles}");
        assert!(notees * 2 < tuiles, "le suivi note presque tout : {notees} sur {tuiles}");
    }

    /// La liste des sprites (CHANTIER_DIORAMA_GPU.md, étape 1), posée comme le shader la pose, redonne le calque que
    /// le processeur peignait : Scorpheus, le chat, les louveteaux, la chouette, le cadeau, les chapeaux de Noël.
    #[test]
    fn la_liste_des_sprites_redonne_le_calque_peint() {
        use crate::scene::{Image, Scene};
        use monde::{Cadeau, Don, Messager, Nouvelle, Petit};
        let (cw, ch) = (12u32, 26u32);
        let etat_de = |depart: i64| {
            let mut etat = Etat::lire(LIGNE).unwrap();
            etat.activite = Activite::Running;
            (etat.monde.month, etat.monde.day) = (12, 20);
            etat.monde.apprentices = (0..3).map(|i| Petit { seed: i, colour: etat.monde.cape[0], age: 30 + 9 * i, leaving: None }).collect();
            etat.monde.gift = Some(Don { kind: Cadeau::Coin, age: 10 });
            etat.monde.clock += depart;
            etat.monde.messenger = Some(Messager { kind: Nouvelle::Done, age: 8 });
            etat
        };
        let (w, h) = (SW as u32 * cw, atelier::ROWS as u32 * ch);
        let (mut libres, mut cases, mut ecart_max, mut au_dela) = (0, 0, 0u32, 0usize);
        for depart in [0i64, 7, 23] {
            let faire = |avant: bool| {
                SPRITES_DANS_SUR.store(avant, Ordering::Relaxed);
                let mut f = SceneForge::new();
                f.gpu = true;
                f.recevoir(etat_de(depart));
                let mut px = vec![0u32; (w * h) as usize];
                let images: Vec<(Vec<u32>, Vec<pet::SpriteGpu>)> = (0..16)
                    .map(|i| {
                        f.peindre(&mut Image { pixels: &mut px, w, h, cellule: (cw, ch) }, 0.15, i == 0);
                        (f.sur.clone(), f.sprites.clone())
                    })
                    .collect();
                images
            };
            let (peintes, listes) = (faire(true), faire(false));
            SPRITES_DANS_SUR.store(false, Ordering::Relaxed);
            for ((attendu, _), (sur, liste)) in peintes.iter().zip(&listes) {
                for sp in liste {
                    match sp.image {
                        pet::ImageSprite::Libre(.., 0) => libres += 1,
                        pet::ImageSprite::Case(..) => cases += 1,
                        _ => {}
                    }
                }
                let mut pose = sur.clone();
                poser_liste(&mut pose, w as usize, h as usize, liste);
                for (&a, &b) in attendu.iter().zip(&pose) {
                    let d = (0..4).map(|k| ((a >> (8 * k)) & 255).abs_diff((b >> (8 * k)) & 255)).max().unwrap_or(0);
                    ecart_max = ecart_max.max(d);
                    au_dela += (d > 3) as usize;
                }
            }
        }
        println!("cases {cases}, saisis {libres}, écart max {ecart_max}, pixels au-delà de 3 : {au_dela}");
        assert!(cases > 0 && libres > 0, "la liste n'a pas montré de cases ({cases}) ou de saisis ({libres}) : le test serait creux");
        assert_eq!(au_dela, 0, "écart max {ecart_max}");
    }

    #[test]
    fn rien_ne_reste_ou_il_etait() {
        use crate::scene::{Image, Scene};
        let (cw, ch) = (9u32, 19u32);
        for recadrage in [Recadrage::Full, Recadrage::Compact, Recadrage::Solo] {
            for extra in [0, 12] {
                let mut base = Etat::lire(LIGNE).unwrap();
                base.recadrage = recadrage;
                base.extra = extra;
                let (x0, x1) = crop(recadrage);
                let cols = if x1 == SW { SW + extra.clamp(0, GROW) - x0 } else { x1 - x0 };
                let (w, h) = (cols as u32 * cw, atelier::ROWS as u32 * ch);
                let mut morceaux = SceneForge::new();
                let mut garde = vec![0u32; (w * h) as usize];
                for t in 0..48i64 {
                    let mut etat = Etat::lire(LIGNE).unwrap();
                    etat.recadrage = recadrage;
                    etat.extra = extra;
                    etat.tick = base.tick + t;
                    etat.monde.clock = base.monde.clock + t;
                    // il marche d'un bout à l'autre et revient ; un invité arrive de la coulisse
                    let aller = t < 24;
                    etat.monde.walking = true;
                    etat.monde.facing = if aller { 1 } else { -1 };
                    etat.monde.x = if aller { -12 + t as i32 } else { 12 - (t as i32 - 24) };
                    etat.monde.guests = vec![monde::Invite {
                        x: atelier::GUEST_SPOT + 40 - t as i32,
                        walking: true,
                        facing: -1,
                        cape: [monde::Lettre(b'N'), monde::Lettre(b'L')],
                        accessory: monde::Accessoire::Aucun,
                        tick: t,
                        waving: false,
                        perso: None,
                    }];
                    let mut entiere = SceneForge::new();
                    entiere.recevoir(clone_etat(&etat));
                    morceaux.recevoir(clone_etat(&etat));
                    let mut neuve = vec![0u32; (w * h) as usize];
                    entiere.peindre(&mut Image { pixels: &mut neuve, w, h, cellule: (cw, ch) }, 0.15, true);
                    morceaux.peindre(&mut Image { pixels: &mut garde, w, h, cellule: (cw, ch) }, 0.15, t == 0);
                    let ecarts = garde.iter().zip(&neuve).filter(|(a, b)| a != b).count();
                    assert_eq!(ecarts, 0, "{recadrage:?} +{extra}, tic {t} : {ecarts} pixels restés");
                }
            }
        }
    }

    fn clone_etat(e: &Etat) -> Etat {
        Etat { recadrage: e.recadrage, extra: e.extra, lit: e.lit, activite: e.activite, tick: e.tick, monde: e.monde.clone() }
    }

    #[test]
    fn la_route_du_rhum_se_lit_du_monde_et_se_garde_entre_deux_messages() {
        let ligne = LIGNE.replace(r#""clock":1012}"#, r#""clock":1012,"rhum":"race"}"#);
        let etat = Etat::lire(&ligne).expect("la ligne se lit");
        assert_eq!(etat.monde.rhum, Some(monde::PhaseRhum::Course));
        assert_eq!(etat.monde.plus_tard(10).rhum, Some(monde::PhaseRhum::Course));
        assert_eq!(Etat::lire(LIGNE).expect("sans elle aussi").monde.rhum, None);
        // et le pointage : la flotte pour la carte, les couleurs des premiers
        let ligne = LIGNE.replace(r#""clock":1012}"#, r#""clock":1012,"rhum":"race","rhumProgress":0.5,"rhumFlotte":[[0,30,-34,1],[2,40.5,-15.2,1]],"rhumTetes":[[0,1916810,15909198]]}"#);
        let m = Etat::lire(&ligne).expect("le pointage se lit").monde;
        assert_eq!(m.rhum_progress, Some(0.5));
        assert_eq!(m.rhum_flotte, Some(vec![[0.0, 30.0, -34.0, 1.0], [2.0, 40.5, -15.2, 1.0]]));
        assert_eq!(m.rhum_tetes, Some(vec![[0, 0x1d3f8a, 0xf2c14e]]));
    }
}
