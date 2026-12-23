//! The units the program counts in: a number with one is of a type of its own.

use crate::rt::Show;
use crate::rt::float::Float;

/// Floats in `m`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatM(pub Float);

impl Show for FloatM {
    fn show(&self) -> String {
        format!("{}[m]", self.0.show())
    }
}

/// Floats in `m*kg/s^3`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatMKgPerS3(pub Float);

impl Show for FloatMKgPerS3 {
    fn show(&self) -> String {
        format!("{}[m*kg/s^3]", self.0.show())
    }
}

/// Floats in `m*kg/s^2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatMKgPerS2(pub Float);

impl Show for FloatMKgPerS2 {
    fn show(&self) -> String {
        format!("{}[m*kg/s^2]", self.0.show())
    }
}

/// Floats in `m*kg*rad/s^2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatMKgRadPerS2(pub Float);

impl Show for FloatMKgRadPerS2 {
    fn show(&self) -> String {
        format!("{}[m*kg*rad/s^2]", self.0.show())
    }
}

/// Floats in `m/s^3`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatMPerS3(pub Float);

impl Show for FloatMPerS3 {
    fn show(&self) -> String {
        format!("{}[m/s^3]", self.0.show())
    }
}

/// Floats in `m/s^2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatMPerS2(pub Float);

impl Show for FloatMPerS2 {
    fn show(&self) -> String {
        format!("{}[m/s^2]", self.0.show())
    }
}

/// Floats in `m/s`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatMPerS(pub Float);

impl Show for FloatMPerS {
    fn show(&self) -> String {
        format!("{}[m/s]", self.0.show())
    }
}

/// Floats in `m^2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatM2(pub Float);

impl Show for FloatM2 {
    fn show(&self) -> String {
        format!("{}[m^2]", self.0.show())
    }
}

/// Floats in `m^2*kg`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatM2Kg(pub Float);

impl Show for FloatM2Kg {
    fn show(&self) -> String {
        format!("{}[m^2*kg]", self.0.show())
    }
}

/// Floats in `m^2*kg/s^2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatM2KgPerS2(pub Float);

impl Show for FloatM2KgPerS2 {
    fn show(&self) -> String {
        format!("{}[m^2*kg/s^2]", self.0.show())
    }
}

/// Floats in `m^2*kg*rad/s^2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatM2KgRadPerS2(pub Float);

impl Show for FloatM2KgRadPerS2 {
    fn show(&self) -> String {
        format!("{}[m^2*kg*rad/s^2]", self.0.show())
    }
}

/// Floats in `kg`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatKg(pub Float);

impl Show for FloatKg {
    fn show(&self) -> String {
        format!("{}[kg]", self.0.show())
    }
}

/// Floats in `kg/s`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatKgPerS(pub Float);

impl Show for FloatKgPerS {
    fn show(&self) -> String {
        format!("{}[kg/s]", self.0.show())
    }
}

/// Floats in `1/s^2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Float1PerS2(pub Float);

impl Show for Float1PerS2 {
    fn show(&self) -> String {
        format!("{}[1/s^2]", self.0.show())
    }
}

/// Floats in `rad/s^2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatRadPerS2(pub Float);

impl Show for FloatRadPerS2 {
    fn show(&self) -> String {
        format!("{}[rad/s^2]", self.0.show())
    }
}

/// Floats in `1/s`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Float1PerS(pub Float);

impl Show for Float1PerS {
    fn show(&self) -> String {
        format!("{}[1/s]", self.0.show())
    }
}

/// Floats in `rad/s`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatRadPerS(pub Float);

impl Show for FloatRadPerS {
    fn show(&self) -> String {
        format!("{}[rad/s]", self.0.show())
    }
}

/// Floats in `s`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatS(pub Float);

impl Show for FloatS {
    fn show(&self) -> String {
        format!("{}[s]", self.0.show())
    }
}

/// Floats in `rad`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatRad(pub Float);

impl Show for FloatRad {
    fn show(&self) -> String {
        format!("{}[rad]", self.0.show())
    }
}
