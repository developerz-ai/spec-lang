//! What a person is told, in words of the program. The encoder calls an operation by the name that the LIR has for it, and
//! the LIR makes functions of its own; neither name stands anywhere in the program. The ledger keeps the encoder's words,
//! so one of an earlier version stays as it is.

use crate::encode::{CORE_CALLS, FLOW_WRITES, NotSeen};
use spec_lang_ir::FnId;
use spec_lang_lir::node::Via;
use spec_lang_lir::{Info, Lir, Prim};

/// How a program writes the operation: `*` for `int.mul`, `.flat_map` for `list.flat_map`.
pub(crate) fn operation(op: Prim) -> String {
    if let Some(sign) = op.sign() {
        return format!("`{sign}`");
    }
    let (of, name) = op.name().split_once('.').unwrap_or(("", op.name()));
    let says = match (of, name) {
        ("int", name) if name.starts_with("wrap") => "a number cut to its bits",
        ("int", "div_round") => "a quotient that is rounded",
        ("exact" | "float", "of" | "ratio" | "exact") => "a number with a point",
        ("set" | "bytes", "of_list" | "of_int") => "a value made of others",
        ("data", _) => "a part of a call",
        ("atomic", _) => "an atomic place",
        (_, "add" | "concat" | "union") => "`+`",
        (_, "sub" | "difference") => "`-`",
        (_, "mul") => "`*`",
        (_, "div") => "`/`",
        (_, "neg") => "`-`",
        (_, "pow") => "`^`",
        (_, "index") => "`[]`",
        ("" | "int", "not" | "mod" | "band" | "bor" | "bxor" | "shl" | "shr") => return format!("`{name}`"),
        (_, name) => return format!("`.{}`", name.strip_suffix("_by").filter(|_| name != "group_by").unwrap_or(name)),
    };
    says.to_string()
}

/// `what`, as the encoder says it, with each operation as a program writes it.
pub(crate) fn plain(what: &str) -> String {
    match what {
        FLOW_WRITES => return "a write of a state in a program with a `flow`".into(),
        CORE_CALLS => return "what core gives, as chance or a fresh `Id`".into(),
        _ => {}
    }
    let named = |name: &str| Prim::ALL.iter().find(|op| op.name() == name).map(|op| operation(*op));
    let mut out = String::new();
    // Every second part stands between two marks.
    for (n, part) in what.split('`').enumerate() {
        match (n % 2 == 1, named(part)) {
            (true, Some(words)) => out += &words,
            (true, None) => out += &format!("`{part}`"),
            (false, _) => out += part,
        }
    }
    out
}

/// ``what `price` gives``: an instance by the name of the generic one, and what the LIR made by what it made it for.
pub(crate) fn given_by(lir: &Lir, f: FnId) -> String {
    let info = &lir.func(f).info;
    match made_for(lir, info) {
        Some((kind, of)) => format!("what is made for the {kind} `{}`", of.qualified),
        None => format!("what `{}` gives", short_name(lir, info)),
    }
}

/// `shop.price`, of an instance of a generic declaration the name of that.
pub(crate) fn whole_name(info: &Info) -> &str {
    info.qualified.split('[').next().unwrap_or(&info.qualified)
}

/// `price`, `Page.encode`: the same within its module.
pub(crate) fn short_name<'l>(lir: &Lir, info: &'l Info) -> &'l str {
    let whole = whole_name(info);
    let module = lir.modules.iter().find(|m| m.id == info.module);
    module.and_then(|m| whole.strip_prefix(&*m.name)?.strip_prefix('.')).unwrap_or(whole)
}

/// The declaration of the text that the LIR made something for, by its place, and what kind of one it is. `None`: what
/// stands in the text itself, and what is made for the program as a whole.
pub(crate) fn made_for<'l>(lir: &'l Lir, made: &Info) -> Option<(&'static str, &'l Info)> {
    let states = lir.states.iter().map(|s| ("state", &s.info));
    let flows = lir.flows.iter().map(|f| ("flow", &f.info));
    let types = lir.types.iter().map(|t| ("type", &t.info));
    let rules = lir.rules.iter().map(|r| ("rule", &r.info));
    let all = states.chain(flows).chain(types).chain(rules);
    let mut all = all.filter(|(_, i)| i.via == Via::default() && i.span == made.span);
    all.next().filter(|(_, i)| i.qualified != made.qualified)
}

impl NotSeen {
    /// What it is, for a person.
    pub fn says(&self) -> String {
        plain(&self.what)
    }

    /// What somebody can do about a law that it is in the way of.
    pub(crate) fn helps(&self) -> &'static str {
        if self.what == FLOW_WRITES {
            "nobody can prove that today: `spec-lang test` searches it"
        } else {
            "nobody can prove that today as it is written; without that piece it may be looked into"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_operation_is_called_as_a_program_writes_it() {
        for op in Prim::ALL {
            let says = operation(*op);
            assert!(!says.contains(op.name()) || !op.name().contains('.'), "{}: {says}", op.name());
        }
        assert_eq!(plain("`list.flat_map`"), "`.flat_map`");
        assert_eq!(
            plain("nothing is known of `int.mul`, what `price` gives"),
            "nothing is known of `*`, what `price` gives"
        );
        assert_eq!(plain("`list.sum_by` and `list.group_by`"), "`.sum` and `.group_by`");
        assert_eq!(plain("a foreign body, `crc32`"), "a foreign body, `crc32`");
    }
}
