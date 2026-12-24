//! What is wrong with a record that is no value of its layout.

use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::*;

impl Interp<'_> {
    /// `slots` has 2 items, and `nslots` says 3; or the parts come to 60 bytes of 64.
    pub(crate) fn misfit(&self, t: TypeId, v: &Value) -> String {
        let name = &self.prog.ty(t).info.name;
        let none = || format!("the parts of this {name} do not come to what the layout says");
        let (Some(layout), Value::Record(_, vals)) = (self.prog.layout_of(t), v) else { return none() };
        let TypeDef::Record(fields) = &self.prog.ty(t).def else { return none() };
        let called = |i: u32| fields.get(i as usize).map_or("", |f| f.name.as_str());
        let mut all = i128::from(layout.least(self.prog).unwrap_or(0));
        for (i, open) in layout.open(self.prog) {
            let size = match vals.get(i as usize) {
                Some(Value::List(xs)) => xs.len() as i128,
                Some(Value::Bytes(b)) => b.len() as i128,
                _ => return none(),
            };
            all += size;
            if let Open::Counted { count, each } = open {
                all += size * (i128::from(each) - 1);
                match vals.get(count as usize) {
                    Some(Value::Word(_, n)) if *n == size => {}
                    Some(Value::Word(_, n)) => {
                        return format!("`{}` has {size} items, and `{}` says {n}", called(i), called(count));
                    }
                    _ => return none(),
                }
            }
        }
        match layout.size {
            Some(size) => format!("the parts of this {name} come to {all} bytes of {size}"),
            None => none(),
        }
    }
}
