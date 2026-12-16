//! Values of the evaluator: an interval. An exact datum is a point; a column frozen already rounded is the range it may
//! have come from; what an extract leaves out widens the range. A comparison of ranges is true, false or unknown.
pub type Tri = Option<bool>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
}

const EPS: f64 = 1e-9;
fn size(x: f64) -> f64 {
    if x.is_finite() { x.abs() } else { 1.0 }
}
pub fn same(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= EPS * size(a).max(size(b)).max(1.0)
}
fn above(a: f64, b: f64) -> bool {
    a > b && !same(a, b)
}

/// Rounds half away from zero, as a reader does: 49.95 → 50.0, −0.05 → −0.1.
pub fn round(x: f64, decimals: u32) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let f = 10f64.powi(decimals as i32);
    let r = x.signum() * (x.abs() * f * (1.0 + 1e-12)).round() / f;
    if r == 0.0 { 0.0 } else { r }
}

impl Interval {
    pub fn point(x: f64) -> Self {
        Self { lo: x, hi: x }
    }
    pub fn is_point(self) -> bool {
        same(self.lo, self.hi)
    }
    pub fn round(self, decimals: u32) -> Self {
        Self { lo: round(self.lo, decimals), hi: round(self.hi, decimals) }
    }
    pub fn minus(self, b: Self) -> Self {
        Self { lo: self.lo - b.hi, hi: self.hi - b.lo }
    }
    /// For a positive `b` and a `self` that is not negative.
    pub fn over(self, b: Self) -> Option<Self> {
        (b.lo > 0.0 && self.lo >= 0.0).then(|| Self { lo: self.lo / b.hi, hi: self.hi / b.lo })
    }
    pub fn scale(self, k: f64) -> Self {
        Self { lo: self.lo * k, hi: self.hi * k }
    }
    pub fn greater(self, b: Self) -> Tri {
        if above(self.lo, b.hi) {
            Some(true)
        } else if !above(self.hi, b.lo) {
            Some(false)
        } else {
            None
        }
    }
    pub fn at_least(self, b: Self) -> Tri {
        b.greater(self).map(|t| !t)
    }
    pub fn equal(self, b: Self) -> Tri {
        if self.is_point() && b.is_point() && same(self.lo, b.lo) {
            Some(true)
        } else if above(self.lo, b.hi) || above(b.lo, self.hi) {
            Some(false)
        } else {
            None
        }
    }
}

/// False wins, then unknown.
pub fn all(ts: impl IntoIterator<Item = Tri>) -> Tri {
    let mut out = Some(true);
    for t in ts {
        match t {
            Some(false) => return Some(false),
            None => out = None,
            _ => {}
        }
    }
    out
}
/// True wins, then unknown.
pub fn any(ts: impl IntoIterator<Item = Tri>) -> Tri {
    all(ts.into_iter().map(|t| t.map(|x| !x))).map(|x| !x)
}
