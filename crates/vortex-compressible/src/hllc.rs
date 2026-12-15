use std::ops::{Add, Mul, Sub};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cons {
    pub rho: f32,
    pub rhou: f32,
    pub rhov: f32,
    pub rhow: f32,
    pub e: f32,
}

impl Cons {
    #[inline]
    pub fn zero() -> Self {
        Self::default()
    }
}

impl Add for Cons {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self {
            rho: self.rho + rhs.rho,
            rhou: self.rhou + rhs.rhou,
            rhov: self.rhov + rhs.rhov,
            rhow: self.rhow + rhs.rhow,
            e: self.e + rhs.e,
        }
    }
}

impl Sub for Cons {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self {
            rho: self.rho - rhs.rho,
            rhou: self.rhou - rhs.rhou,
            rhov: self.rhov - rhs.rhov,
            rhow: self.rhow - rhs.rhow,
            e: self.e - rhs.e,
        }
    }
}

impl Mul<f32> for Cons {
    type Output = Self;
    #[inline]
    fn mul(self, s: f32) -> Self {
        Self {
            rho: self.rho * s,
            rhou: self.rhou * s,
            rhov: self.rhov * s,
            rhow: self.rhow * s,
            e: self.e * s,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Prim {
    pub rho: f32,
    pub u: f32,
    pub v: f32,
    pub w: f32,
    pub p: f32,
}

#[inline]
pub fn cons_to_prim(u: Cons, gamma: f32) -> Prim {
    let rho = u.rho.max(1e-5);
    let inv = 1.0 / rho;
    let vx = u.rhou * inv;
    let vy = u.rhov * inv;
    let vz = u.rhow * inv;
    let ke = 0.5 * rho * (vx * vx + vy * vy + vz * vz);
    let p = ((gamma - 1.0) * (u.e - ke)).max(1e-5);
    Prim {
        rho,
        u: vx,
        v: vy,
        w: vz,
        p,
    }
}

#[inline]
pub fn prim_to_cons(p: Prim, gamma: f32) -> Cons {
    let rho = p.rho.max(1e-5);
    let pr = p.p.max(1e-5);
    let ke = 0.5 * rho * (p.u * p.u + p.v * p.v + p.w * p.w);
    Cons {
        rho,
        rhou: rho * p.u,
        rhov: rho * p.v,
        rhow: rho * p.w,
        e: pr / (gamma - 1.0) + ke,
    }
}

#[inline]
pub fn sound_speed(p: Prim, gamma: f32) -> f32 {
    (gamma * p.p.max(1e-5) / p.rho.max(1e-5)).sqrt()
}

#[inline]
pub fn minmod(a: f32, b: f32) -> f32 {
    if a * b <= 0.0 {
        0.0
    } else if a.abs() < b.abs() {
        a
    } else {
        b
    }
}

#[inline]
fn euler_flux_x(p: Prim, u_cons: Cons) -> Cons {
    Cons {
        rho: u_cons.rhou,
        rhou: u_cons.rhou * p.u + p.p,
        rhov: u_cons.rhov * p.u,
        rhow: u_cons.rhow * p.u,
        e: (u_cons.e + p.p) * p.u,
    }
}

/// Exact Toro (1994) HLLC approximate Riemann solver along +X.
#[inline]
pub fn hllc_flux_x(left: Prim, right: Prim, gamma: f32) -> Cons {
    let ul = prim_to_cons(left, gamma);
    let ur = prim_to_cons(right, gamma);
    let al = sound_speed(left, gamma);
    let ar = sound_speed(right, gamma);

    // Einfeldt / Davis wave speed estimates
    let sl = (left.u - al).min(right.u - ar);
    let sr = (left.u + al).max(right.u + ar);

    if sl >= 0.0 {
        return euler_flux_x(left, ul);
    }
    if sr <= 0.0 {
        return euler_flux_x(right, ur);
    }

    let denom = left.rho * (sl - left.u) - right.rho * (sr - right.u);
    let s_star = if denom.abs() > 1e-12 {
        (right.p - left.p + left.rho * left.u * (sl - left.u)
            - right.rho * right.u * (sr - right.u))
            / denom
    } else {
        0.5 * (left.u + right.u)
    };

    if s_star >= 0.0 {
        let fl = euler_flux_x(left, ul);
        let factor = if (sl - s_star).abs() > 1e-12 {
            left.rho * (sl - left.u) / (sl - s_star)
        } else {
            left.rho
        };
        let denom_l = left.rho * (sl - left.u);
        let p_term = if denom_l.abs() > 1e-12 {
            left.p / denom_l
        } else {
            0.0
        };
        let u_star_l = Cons {
            rho: factor,
            rhou: factor * s_star,
            rhov: factor * left.v,
            rhow: factor * left.w,
            e: factor * (ul.e / left.rho + (s_star - left.u) * (s_star + p_term)),
        };
        fl + (u_star_l - ul) * sl
    } else {
        let fr = euler_flux_x(right, ur);
        let factor = if (sr - s_star).abs() > 1e-12 {
            right.rho * (sr - right.u) / (sr - s_star)
        } else {
            right.rho
        };
        let denom_r = right.rho * (sr - right.u);
        let p_term = if denom_r.abs() > 1e-12 {
            right.p / denom_r
        } else {
            0.0
        };
        let u_star_r = Cons {
            rho: factor,
            rhou: factor * s_star,
            rhov: factor * right.v,
            rhow: factor * right.w,
            e: factor * (ur.e / right.rho + (s_star - right.u) * (s_star + p_term)),
        };
        fr + (u_star_r - ur) * sr
    }
}

#[inline]
pub fn hllc_flux_y(left: Prim, right: Prim, gamma: f32) -> Cons {
    let l_rot = Prim {
        rho: left.rho,
        u: left.v,
        v: left.w,
        w: left.u,
        p: left.p,
    };
    let r_rot = Prim {
        rho: right.rho,
        u: right.v,
        v: right.w,
        w: right.u,
        p: right.p,
    };
    let f = hllc_flux_x(l_rot, r_rot, gamma);
    Cons {
        rho: f.rho,
        rhou: f.rhow,
        rhov: f.rhou,
        rhow: f.rhov,
        e: f.e,
    }
}

#[inline]
pub fn hllc_flux_z(left: Prim, right: Prim, gamma: f32) -> Cons {
    let l_rot = Prim {
        rho: left.rho,
        u: left.w,
        v: left.u,
        w: left.v,
        p: left.p,
    };
    let r_rot = Prim {
        rho: right.rho,
        u: right.w,
        v: right.u,
        w: right.v,
        p: right.p,
    };
    let f = hllc_flux_x(l_rot, r_rot, gamma);
    Cons {
        rho: f.rho,
        rhou: f.rhov,
        rhov: f.rhow,
        rhow: f.rhou,
        e: f.e,
    }
}
