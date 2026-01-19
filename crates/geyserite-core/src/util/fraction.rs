//! Fraction type for accurate rational number representation
//!
//! Ported from: org/geysermc/geyser/util/thirdparty/Fraction.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/thirdparty/Fraction.java
//!
//! Originally from Apache Commons Lang. Used for bundle capacity calculation.

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, Div, Mul, Neg, Sub};

/// A fraction representing a rational number numerator/denominator
///
/// This implementation stores fractions accurately without floating-point errors.
/// Used for Minecraft bundle capacity calculations.
#[derive(Clone, Copy)]
pub struct Fraction {
    numerator: i32,
    denominator: i32,
}

impl Fraction {
    /// Fraction representation of 0
    pub const ZERO: Fraction = Fraction { numerator: 0, denominator: 1 };
    /// Fraction representation of 1
    pub const ONE: Fraction = Fraction { numerator: 1, denominator: 1 };
    /// Fraction representation of 1/2
    pub const ONE_HALF: Fraction = Fraction { numerator: 1, denominator: 2 };
    /// Fraction representation of 1/4
    pub const ONE_QUARTER: Fraction = Fraction { numerator: 1, denominator: 4 };
    /// Fraction representation of 1/64 (used in bundles)
    pub const ONE_64TH: Fraction = Fraction { numerator: 1, denominator: 64 };

    /// Create a new fraction in const context
    ///
    /// # Safety
    /// Denominator must not be zero. In const context, this cannot be validated
    /// at compile time, so the caller must ensure this invariant.
    pub const fn new_const(numerator: i32, denominator: i32) -> Self {
        // Note: In const context we can't do runtime checks or complex logic
        // Caller must ensure denominator is positive and non-zero
        Self { numerator, denominator }
    }

    /// Create a new fraction
    ///
    /// # Panics
    /// Panics if denominator is zero
    pub fn new(numerator: i32, denominator: i32) -> Self {
        assert!(denominator != 0, "denominator cannot be zero");
        
        let (num, den) = if denominator < 0 {
            (-numerator, -denominator)
        } else {
            (numerator, denominator)
        };
        
        Self { numerator: num, denominator: den }
    }

    /// Create a reduced fraction (simplest form)
    pub fn reduced(numerator: i32, denominator: i32) -> Self {
        assert!(denominator != 0, "denominator cannot be zero");
        
        if numerator == 0 {
            return Self::ZERO;
        }
        
        let (mut num, mut den) = if denominator < 0 {
            (-numerator, -denominator)
        } else {
            (numerator, denominator)
        };
        
        let gcd = Self::gcd(num.abs(), den);
        num /= gcd;
        den /= gcd;
        
        Self { numerator: num, denominator: den }
    }

    /// Get the numerator
    pub fn numerator(&self) -> i32 {
        self.numerator
    }

    /// Get the denominator
    pub fn denominator(&self) -> i32 {
        self.denominator
    }

    /// Convert to f64
    pub fn to_f64(&self) -> f64 {
        self.numerator as f64 / self.denominator as f64
    }

    /// Convert to f32
    pub fn to_f32(&self) -> f32 {
        self.numerator as f32 / self.denominator as f32
    }

    /// Get the integer part (truncated towards zero)
    pub fn to_int(&self) -> i32 {
        self.numerator / self.denominator
    }

    /// Check if fraction is zero
    pub fn is_zero(&self) -> bool {
        self.numerator == 0
    }

    /// Check if fraction is negative
    pub fn is_negative(&self) -> bool {
        self.numerator < 0
    }

    /// Get absolute value
    pub fn abs(&self) -> Self {
        if self.numerator >= 0 {
            *self
        } else {
            Self::new(-self.numerator, self.denominator)
        }
    }

    /// Reduce to simplest form
    pub fn reduce(&self) -> Self {
        Self::reduced(self.numerator, self.denominator)
    }

    /// Invert the fraction (1/x)
    ///
    /// # Panics
    /// Panics if fraction is zero
    pub fn invert(&self) -> Self {
        assert!(self.numerator != 0, "cannot invert zero");
        if self.numerator < 0 {
            Self::new(-self.denominator, -self.numerator)
        } else {
            Self::new(self.denominator, self.numerator)
        }
    }

    /// Calculate GCD using binary algorithm
    fn gcd(mut a: i32, mut b: i32) -> i32 {
        if a == 0 {
            return b.abs();
        }
        if b == 0 {
            return a.abs();
        }
        
        a = a.abs();
        b = b.abs();
        
        let mut k = 0;
        while ((a | b) & 1) == 0 {
            a >>= 1;
            b >>= 1;
            k += 1;
        }
        
        while (a & 1) == 0 {
            a >>= 1;
        }
        
        loop {
            while (b & 1) == 0 {
                b >>= 1;
            }
            
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            
            b -= a;
            
            if b == 0 {
                return a << k;
            }
        }
    }
}

impl fmt::Debug for Fraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

impl fmt::Display for Fraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

impl PartialEq for Fraction {
    fn eq(&self, other: &Self) -> bool {
        // Cross multiply to compare
        (self.numerator as i64) * (other.denominator as i64)
            == (other.numerator as i64) * (self.denominator as i64)
    }
}

impl Eq for Fraction {}

impl PartialOrd for Fraction {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Fraction {
    fn cmp(&self, other: &Self) -> Ordering {
        let left = (self.numerator as i64) * (other.denominator as i64);
        let right = (other.numerator as i64) * (self.denominator as i64);
        left.cmp(&right)
    }
}

impl std::hash::Hash for Fraction {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let reduced = self.reduce();
        reduced.numerator.hash(state);
        reduced.denominator.hash(state);
    }
}

impl Add for Fraction {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let gcd = Self::gcd(self.denominator, other.denominator);
        let lcm = (self.denominator / gcd) * other.denominator;
        let num = self.numerator * (lcm / self.denominator)
            + other.numerator * (lcm / other.denominator);
        Self::reduced(num, lcm)
    }
}

impl Sub for Fraction {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        self + (-other)
    }
}

impl Mul for Fraction {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        let gcd1 = Self::gcd(self.numerator.abs(), other.denominator);
        let gcd2 = Self::gcd(other.numerator.abs(), self.denominator);
        Self::new(
            (self.numerator / gcd1) * (other.numerator / gcd2),
            (self.denominator / gcd2) * (other.denominator / gcd1),
        )
    }
}

impl Div for Fraction {
    type Output = Self;

    fn div(self, other: Self) -> Self {
        self * other.invert()
    }
}

impl Neg for Fraction {
    type Output = Self;

    fn neg(self) -> Self {
        Self::new(-self.numerator, self.denominator)
    }
}

impl Default for Fraction {
    fn default() -> Self {
        Self::ZERO
    }
}

impl From<i32> for Fraction {
    fn from(value: i32) -> Self {
        Self::new(value, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new() {
        let f = Fraction::new(3, 4);
        assert_eq!(f.numerator(), 3);
        assert_eq!(f.denominator(), 4);
    }

    #[test]
    fn test_reduced() {
        let f = Fraction::reduced(4, 8);
        assert_eq!(f.numerator(), 1);
        assert_eq!(f.denominator(), 2);
    }

    #[test]
    fn test_equality() {
        let f1 = Fraction::new(1, 2);
        let f2 = Fraction::new(2, 4);
        assert_eq!(f1, f2);
    }

    #[test]
    fn test_add() {
        let f1 = Fraction::new(1, 4);
        let f2 = Fraction::new(1, 4);
        let result = f1 + f2;
        assert_eq!(result, Fraction::ONE_HALF);
    }

    #[test]
    fn test_mul() {
        let f1 = Fraction::new(2, 3);
        let f2 = Fraction::new(3, 4);
        let result = f1 * f2;
        assert_eq!(result, Fraction::ONE_HALF);
    }

    #[test]
    fn test_comparison() {
        let f1 = Fraction::new(1, 4);
        let f2 = Fraction::new(1, 2);
        assert!(f1 < f2);
    }

    #[test]
    fn test_to_f64() {
        let f = Fraction::new(1, 4);
        assert!((f.to_f64() - 0.25).abs() < f64::EPSILON);
    }
}
