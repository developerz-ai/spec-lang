//! Devices: memory that is not the program's (card, Machine altitude).

use super::DeclInfo;
use crate::ids::TypeId;

/// `@mmio(addr) layout Uart(...)`: one device, its registers the fields of a record.
#[derive(Debug)]
pub struct DeviceDecl {
    pub info: DeclInfo,
    pub ty: TypeId,
    pub addr: u64,
    /// By field of `ty`.
    pub registers: Vec<Register>,
}

/// Where a register stands behind the address of its device, in bytes, and who may use it how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Register {
    pub offset: u64,
    pub access: RegisterAccess,
}

/// `@ro`, `@wo`, else both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisterAccess {
    ReadWrite,
    ReadOnly,
    WriteOnly,
}
