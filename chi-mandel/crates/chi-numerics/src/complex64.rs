//! Explicit double-precision complex arithmetic.

use std::ops::{Add, Mul, Sub};

/// A complex number in `f64` components.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Complex64 {
    pub re: f64,
    pub im: f64,
}

impl Complex64 {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };

    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    /// Squared magnitude `re^2 + im^2`; avoids the square root so the
    /// escape test can compare against `4.0` directly.
    pub fn norm_sqr(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    /// Complex square, the Mandelbrot inner loop:
    /// `(x + iy)^2 = (x^2 - y^2) + i(2xy)`.
    pub fn sqr(self) -> Self {
        Self {
            re: self.re * self.re - self.im * self.im,
            im: 2.0 * self.re * self.im,
        }
    }

    /// Complex conjugate.
    pub fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }
}

impl Add for Complex64 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

impl Sub for Complex64 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }
}

impl Mul for Complex64 {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_matches_multiplication() {
        let z = Complex64::new(3.0, -2.0);
        assert_eq!(z.sqr(), z * z);
    }

    #[test]
    fn square_known_value() {
        // (1 + 2i)^2 = 1 + 4i - 4 = -3 + 4i
        assert_eq!(Complex64::new(1.0, 2.0).sqr(), Complex64::new(-3.0, 4.0));
    }

    #[test]
    fn one_mandelbrot_iteration_from_zero_gives_c() {
        // z1 = z0^2 + c = c when z0 = 0.
        let c = Complex64::new(-0.5, 0.25);
        assert_eq!(Complex64::ZERO.sqr() + c, c);
    }

    #[test]
    fn norm_sqr_is_squared_magnitude() {
        assert_eq!(Complex64::new(3.0, 4.0).norm_sqr(), 25.0);
    }

    #[test]
    fn conjugate_negates_imaginary() {
        assert_eq!(Complex64::new(1.5, -2.5).conj(), Complex64::new(1.5, 2.5));
    }
}
