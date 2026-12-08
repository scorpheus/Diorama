//! Le monde : ce qui se passe, en faits simples (hooks/world.ts). Le moteur le tient à jour,
//! la forge le change en pixels.

use serde::Deserialize;

macro_rules! sorte {
    ($(#[$m:meta])* $nom:ident { $($v:ident = $s:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
        pub enum $nom { $(#[serde(rename = $s)] $v),* }

        #[allow(dead_code)]
        impl $nom {
            /// Le nom que lui donne le cerveau.
            pub fn de(s: &str) -> Option<Self> {
                match s { $($s => Some(Self::$v),)* _ => None }
            }
        }
    };
}

sorte!(
    /// Ce que fait le personnage.
    Activite {
        Idle = "idle", Thinking = "thinking", Running = "running", Review = "review", Waiting = "waiting",
        Failed = "failed", Jumping = "jumping", Waving = "waving", Quench = "quench", Ship = "ship",
        Sweep = "sweep", Sleep = "sleep", Waking = "waking", Away = "away",
    }
);
sorte!(
    /// La sorte de travail : elle colore les étincelles.
    Saveur { Forge = "forge", Build = "build", Test = "test", Shell = "shell", Git = "git", Web = "web", Agent = "agent", Mcp = "mcp" }
);
sorte!(Issue { Pass = "pass", Fail = "fail" });
sorte!(Envoi { Commit = "commit", Push = "push" });
sorte!(Temps { Storm = "storm", Rainbow = "rainbow" });
sorte!(Marteau { Small = "small", Normal = "normal", Sledge = "sledge" });
sorte!(Arme { Sword = "sword", Axe = "axe", Dagger = "dagger", Mace = "mace" });
sorte!(Accessoire { Aucun = "aucun", Lunettes = "lunettes", Tablier = "tablier", Bandeau = "bandeau" });
sorte!(Routine { Coffee = "coffee", Lunch = "lunch", Lantern = "lantern" });
sorte!(Humeur { Calme = "calme", Jovial = "jovial", Grognon = "grognon", Reveur = "reveur", Applique = "applique" });
sorte!(ModeChat { Roof = "roof", Walk = "walk", Flee = "flee" });
sorte!(Cadeau { Coin = "coin", Cookie = "cookie", Ore = "ore", Note = "note" });
sorte!(Nouvelle { Done = "done", Waiting = "waiting" });
sorte!(Rarete { Star = "star", Dragon = "dragon" });
sorte!(
    /// Le spectacle de la Route du Rhum au lancement d'une session : le départ rejoué, ou une arrivée.
    FeteRhum { Depart = "start", Arrivee = "finish" }
);
sorte!(
    /// Qui tient la scène : Scorpheus dans sa forge, ou Galadriel dans son belvédère (la session
    /// que son lanceur nomme, DIORAMA_PERSO).
    Perso { Scorpheus = "scorpheus", Galadriel = "galadriel" }
);
sorte!(Recadrage { Full = "full", Compact = "compact", Solo = "solo" });
sorte!(
    /// La Route du Rhum, dans la session qui la montre : la flotte avant le départ, ou en course.
    PhaseRhum { Avant = "before", Course = "race" }
);
sorte!(
    Reve {
        Voiture = "voiture", Fusee = "fusee", Bug = "bug", Circuit = "circuit", Livre = "livre", Montagne = "montagne",
        Poisson = "poisson", Etoile = "etoile", Gateau = "gateau", Dragon = "dragon", Drapeau = "drapeau",
        Carburant = "carburant", Cle = "cle", Ecran = "ecran", Musique = "musique", Base = "base", Reseau = "reseau",
        Manette = "manette", Graphique = "graphique", Photo = "photo", Carte = "carte", Maison = "maison",
        Horloge = "horloge", Cadenas = "cadenas", Nuage = "nuage", Ampoule = "ampoule", Engrenage = "engrenage",
        Robot = "robot", Plante = "plante", Cafe = "cafe",
    }
);

/// Une lettre de la palette.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lettre(pub u8);

impl<'de> Deserialize<'de> for Lettre {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Ok(Lettre(s.bytes().next().unwrap_or(b'.')))
    }
}

/// Un aide pour un sous-agent : `seed` fixe son pas et son chemin, `colour` sa couleur,
/// `age` les tics depuis son arrivée, `leaving` ceux depuis la fin de son travail.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Petit {
    pub seed: i64,
    pub colour: Lettre,
    pub age: i64,
    pub leaving: Option<i64>,
}

/// Un personnage en visite : où il se tient (comme World.x), son allure, son propre temps.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Invite {
    pub x: i32,
    pub walking: bool,
    pub facing: i32,
    pub cape: [Lettre; 2],
    pub accessory: Accessoire,
    pub tick: i64,
    pub waving: bool,
    /// son corps, celui de chez lui : un visiteur le garde, pour qu'on voie qui est venu ;
    /// rien (un mod qui ne l'écrit pas) : Scorpheus
    #[serde(default)]
    pub perso: Option<Perso>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Banniere {
    pub cloth: Lettre,
    pub emblem: Lettre,
    pub bits: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Chat {
    pub mode: ModeChat,
    pub x: i32,
    pub age: i64,
    pub dir: Option<i32>,
    pub step: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Don {
    pub kind: Cadeau,
    pub age: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Messager {
    pub kind: Nouvelle,
    pub age: i64,
}

/// Le rat rod garé dans la cour (Völund, ENRICHIR_20261201.md, 9) : ce que la session lui fait vivre, en tics.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct RatRod {
    /// depuis combien de tics la session se repose ; rien : elle travaille, il tourne au ralenti
    #[serde(default)]
    pub repos: Option<i64>,
    /// depuis combien de tics elle a repris, et combien de tics avait duré son repos (le givre, la neige du toit)
    #[serde(default)]
    pub reprise: Option<(i64, i64)>,
    /// depuis combien de tics le dernier commit : un coup de gaz
    #[serde(default)]
    pub gaz: Option<i64>,
    /// depuis combien de tics le dernier test raté : il cale
    #[serde(default)]
    pub cale: Option<i64>,
    /// une session t'attend : les warnings battent
    #[serde(default)]
    pub attend: bool,
    /// ses sorties dans la cour, la plus récente en dernier, tant que leurs traces se voient (paysage/sortie.rs)
    #[serde(default)]
    pub sorties: Vec<SortieRod>,
}

/// Une sortie du rat rod dans la cour (Völund, SORTIE_RAT_ROD_20261208.md) : depuis combien de tics elle a commencé, et
/// sa graine, qui en tire la figure (boucle, slalom, toupie : graine % 3) et le reste.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct SortieRod {
    pub age: i64,
    pub graine: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Rare {
    pub kind: Rarete,
    pub age: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct SpectacleRhum {
    pub kind: FeteRhum,
    pub age: i64,
}

/// Ce que fait le personnage du travail, quoi qu'on dessine.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Monde {
    pub flavor: Saveur,
    /// La jauge la plus pleine, en % : l'inquiétude se voit passé 85.
    pub pressure: f64,
    /// Le contexte rempli, en %.
    pub ctx: f64,
    pub fuel5h: Option<f64>,
    pub fuel7d: Option<f64>,
    pub apprentices: Vec<Petit>,
    pub hourglasses: i32,
    /// Tics depuis le début du tour principal ; 0 hors d'un tour.
    pub turn_ticks: i64,
    /// Tics depuis le début de la session.
    pub clock: i64,
    pub bell_age: Option<i64>,
    pub outcome: Option<Issue>,
    pub ship: Option<Envoi>,
    /// L'heure locale, 0..24, minutes comprises.
    pub hour: f64,
    /// L'heure du ciel : celle que la lumière et le ciel suivent, tirée du vrai soleil (Völund,
    /// soleil.rs : 7 h au lever, 13 h au midi solaire, 19 h 30 au coucher, 21 h à la fin du crépuscule) ; sans
    /// elle (le cerveau ne l'écrit pas), l'heure de la pendule. Les routines (volets, sommeil) gardent `hour`.
    #[serde(default)]
    pub ciel: Option<f64>,
    pub month: i32,
    pub day: i32,
    pub weather: Option<Temps>,
    pub hammer: Marteau,
    pub effort: i32,
    pub usd: Option<f64>,
    pub x: i32,
    pub walking: bool,
    pub facing: i32,
    pub rack: Vec<Arme>,
    pub forging: bool,
    pub banner: Option<Banniere>,
    pub speaking: bool,
    pub duck: bool,
    pub exhausted: bool,
    pub tea: bool,
    pub cape: [Lettre; 2],
    pub accessory: Accessoire,
    pub absent: bool,
    pub guests: Vec<Invite>,
    pub banquet: bool,
    pub cat: Option<Chat>,
    pub gift: Option<Don>,
    pub messenger: Option<Messager>,
    pub routine: Option<Routine>,
    pub lantern_lit: bool,
    pub dream: Option<Reve>,
    pub personality: Humeur,
    pub masterpiece: bool,
    pub rare: Option<Rare>,
    /// La session nommée pour la Route du Rhum : la mer dans la cour.
    pub rhum: Option<PhaseRhum>,
    /// Où en est la course, de 0 au départ à 1 aux premières arrivées : le décor voyage.
    pub rhum_progress: Option<f64>,
    /// La flotte au dernier pointage, pour la carte : (classe, latitude, longitude, rang dans sa
    /// classe) ; les classes : 0 Ultim, 1 Ocean Fifty, 2 IMOCA, 3 Class40, 4 Vintage Multi, 5 Vintage Mono.
    pub rhum_flotte: Option<Vec<[f32; 4]>>,
    /// Les couleurs du premier de chaque classe, pour les bateaux de la baie : (classe, coque, bande).
    pub rhum_tetes: Option<Vec<[u32; 3]>>,
    /// Le spectacle en cours, et depuis combien de tics.
    pub rhum_fete: Option<SpectacleRhum>,
    /// La trace du premier de chaque classe, pour la carte : (classe, latitude, longitude,
    /// latitude, longitude…), des plus anciens points au dernier pointage.
    pub rhum_traces: Option<Vec<Vec<f32>>>,
    /// Le panneau discret : les jauges se peignent au sol de la scène (jauges.rs).
    pub gauges: Option<bool>,
    /// Qui tient la scène ; rien : Scorpheus.
    pub perso: Option<Perso>,
    /// Le téléphérique (Völund, ENRICHIR_20261201.md, 8) : depuis combien de tics la cabine a quitté le château avec
    /// l'enveloppe d'une autre session ; rien : elle attend au château.
    #[serde(default)]
    pub cable: Option<i64>,
    /// Le rat rod de la cour (Völund, ENRICHIR_20261201.md, 9) ; rien : pas de rat rod.
    #[serde(default)]
    pub rod: Option<RatRod>,
    /// La soupape de la machine à vapeur (Völund, ENRICHIR_20261201.md, 10) : depuis combien de tics un outil a fini.
    #[serde(default)]
    pub soupape: Option<i64>,
}

impl Default for Monde {
    /// CALM : rien ne se passe.
    fn default() -> Self {
        Monde {
            flavor: Saveur::Forge,
            pressure: 0.0,
            ctx: 0.0,
            fuel5h: None,
            fuel7d: None,
            apprentices: Vec::new(),
            hourglasses: 0,
            turn_ticks: 0,
            clock: 0,
            bell_age: None,
            outcome: None,
            ship: None,
            hour: 12.0,
            ciel: None,
            month: 6,
            day: 15,
            weather: None,
            hammer: Marteau::Normal,
            effort: 0,
            usd: None,
            x: 0,
            walking: false,
            facing: 0,
            rack: Vec::new(),
            forging: false,
            banner: None,
            speaking: false,
            duck: false,
            exhausted: false,
            tea: false,
            cape: [Lettre(b'o'), Lettre(b'O')],
            accessory: Accessoire::Aucun,
            absent: false,
            guests: Vec::new(),
            banquet: false,
            cat: None,
            gift: None,
            messenger: None,
            routine: None,
            lantern_lit: false,
            dream: None,
            personality: Humeur::Calme,
            masterpiece: false,
            rare: None,
            rhum: None,
            rhum_progress: None,
            rhum_flotte: None,
            rhum_tetes: None,
            rhum_fete: None,
            rhum_traces: None,
            gauges: None,
            perso: None,
            cable: None,
            rod: None,
            soupape: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Saison {
    Hiver,
    Printemps,
    Ete,
    Automne,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fete {
    Anniversaire,
    Halloween,
    Noel,
    NouvelAn,
}

impl Monde {
    pub fn saison(&self) -> Saison {
        match self.month {
            12 | ..=2 => Saison::Hiver,
            ..=5 => Saison::Printemps,
            ..=8 => Saison::Ete,
            _ => Saison::Automne,
        }
    }

    pub fn fete(&self) -> Option<Fete> {
        let (m, d) = (self.month, self.day);
        if m == 10 && d == 2 {
            Some(Fete::Anniversaire) // le jour où la forge fut allumée, 2026
        } else if m == 10 && d >= 25 {
            Some(Fete::Halloween)
        } else if m == 12 && (15..=26).contains(&d) {
            Some(Fete::Noel)
        } else if (m == 12 && d == 31) || (m == 1 && d == 1) {
            Some(Fete::NouvelAn)
        } else {
            None
        }
    }

    /// Galadriel tient la scène : son belvédère à la place de la forge.
    pub fn galadriel(&self) -> bool {
        self.perso == Some(Perso::Galadriel)
    }

    pub fn nuit(&self) -> bool {
        let h = self.heure_ciel();
        !(6.0..21.0).contains(&h)
    }

    /// L'heure que suivent la lumière et le ciel : celle du vrai soleil si on la connaît, sinon la pendule.
    pub fn heure_ciel(&self) -> f64 {
        self.ciel.unwrap_or(self.hour)
    }
}
