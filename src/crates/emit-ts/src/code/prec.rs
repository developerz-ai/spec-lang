//! How tightly each form of the JavaScript grammar binds, as far as the printer uses them: loosest first.

pub const ARROW: u8 = 2;
/// `x as T`, whose operand is any expression and which every operator needs in parentheses.
pub const AS: u8 = 3;
pub const COND: u8 = 4;
pub const OR: u8 = 5;
pub const AND: u8 = 6;
pub const EQ: u8 = 8;
pub const REL: u8 = 9;
pub const SHIFT: u8 = 10;
pub const SUM: u8 = 11;
pub const PRODUCT: u8 = 12;
/// As tight as a product, and in parentheses beside one: `(a / b) * c`, as the formatter wants it.
pub const QUOTIENT: u8 = 13;
pub const UNARY: u8 = 14;
pub const CALL: u8 = 17;
