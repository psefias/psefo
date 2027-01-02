//! Exact arbitrary-precision rational arithmetic and sound interval values for Psefo.
//!
//! Every datum is represented as a reduced exact rational `Rat = (-1)^neg * num / den` with arbitrary-precision
//! limbs (`BigUint`, base 2^32, zero external crates). No IEEE-754 floating-point error or epsilon tolerance is used
//! anywhere in evaluation, rounding, or interval comparison:
//! - `0.1 + 0.2 == 0.3` is exact.
//! - `999_999_999_999_999.01 + 0.02 == 999_999_999_999_999.03` is exact.
//! - Half-away-from-zero decimal rounding (`49.95 → 50.0`, `-0.05 → -0.1`) is mathematically exact.
//! - Pre-rounded columns (`rounded N`) expand by exact `± 1 / (2 * 10^N)`.
use std::{cmp::Ordering, collections::BTreeMap};

pub type Tri = Option<bool>;

/// Arbitrary-precision unsigned integer in little-endian base-2^32 limbs (no trailing zero limbs).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct BigUint(Vec<u32>);

impl BigUint {
    pub fn zero() -> Self {
        Self(vec![])
    }
    pub fn one() -> Self {
        Self(vec![1])
    }
    pub fn from_u64(v: u64) -> Self {
        if v == 0 {
            Self::zero()
        } else if v <= u32::MAX as u64 {
            Self(vec![v as u32])
        } else {
            Self(vec![v as u32, (v >> 32) as u32])
        }
    }
    pub fn is_zero(&self) -> bool {
        self.0.is_empty()
    }
    pub fn is_one(&self) -> bool {
        self.0.len() == 1 && self.0[0] == 1
    }
    fn trim(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }
    fn bit_len(&self) -> usize {
        match self.0.last() {
            None => 0,
            Some(&top) => (self.0.len() - 1) * 32 + (32 - top.leading_zeros() as usize),
        }
    }
    fn bit(&self, idx: usize) -> bool {
        let limb = idx / 32;
        limb < self.0.len() && ((self.0[limb] >> (idx % 32)) & 1) != 0
    }
    fn set_bit(&mut self, idx: usize) {
        let limb = idx / 32;
        if limb >= self.0.len() {
            self.0.resize(limb + 1, 0);
        }
        self.0[limb] |= 1u32 << (idx % 32);
    }
    fn shl1(&self) -> Self {
        if self.is_zero() {
            return Self::zero();
        }
        let mut out = Vec::with_capacity(self.0.len() + 1);
        let mut carry = 0u32;
        for &d in &self.0 {
            out.push((d << 1) | carry);
            carry = d >> 31;
        }
        if carry != 0 {
            out.push(carry);
        }
        Self(out)
    }
    pub fn add(&self, other: &Self) -> Self {
        let n = self.0.len().max(other.0.len());
        let mut out = Vec::with_capacity(n + 1);
        let mut carry = 0u64;
        for i in 0..n {
            let a = *self.0.get(i).unwrap_or(&0) as u64;
            let b = *other.0.get(i).unwrap_or(&0) as u64;
            let s = a + b + carry;
            out.push(s as u32);
            carry = s >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        Self(out)
    }
    /// Precondition: `self >= other`.
    pub fn sub(&self, other: &Self) -> Self {
        let mut out = Vec::with_capacity(self.0.len());
        let mut borrow = 0i64;
        for (i, &limb) in self.0.iter().enumerate() {
            let a = limb as i64;
            let b = *other.0.get(i).unwrap_or(&0) as i64;
            let mut diff = a - b - borrow;
            if diff < 0 {
                diff += 1i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            out.push(diff as u32);
        }
        let mut r = Self(out);
        r.trim();
        r
    }
    pub fn add_u32(&self, k: u32) -> Self {
        if k == 0 {
            return self.clone();
        }
        self.add(&Self(vec![k]))
    }
    pub fn mul_u32(&self, k: u32) -> Self {
        if self.is_zero() || k == 0 {
            return Self::zero();
        }
        if k == 1 {
            return self.clone();
        }
        let mut out = Vec::with_capacity(self.0.len() + 1);
        let mut carry = 0u64;
        let k64 = k as u64;
        for &d in &self.0 {
            let p = d as u64 * k64 + carry;
            out.push(p as u32);
            carry = p >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        Self(out)
    }
    pub fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut out = vec![0u32; self.0.len() + other.0.len()];
        for (i, &a) in self.0.iter().enumerate() {
            let mut carry = 0u64;
            let a64 = a as u64;
            for (j, &b) in other.0.iter().enumerate() {
                let idx = i + j;
                let prod = a64 * (b as u64) + (out[idx] as u64) + carry;
                out[idx] = prod as u32;
                carry = prod >> 32;
            }
            out[i + other.0.len()] = (out[i + other.0.len()] as u64 + carry) as u32;
        }
        let mut r = Self(out);
        r.trim();
        r
    }
    pub fn div_rem_u32(&self, d: u32) -> (Self, u32) {
        debug_assert!(d != 0);
        if self.is_zero() {
            return (Self::zero(), 0);
        }
        let mut q = vec![0u32; self.0.len()];
        let mut rem = 0u64;
        let d64 = d as u64;
        for i in (0..self.0.len()).rev() {
            let cur = (rem << 32) | (self.0[i] as u64);
            q[i] = (cur / d64) as u32;
            rem = cur % d64;
        }
        let mut res = Self(q);
        res.trim();
        (res, rem as u32)
    }
    pub fn div_rem(&self, d: &Self) -> (Self, Self) {
        debug_assert!(!d.is_zero());
        if self < d {
            return (Self::zero(), self.clone());
        }
        if d.0.len() == 1 {
            let (q, r) = self.div_rem_u32(d.0[0]);
            return (q, Self::from_u64(r as u64));
        }
        let mut q = Self::zero();
        let mut rem = Self::zero();
        for idx in (0..self.bit_len()).rev() {
            rem = rem.shl1();
            if self.bit(idx) {
                rem = rem.add_u32(1);
            }
            if rem >= *d {
                rem = rem.sub(d);
                q.set_bit(idx);
            }
        }
        q.trim();
        (q, rem)
    }
    pub fn gcd(mut a: Self, mut b: Self) -> Self {
        while !b.is_zero() {
            let (_, r) = a.div_rem(&b);
            a = b;
            b = r;
        }
        a
    }
    pub fn pow10(n: u32) -> Self {
        let mut acc = Self::one();
        let mut remaining = n;
        while remaining >= 9 {
            acc = acc.mul_u32(1_000_000_000);
            remaining -= 9;
        }
        if remaining > 0 {
            acc = acc.mul_u32(10u32.pow(remaining));
        }
        acc
    }
    pub fn to_decimal_string(&self) -> String {
        if self.is_zero() {
            return "0".into();
        }
        let mut cur = self.clone();
        let mut chunks = vec![];
        while !cur.is_zero() {
            let (q, r) = cur.div_rem_u32(1_000_000_000);
            chunks.push(r);
            cur = q;
        }
        let mut out = String::new();
        if let Some(&top) = chunks.last() {
            out.push_str(&top.to_string());
            for &c in chunks[..chunks.len() - 1].iter().rev() {
                out.push_str(&format!("{c:09}"));
            }
        }
        out
    }
}

impl Ord for BigUint {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.len().cmp(&other.0.len()).then_with(|| {
            for (a, b) in self.0.iter().rev().zip(other.0.iter().rev()) {
                match a.cmp(b) {
                    Ordering::Equal => continue,
                    ord => return ord,
                }
            }
            Ordering::Equal
        })
    }
}
impl PartialOrd for BigUint {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Reduced exact arbitrary-precision rational: `(-1)^neg * num / den`, `den > 0`, `gcd(num, den) == 1`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rat {
    neg: bool,
    num: BigUint,
    den: BigUint,
}

impl Rat {
    pub fn zero() -> Self {
        Self { neg: false, num: BigUint::zero(), den: BigUint::one() }
    }
    pub fn one() -> Self {
        Self { neg: false, num: BigUint::one(), den: BigUint::one() }
    }
    pub fn from_u64(v: u64) -> Self {
        Self { neg: false, num: BigUint::from_u64(v), den: BigUint::one() }
    }
    pub fn from_i64(v: i64) -> Self {
        if v == 0 { Self::zero() } else { Self { neg: v < 0, num: BigUint::from_u64(v.unsigned_abs()), den: BigUint::one() } }
    }
    pub fn abs(&self) -> Self {
        Self { neg: false, num: self.num.clone(), den: self.den.clone() }
    }
    pub fn from_parts(neg: bool, num: BigUint, den: BigUint) -> Self {
        debug_assert!(!den.is_zero());
        if num.is_zero() {
            return Self::zero();
        }
        if den.is_one() {
            return Self { neg, num, den };
        }
        let g = BigUint::gcd(num.clone(), den.clone());
        if g.is_one() {
            Self { neg, num, den }
        } else {
            let (n, _) = num.div_rem(&g);
            let (d, _) = den.div_rem(&g);
            Self { neg, num: n, den: d }
        }
    }
    /// Parse an exact decimal string (`-?[0-9_]+(\.[0-9_]+)?([eE][+-]?[0-9]+)?`) without touching floating point.
    pub fn parse_decimal(raw: &str) -> Option<Self> {
        let s = raw.trim();
        if s.is_empty() {
            return None;
        }
        let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
            (true, r)
        } else if let Some(r) = s.strip_prefix('+') {
            (false, r)
        } else {
            (false, s)
        };
        let (mantissa, exp): (&str, i32) = match rest.find(['e', 'E']) {
            Some(i) => (&rest[..i], rest[i + 1..].parse().ok()?),
            None => (rest, 0),
        };
        let (int_part, frac_part) = match mantissa.split_once('.') {
            Some((a, b)) => (a, b),
            None => (mantissa, ""),
        };
        let mut digits = String::with_capacity(int_part.len() + frac_part.len());
        let mut frac_len = 0i32;
        for c in int_part.chars() {
            if c == '_' {
                continue;
            }
            if !c.is_ascii_digit() {
                return None;
            }
            digits.push(c);
        }
        for c in frac_part.chars() {
            if c == '_' {
                continue;
            }
            if !c.is_ascii_digit() {
                return None;
            }
            digits.push(c);
            frac_len += 1;
        }
        if digits.is_empty() {
            return None;
        }
        let mut num = BigUint::zero();
        for chunk in digits.as_bytes().chunks(9) {
            let val: u32 = std::str::from_utf8(chunk).ok()?.parse().ok()?;
            num = num.mul_u32(10u32.pow(chunk.len() as u32)).add_u32(val);
        }
        const MAX_DEC_EXP: u32 = 10_000;
        let net_exp = exp.checked_sub(frac_len)?;
        if net_exp.unsigned_abs() > MAX_DEC_EXP {
            return None;
        }
        if net_exp >= 0 {
            Some(Self::from_parts(neg, num.mul(&BigUint::pow10(net_exp as u32)), BigUint::one()))
        } else {
            Some(Self::from_parts(neg, num, BigUint::pow10((-net_exp) as u32)))
        }
    }
    pub fn from_f64(x: f64) -> Option<Self> {
        if !x.is_finite() {
            return None;
        }
        Self::parse_decimal(&x.to_string())
    }
    pub fn half_ulp(decimals: u32) -> Self {
        Self::from_parts(false, BigUint::one(), BigUint::pow10(decimals).mul_u32(2))
    }
    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }
    pub fn is_neg(&self) -> bool {
        self.neg && !self.num.is_zero()
    }
    pub fn is_pos(&self) -> bool {
        !self.neg && !self.num.is_zero()
    }
    pub fn is_integer(&self) -> bool {
        self.den.is_one()
    }
    pub fn neg(&self) -> Self {
        if self.is_zero() { Self::zero() } else { Self { neg: !self.neg, num: self.num.clone(), den: self.den.clone() } }
    }
    pub fn add(&self, other: &Self) -> Self {
        if self.is_zero() {
            return other.clone();
        }
        if other.is_zero() {
            return self.clone();
        }
        let a = self.num.mul(&other.den);
        let b = other.num.mul(&self.den);
        let den = self.den.mul(&other.den);
        if self.neg == other.neg {
            Self::from_parts(self.neg, a.add(&b), den)
        } else if a >= b {
            Self::from_parts(self.neg, a.sub(&b), den)
        } else {
            Self::from_parts(other.neg, b.sub(&a), den)
        }
    }
    pub fn sub(&self, other: &Self) -> Self {
        self.add(&other.neg())
    }
    pub fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        Self::from_parts(self.neg ^ other.neg, self.num.mul(&other.num), self.den.mul(&other.den))
    }
    pub fn div(&self, other: &Self) -> Option<Self> {
        if other.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some(Self::zero());
        }
        Some(Self::from_parts(self.neg ^ other.neg, self.num.mul(&other.den), self.den.mul(&other.num)))
    }
    /// Exact half-away-from-zero rounding to `decimals` decimal places: `49.95 → 50.0`, `-0.05 → -0.1`.
    pub fn round(&self, decimals: u32) -> Self {
        if self.is_zero() {
            return Self::zero();
        }
        let scale = BigUint::pow10(decimals);
        let scaled = self.num.mul(&scale);
        let (mut q, r) = scaled.div_rem(&self.den);
        if r.shl1() >= self.den {
            q = q.add_u32(1);
        }
        Self::from_parts(self.neg, q, scale)
    }
    /// Exact fixed-decimal string representation (rounded half away from zero).
    pub fn format_fixed(&self, decimals: u32) -> String {
        let scale = BigUint::pow10(decimals);
        let scaled = self.num.mul(&scale);
        let (mut q, r) = scaled.div_rem(&self.den);
        if r.shl1() >= self.den {
            q = q.add_u32(1);
        }
        if q.is_zero() {
            return if decimals == 0 { "0".into() } else { format!("0.{}", "0".repeat(decimals as usize)) };
        }
        let sign = if self.neg { "-" } else { "" };
        if decimals == 0 {
            return format!("{sign}{}", q.to_decimal_string());
        }
        let digits = q.to_decimal_string();
        let d = decimals as usize;
        if digits.len() <= d {
            format!("{sign}0.{}{digits}", "0".repeat(d - digits.len()))
        } else {
            let split = digits.len() - d;
            format!("{sign}{}.{}", &digits[..split], &digits[split..])
        }
    }
    /// Exact short decimal representation (rounded to `max_decimals` with trailing fractional zeros trimmed).
    pub fn format_short(&self, max_decimals: u32) -> String {
        let s = self.format_fixed(max_decimals);
        if !s.contains('.') {
            return s;
        }
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        if trimmed == "-0" { "0".into() } else { trimmed.to_owned() }
    }
    /// Canonical exact reduced fraction string (e.g. `"69/250"`, `"-3/1"`).
    pub fn to_exact_string(&self) -> String {
        let sign = if self.neg && !self.is_zero() { "-" } else { "" };
        format!("{sign}{}/{}", self.num.to_decimal_string(), self.den.to_decimal_string())
    }
}

impl Ord for Rat {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.is_neg(), other.is_neg()) {
            // whole numbers, and the ones with the same decimals
            (false, false) if self.den == other.den => self.num.cmp(&other.num),
            (true, true) if self.den == other.den => other.num.cmp(&self.num),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => self.num.mul(&other.den).cmp(&other.num.mul(&self.den)),
            (true, true) => other.num.mul(&self.den).cmp(&self.num.mul(&other.den)),
        }
    }
}
impl PartialOrd for Rat {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Extended exact rational (`-∞`, finite `Rat`, `+∞`) for sound interval bounds with missing values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Exact {
    NegInf,
    Fin(Rat),
    PosInf,
}

impl Exact {
    pub fn is_infinite(&self) -> bool {
        !matches!(self, Self::Fin(_))
    }
    pub fn as_fin(&self) -> Option<&Rat> {
        if let Self::Fin(r) = self { Some(r) } else { None }
    }
    pub fn is_integer(&self) -> bool {
        matches!(self, Self::Fin(r) if r.is_integer()) || self.is_infinite()
    }
    pub fn round(&self, decimals: u32) -> Self {
        match self {
            Self::Fin(r) => Self::Fin(r.round(decimals)),
            other => other.clone(),
        }
    }
    pub fn add(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::Fin(a), Self::Fin(b)) => Self::Fin(a.add(b)),
            (Self::PosInf, _) | (_, Self::PosInf) => Self::PosInf,
            _ => Self::NegInf,
        }
    }
    pub fn sub(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::Fin(a), Self::Fin(b)) => Self::Fin(a.sub(b)),
            (Self::PosInf, Self::Fin(_)) | (Self::PosInf, Self::NegInf) | (Self::Fin(_), Self::NegInf) => Self::PosInf,
            _ => Self::NegInf,
        }
    }
    pub fn scale(&self, k: &Rat) -> Self {
        match self {
            Self::Fin(r) => Self::Fin(r.mul(k)),
            Self::PosInf => {
                if k.is_neg() {
                    Self::NegInf
                } else if k.is_zero() {
                    Self::Fin(Rat::zero())
                } else {
                    Self::PosInf
                }
            }
            Self::NegInf => {
                if k.is_neg() {
                    Self::PosInf
                } else if k.is_zero() {
                    Self::Fin(Rat::zero())
                } else {
                    Self::NegInf
                }
            }
        }
    }
    /// Exact division of any signed `Exact` by a strictly positive `Exact` (`other > 0`).
    pub fn div_pos(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::Fin(a), Self::Fin(b)) => {
                a.div(b).map_or_else(|| if a.is_neg() { Self::NegInf } else { Self::PosInf }, Self::Fin)
            }
            (Self::Fin(_), Self::PosInf) => Self::Fin(Rat::zero()),
            (Self::PosInf, Self::Fin(_)) | (Self::PosInf, Self::PosInf) => Self::PosInf,
            (Self::NegInf, Self::Fin(_)) | (Self::NegInf, Self::PosInf) => Self::NegInf,
            _ => Self::PosInf,
        }
    }
}

impl Ord for Exact {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::NegInf, Self::NegInf) | (Self::PosInf, Self::PosInf) => Ordering::Equal,
            (Self::NegInf, _) | (_, Self::PosInf) => Ordering::Less,
            (Self::PosInf, _) | (_, Self::NegInf) => Ordering::Greater,
            (Self::Fin(a), Self::Fin(b)) => a.cmp(b),
        }
    }
}
impl PartialOrd for Exact {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// An exact interval `[lo, hi]` over extended rationals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interval {
    pub lo: Exact,
    pub hi: Exact,
}

impl Interval {
    pub fn point(x: Rat) -> Self {
        Self { lo: Exact::Fin(x.clone()), hi: Exact::Fin(x) }
    }
    pub fn point_of(x: Exact) -> Self {
        Self { lo: x.clone(), hi: x }
    }
    pub fn is_point(&self) -> bool {
        self.lo == self.hi && !self.lo.is_infinite()
    }
    pub fn round(&self, decimals: u32) -> Self {
        Self { lo: self.lo.round(decimals), hi: self.hi.round(decimals) }
    }
    pub fn plus(&self, b: &Self) -> Self {
        let lo = match (&self.lo, &b.lo) {
            (Exact::PosInf, Exact::NegInf) | (Exact::NegInf, Exact::PosInf) => Exact::NegInf,
            _ => self.lo.add(&b.lo),
        };
        let hi = match (&self.hi, &b.hi) {
            (Exact::PosInf, Exact::NegInf) | (Exact::NegInf, Exact::PosInf) => Exact::PosInf,
            _ => self.hi.add(&b.hi),
        };
        Self { lo, hi }
    }
    pub fn minus(&self, b: &Self) -> Self {
        let lo = match (&self.lo, &b.hi) {
            (Exact::PosInf, Exact::PosInf) | (Exact::NegInf, Exact::NegInf) => Exact::NegInf,
            _ => self.lo.sub(&b.hi),
        };
        let hi = match (&self.hi, &b.lo) {
            (Exact::PosInf, Exact::PosInf) | (Exact::NegInf, Exact::NegInf) => Exact::PosInf,
            _ => self.hi.sub(&b.lo),
        };
        Self { lo, hi }
    }
    /// Exact signed interval division `self / b` whenever `0` is not in `[b.lo, b.hi]`.
    pub fn over(&self, b: &Self) -> Option<Self> {
        let zero = Exact::Fin(Rat::zero());
        if b.lo > zero {
            if b.lo.is_infinite() {
                return None;
            }
            let lo = if self.lo < zero { self.lo.div_pos(&b.lo) } else { self.lo.div_pos(&b.hi) };
            let hi = if self.hi < zero { self.hi.div_pos(&b.hi) } else { self.hi.div_pos(&b.lo) };
            Some(Self { lo, hi })
        } else if b.hi < zero {
            if b.hi.is_infinite() {
                return None;
            }
            let neg_one = Rat::from_i64(-1);
            self.scale(&neg_one).over(&b.scale(&neg_one))
        } else {
            None
        }
    }
    pub fn scale(&self, k: &Rat) -> Self {
        if k.is_neg() {
            Self { lo: self.hi.scale(k), hi: self.lo.scale(k) }
        } else {
            Self { lo: self.lo.scale(k), hi: self.hi.scale(k) }
        }
    }
    pub fn greater(&self, b: &Self) -> Tri {
        if self.lo > b.hi {
            Some(true)
        } else if self.hi <= b.lo {
            Some(false)
        } else {
            None
        }
    }
    pub fn at_least(&self, b: &Self) -> Tri {
        b.greater(self).map(|t| !t)
    }
    pub fn equal(&self, b: &Self) -> Tri {
        if self.is_point() && b.is_point() && self.lo == b.lo {
            Some(true)
        } else if self.lo > b.hi || b.lo > self.hi {
            Some(false)
        } else {
            None
        }
    }
}

/// Exact half-away-from-zero rounding on `f64` (delegates to exact `Rat`).
pub fn round(x: f64, decimals: u32) -> f64 {
    Rat::from_f64(x).and_then(|r| r.format_fixed(decimals).parse::<f64>().ok()).unwrap_or(x)
}

/// False wins, then unknown (Kleene three-valued conjunction).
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
/// True wins, then unknown (Kleene three-valued disjunction).
pub fn any(ts: impl IntoIterator<Item = Tri>) -> Tri {
    all(ts.into_iter().map(|t| t.map(|x| !x))).map(|x| !x)
}

/// Exact rational Affine Arithmetic form:
/// $\hat{x} = x_0 + \sum_{i \in S} x_i \varepsilon_i + e_{\mathrm{nl}} \varepsilon_{\mathrm{nl}}$
/// where all coefficients are reduced rationals (`Rat`) and each noise symbol $\varepsilon_i \in [-1, 1]$.
///
/// Tracks first-order correlations across shared pre-rounded cells so linear dependencies cancel
/// exactly ($\hat{x} - \hat{x} = 0$) instead of widening via classical Moore interval arithmetic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AffineRat {
    pub center: Rat,
    pub terms: BTreeMap<u64, Rat>,
    pub nonlin: Rat,
}

impl AffineRat {
    /// Exact constant (zero noise symbols).
    pub fn constant(x: Rat) -> Self {
        Self { center: x, terms: BTreeMap::new(), nonlin: Rat::zero() }
    }

    /// Introduce an independent pre-rounded uncertainty symbol `sym_id` for closed `[lo, hi]`.
    pub fn from_bounds(sym_id: u64, lo: &Rat, hi: &Rat) -> Self {
        let half = Rat::from_i64(1).div(&Rat::from_i64(2)).unwrap();
        let center = lo.add(hi).mul(&half);
        let radius = hi.sub(lo).mul(&half).abs();
        let mut terms = BTreeMap::new();
        if !radius.is_zero() {
            terms.insert(sym_id, radius);
        }
        Self { center, terms, nonlin: Rat::zero() }
    }

    /// Total first-order + non-linear radius $\sum |x_i| + |e_{\mathrm{nl}}| \in \mathbb{Q}_{\ge 0}$.
    pub fn radius(&self) -> Rat {
        let mut r = self.nonlin.abs();
        for coeff in self.terms.values() {
            r = r.add(&coeff.abs());
        }
        r
    }

    /// Sound closed interval enclosure `[center - radius, center + radius]`.
    pub fn to_interval(&self) -> Interval {
        let rad = self.radius();
        Interval { lo: Exact::Fin(self.center.sub(&rad)), hi: Exact::Fin(self.center.add(&rad)) }
    }

    /// Exact affine addition preserving shared noise correlations.
    pub fn add(&self, other: &Self) -> Self {
        let mut terms = self.terms.clone();
        for (&id, coeff) in &other.terms {
            let sum = match terms.get(&id) {
                Some(prev) => prev.add(coeff),
                None => coeff.clone(),
            };
            if sum.is_zero() {
                terms.remove(&id);
            } else {
                terms.insert(id, sum);
            }
        }
        Self { center: self.center.add(&other.center), terms, nonlin: self.nonlin.abs().add(&other.nonlin.abs()) }
    }

    /// Exact affine subtraction ($\hat{x} - \hat{x} = 0$ identically when noise IDs match).
    pub fn sub(&self, other: &Self) -> Self {
        self.add(&other.scale(&Rat::from_i64(-1)))
    }

    /// Exact rational scalar multiplication.
    pub fn scale(&self, k: &Rat) -> Self {
        if k.is_zero() {
            return Self::constant(Rat::zero());
        }
        let mut terms = BTreeMap::new();
        for (&id, coeff) in &self.terms {
            let prod = coeff.mul(k);
            if !prod.is_zero() {
                terms.insert(id, prod);
            }
        }
        Self { center: self.center.mul(k), terms, nonlin: self.nonlin.abs().mul(&k.abs()) }
    }

    /// Sound affine multiplication folding quadratic noise cross-products into `nonlin`.
    pub fn mul(&self, other: &Self) -> Self {
        let center = self.center.mul(&other.center);
        let mut terms = BTreeMap::new();
        for (&id, coeff) in &self.terms {
            let c = coeff.mul(&other.center);
            if !c.is_zero() {
                terms.insert(id, c);
            }
        }
        for (&id, coeff) in &other.terms {
            let c = coeff.mul(&self.center);
            let sum = terms.get(&id).map_or_else(|| c.clone(), |prev| prev.add(&c));
            if sum.is_zero() {
                terms.remove(&id);
            } else {
                terms.insert(id, sum);
            }
        }
        let nonlin = self
            .center
            .abs()
            .mul(&other.nonlin.abs())
            .add(&other.center.abs().mul(&self.nonlin.abs()))
            .add(&self.radius().mul(&other.radius()));
        Self { center, terms, nonlin }
    }

    /// Sound division via interval reciprocal enclosure whenever `0` lies strictly outside `other.to_interval()`.
    pub fn over(&self, other: &Self) -> Option<Interval> {
        self.to_interval().over(&other.to_interval())
    }
}
