//! Le dessin au vrai pixel : des polygones, des traits et des disques lissés (la couverture de
//! chaque pixel comptée sur quatre sous-rangées, au bord exact en largeur), posés sur une toile
//! de pixels 0xFFRRGGBB.

pub type Rgb = [f32; 3];

pub const fn hex(n: u32) -> Rgb {
    [((n >> 16) & 255) as f32, ((n >> 8) & 255) as f32, (n & 255) as f32]
}

pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

pub fn mul(a: Rgb, m: Rgb) -> Rgb {
    [a[0] * m[0], a[1] * m[1], a[2] * m[2]]
}

pub fn fois(a: Rgb, k: f32) -> Rgb {
    [a[0] * k, a[1] * k, a[2] * k]
}

#[inline]
pub fn pack(c: Rgb) -> u32 {
    let b = |v: f32| (v + 0.5).clamp(0.0, 255.0) as u32;
    0xFF00_0000 | (b(c[0]) << 16) | (b(c[1]) << 8) | b(c[2])
}

#[inline]
pub fn unpack(p: u32) -> Rgb {
    [((p >> 16) & 255) as f32, ((p >> 8) & 255) as f32, (p & 255) as f32]
}

pub fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

thread_local! {
    static PALIERS: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    static CALQUE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// l'adresse de la toile dont on suit les écritures (0 : aucune), et ses tuiles touchées : (largeur, tuiles par
    /// rangée, rangées de tuiles, tuiles)
    static SUIVIE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static TOUCHEES: std::cell::RefCell<(usize, usize, usize, Vec<bool>)> = const { std::cell::RefCell::new((0, 0, 0, Vec::new())) };
}

/// Le côté d'une tuile suivie (`suivre`), en pixels de la toile.
pub const TUILE_SUIVIE: usize = 16;

/// Suit les écritures dans `px` (`w` × `h`) jusqu'à `fin_suivi` (CHANTIER_DIORAMA_GPU.md, étape 3) : chaque primitive qui
/// y pose note les tuiles qu'elle touche, et ce qui écrit `px` en direct le note par `marquer`.
pub fn suivre(px: &[u32], w: usize, h: usize) {
    let (tx, ty) = (w.div_ceil(TUILE_SUIVIE), h.div_ceil(TUILE_SUIVIE));
    TOUCHEES.with(|t| {
        let mut t = t.borrow_mut();
        (t.0, t.1, t.2) = (w, tx, ty);
        t.3.clear();
        t.3.resize(tx * ty, false);
    });
    SUIVIE.with(|s| s.set(px.as_ptr() as usize));
}

/// La fin du suivi : les tuiles par rangée, et les tuiles touchées.
pub fn fin_suivi() -> (usize, Vec<bool>) {
    SUIVIE.with(|s| s.set(0));
    TOUCHEES.with(|t| {
        let mut t = t.borrow_mut();
        (t.1, std::mem::take(&mut t.3))
    })
}

/// Note les pixels `x0..x1` × `y0..y1` de `px` comme touchés, si c'est la toile suivie.
#[inline]
pub fn marquer(px: &[u32], x0: i32, y0: i32, x1: i32, y1: i32) {
    let s = SUIVIE.with(|s| s.get());
    if s != 0 && s == px.as_ptr() as usize {
        noter(x0, y0, x1, y1);
    }
}

#[inline(never)]
fn noter(x0: i32, y0: i32, x1: i32, y1: i32) {
    TOUCHEES.with(|t| {
        let mut t = t.borrow_mut();
        let (w, tx, ty) = (t.0 as i32, t.1, t.2 as i32);
        let (x0, y0, x1, y1) = (x0.max(0), y0.max(0), x1.min(w), y1.min(ty * TUILE_SUIVIE as i32));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let q = TUILE_SUIVIE as i32;
        for j in y0 / q..=(y1 - 1) / q {
            for i in x0 / q..=(x1 - 1) / q {
                t.3[j as usize * tx + i as usize] = true;
            }
        }
    });
}

/// Le dessin se fait sur un calque transparent, en couleurs prémultipliées (§15.144, étape 5) : ce qui est posé à
/// demi s'y mêle comme il se mêlerait, une fois le calque posé, à ce qui est dessous.
pub fn calque(oui: bool) {
    CALQUE.with(|c| c.set(oui));
}

/// `c` vu à travers `a`, posé sur le pixel `d` : mêlé à lui, ou sur un calque (`calque`), composé par-dessus.
#[inline]
pub fn meler(d: u32, c: Rgb, a: f32) -> u32 {
    if !CALQUE.with(|k| k.get()) {
        return pack(mix(unpack(d), c, a));
    }
    let da = (d >> 24) as f32 / 255.0;
    let q = unpack(d);
    let b = |v: f32| (v + 0.5).clamp(0.0, 255.0) as u32;
    let oa = a + da * (1.0 - a);
    (b(oa * 255.0) << 24) | (b(c[0] * a + q[0] * (1.0 - a)).min(b(oa * 255.0)) << 16) | (b(c[1] * a + q[1] * (1.0 - a)).min(b(oa * 255.0)) << 8) | b(c[2] * a + q[2] * (1.0 - a)).min(b(oa * 255.0))
}

/// Les bords nets du pixel art (la cour fine, paysage.rs) : l'opacité de chaque pixel posé arrondie à `n` paliers ;
/// 0, lissée comme avant (la baie).
pub fn paliers(n: u8) {
    PALIERS.with(|p| p.set(n));
}

/// Une opacité arrondie aux paliers en cours.
#[inline]
pub fn palier(a: f32) -> f32 {
    match PALIERS.with(|p| p.get()) {
        0 => a,
        n => (a * n as f32).round() / n as f32,
    }
}

/// Une toile : `w` × `h` pixels, ligne après ligne.
pub struct Toile<'a> {
    pub px: &'a mut [u32],
    pub w: usize,
    pub h: usize,
}

impl Toile<'_> {
    /// Pose `c` sur le pixel (x, y), vu à travers `a`.
    #[inline]
    pub fn poser(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        let a = palier(a);
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h || a <= 0.0 {
            return;
        }
        let i = y as usize * self.w + x as usize;
        self.px[i] = if a >= 1.0 { pack(c) } else { meler(self.px[i], c, a) };
        marquer(self.px, x, y, x + 1, y + 1);
    }

    /// Un polygone plein (pair-impair), bords lissés.
    pub fn poly(&mut self, pts: &[(f32, f32)], c: Rgb, a: f32) {
        let n = pts.len();
        if n < 3 || a <= 0.0 {
            return;
        }
        let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for &(x, y) in pts {
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        let (xa, xb) = ((x0.floor() as i32).max(0), (x1.ceil() as i32).min(self.w as i32));
        let (ya, yb) = ((y0.floor() as i32).max(0), (y1.ceil() as i32).min(self.h as i32));
        if xa >= xb || ya >= yb {
            return;
        }
        // les côtés, une fois : du haut vers le bas, et leur pente
        let mut cotes: Vec<(f32, f32, f32, f32)> = Vec::with_capacity(n);
        for k in 0..n {
            let (a, b) = (pts[k], pts[if k + 1 == n { 0 } else { k + 1 }]);
            if a.1 == b.1 {
                continue;
            }
            let (h, l) = if a.1 < b.1 { (a, b) } else { (b, a) };
            cotes.push((h.1, l.1, h.0, (l.0 - h.0) / (l.1 - h.1)));
        }
        let wd = (xb - xa) as usize;
        let mut cov = vec![0f32; wd];
        let mut xs: Vec<f32> = Vec::with_capacity(8);
        for py in ya..yb {
            let mut rien = true;
            let (mut lo, mut hi) = (wd, 0usize);
            for s in 0..4 {
                let sy = py as f32 + (s as f32 + 0.5) / 4.0;
                xs.clear();
                for &(ha, ba, hx, pente) in &cotes {
                    if ha <= sy && sy < ba {
                        xs.push(hx + (sy - ha) * pente);
                    }
                }
                if xs.len() < 2 {
                    continue;
                }
                xs.sort_by(|a, b| a.total_cmp(b));
                for p in xs.chunks_exact(2) {
                    let (l, r) = (p[0] - xa as f32, p[1] - xa as f32);
                    if r <= 0.0 || l >= wd as f32 {
                        continue;
                    }
                    rien = false;
                    lo = lo.min(l.max(0.0) as usize);
                    hi = hi.max((r.ceil() as usize).min(wd));
                    couvrir(&mut cov, l, r, 0.25);
                }
            }
            if rien {
                continue;
            }
            // l'intérieur, couvert en entier : la couleur telle quelle ; les bords, mêlés
            let plein = pack(c);
            marquer(self.px, xa + lo as i32, py, xa + hi as i32, py + 1);
            let ligne = &mut self.px[py as usize * self.w + xa as usize..][..wd];
            for (k, p) in cov[lo..hi].iter_mut().zip(&mut ligne[lo..hi]) {
                if *k > 0.0 {
                    let al = a * k.min(1.0);
                    *p = if al >= 0.999 { plein } else { meler(*p, c, al) };
                    *k = 0.0;
                }
            }
        }
    }

    /// Un trait de `e` pixels d'épaisseur, de a à b.
    pub fn trait_(&mut self, a: (f32, f32), b: (f32, f32), e: f32, c: Rgb, al: f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1e-3);
        let (nx, ny) = (-dy / l * e / 2.0, dx / l * e / 2.0);
        self.poly(&[(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)], c, al);
    }

    /// Une ligne brisée.
    pub fn ligne(&mut self, pts: &[(f32, f32)], e: f32, c: Rgb, al: f32) {
        for p in pts.windows(2) {
            self.trait_(p[0], p[1], e, c, al);
        }
    }

    /// Un disque, au bord net (`doux` 0) ou qui s'estompe vers son bord (`doux` 1).
    pub fn disque(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32, doux: f32) {
        if r <= 0.0 || a <= 0.0 {
            return;
        }
        let (xa, xb) = ((cx - r - 1.0).floor().max(0.0) as i32, ((cx + r + 1.0).ceil() as i32).min(self.w as i32));
        let (ya, yb) = ((cy - r - 1.0).floor().max(0.0) as i32, ((cy + r + 1.0).ceil() as i32).min(self.h as i32));
        let loin = (r + 0.5) * (r + 0.5);
        for y in ya..yb {
            let dy = y as f32 + 0.5 - cy;
            for x in xa..xb {
                let dx = x as f32 + 0.5 - cx;
                let d2 = dx * dx + dy * dy;
                if d2 >= loin {
                    continue;
                }
                let d = d2.sqrt();
                let net = (r - d + 0.5).min(1.0);
                let k = if doux > 0.0 {
                    let f = 1.0 - doux * (d / r).min(1.0);
                    net * f * f
                } else {
                    net
                };
                if k > 0.0 {
                    self.poser(x, y, c, a * k);
                }
            }
        }
    }
}

/// Ajoute `poids` aux pixels que couvre [l, r), au bord près.
fn couvrir(cov: &mut [f32], l: f32, r: f32, poids: f32) {
    let wd = cov.len() as f32;
    let (l, r) = (l.max(0.0), r.min(wd));
    if r <= l {
        return;
    }
    let (il, ir) = (l.floor() as usize, r.floor() as usize);
    if il == ir {
        cov[il] += (r - l) * poids;
        return;
    }
    cov[il] += (il as f32 + 1.0 - l) * poids;
    for v in &mut cov[il + 1..ir] {
        *v += poids;
    }
    if ir < cov.len() {
        cov[ir] += (r - ir as f32) * poids;
    }
}

/// Le morceau d'un polygone entre deux hauteurs (y de `haut` à `bas`).
pub fn bande(pts: &[(f32, f32)], haut: f32, bas: f32) -> Vec<(f32, f32)> {
    let couper = |pts: &[(f32, f32)], garde: &dyn Fn(f32) -> bool, y0: f32| {
        let mut out = Vec::with_capacity(pts.len() + 2);
        for k in 0..pts.len() {
            let a = pts[k];
            let b = pts[(k + 1) % pts.len()];
            let (ia, ib) = (garde(a.1), garde(b.1));
            if ia {
                out.push(a);
            }
            if ia != ib {
                let t = (y0 - a.1) / (b.1 - a.1);
                out.push((a.0 + (b.0 - a.0) * t, y0));
            }
        }
        out
    };
    let p = couper(pts, &|y| y >= haut, haut);
    couper(&p, &|y| y <= bas, bas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_carre_couvre_ses_pixels_et_lisse_ses_bords() {
        let mut px = vec![0xFF00_0000u32; 100];
        let mut t = Toile { px: &mut px, w: 10, h: 10 };
        t.poly(&[(2.0, 2.0), (6.0, 2.0), (6.0, 6.0), (2.0, 6.0)], [255.0, 255.0, 255.0], 1.0);
        assert_eq!(px[3 * 10 + 3], 0xFFFF_FFFF);
        assert_eq!(px[7 * 10 + 7], 0xFF00_0000);
        let mut px = vec![0xFF00_0000u32; 100];
        let mut t = Toile { px: &mut px, w: 10, h: 10 };
        t.poly(&[(2.5, 2.0), (6.0, 2.0), (6.0, 6.0), (2.5, 6.0)], [255.0, 255.0, 255.0], 1.0);
        assert_eq!(px[3 * 10 + 2] & 0xFF, 128, "un demi-pixel couvert à moitié");
    }

    #[test]
    fn une_bande_coupe_un_triangle() {
        let b = bande(&[(0.0, 0.0), (10.0, 10.0), (0.0, 10.0)], 4.0, 6.0);
        assert!(b.iter().all(|p| (4.0..=6.0).contains(&p.1)));
        assert_eq!(b.len(), 4);
    }
}
