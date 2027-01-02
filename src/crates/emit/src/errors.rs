//! What whoever asks from outside is told: the errors with the data that `fail` gives them, the sentence that is made of
//! it and the status that the kind they are declared by has worked out, `Taken.status`, and the schemas of it all.

use crate::model::{Answers, Asked, Builder, Callable, ErrorAnswer, FieldShape, Sentence};
use crate::schema::Schemas;
use spec_lang_diag::Diag;
use spec_lang_ir::{ConstId, TypeId};
use spec_lang_lir::eval::Machine;
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::facts::{Callee, Facts};
use spec_lang_lir::manifest::Named;
use spec_lang_lir::{Lir, TypeDef};
use std::collections::{BTreeMap, BTreeSet};

/// The part of a kind that an answer reads.
const STATUS: &str = "status";

pub(crate) fn answers(
    b: &mut Builder<'_>,
    raised: &Raised<'_>,
    called: Vec<&Callable>,
    refused: &mut Vec<Diag>,
) -> Answers {
    let mut schemas = Schemas::new(b.lir);
    let names: BTreeSet<&String> = called.iter().flat_map(|c| &c.fails).collect();
    let mut errors = Vec::new();
    for name in names {
        let Some(types) = raised.get(name.as_str()) else { continue };
        match said(b, &mut schemas, name, types) {
            Ok(error) => errors.extend(error),
            Err(d) => refused.push(d),
        }
    }
    let mut asked = |c: &Callable| {
        let params = c.params.iter().map(|p| schemas.of(&b.types[p.ty].declared).to_string()).collect();
        let result = schemas.of(&b.types[c.result].declared).to_string();
        (c.info.qualified.clone(), Asked { fails: c.fails.clone(), params, result })
    };
    let calls = called.into_iter().map(&mut asked).collect();
    Answers { errors, calls, schemas: schemas.all().to_string() }
}

/// The sentences of the errors that a call can end with.
pub(crate) fn sentences(
    lir: &Lir,
    raised: &Raised<'_>,
    called: &[&Callable],
    refused: &mut Vec<Diag>,
) -> BTreeMap<String, Sentence> {
    let names: BTreeSet<&String> = called.iter().flat_map(|c| &c.fails).collect();
    let mut out = BTreeMap::new();
    for name in names {
        let Some(types) = raised.get(name.as_str()) else { continue };
        let Some((of, told)) = types.iter().find_map(|t| Some((*t, lir.ty(*t).sentence?))) else { continue };
        if let Err(d) = one_of(lir, types) {
            refused.push(d);
        }
        if let TypeDef::Record { fields } = &lir.ty(of).def {
            let data = fields.iter().map(|f| f.ty.clone()).collect();
            out.insert(name.clone(), Sentence { told, data });
        }
    }
    out
}

/// The type of an error by its name, where the name is of one alone: a failure says no more than that.
fn one_of(lir: &Lir, types: &BTreeSet<TypeId>) -> Result<Option<TypeId>, Diag> {
    let mut of = types.iter().copied();
    let (Some(ty), Some(other)) = (of.next(), of.next()) else { return Ok(types.first().copied()) };
    let (info, other) = (&lir.ty(ty).info, &lir.ty(other).info.qualified);
    let what = format!("an error with the name of `{other}`, in an app that answers with both");
    Err(Diag::unsupported(info.span, what).with_decl(&info.qualified))
}

/// The error, when it says more than its name.
fn said(
    b: &mut Builder<'_>,
    schemas: &mut Schemas<'_>,
    name: &str,
    types: &BTreeSet<TypeId>,
) -> Result<Option<ErrorAnswer>, Diag> {
    let Some(ty) = one_of(b.lir, types)?.map(|t| b.lir.ty(t)) else { return Ok(None) };
    let refuse = |what: String| Err(Diag::unsupported(ty.info.span, what).with_decl(&ty.info.qualified));
    let TypeDef::Record { fields } = &ty.def else { return Ok(None) };
    let field = |f: &spec_lang_lir::Field| Some(FieldShape { name: f.name.clone(), ty: b.ty(&f.check)? });
    let Some(data) = fields.iter().map(field).collect::<Option<Vec<_>>>() else {
        return refuse(format!("an error that an app answers with, whose data is not plain: `{name}`"));
    };
    let status = status(b.lir, &ty.info.qualified);
    let schema = schemas.fields(fields.iter().map(|f| (f.name.as_str(), &f.check))).to_string();
    let says = ty.sentence.is_some();
    let is_more = says || status.is_some() || !data.is_empty();
    Ok(is_more.then(|| ErrorAnswer { name: name.to_string(), status, data, schema, says }))
}

/// The types that a failure of each name is raised with.
pub(crate) type Raised<'a> = BTreeMap<&'a str, BTreeSet<TypeId>>;

/// What the calls can end with. An error of the same name that is handled on the way, or that only the rest of the program
/// raises, is never seen there.
pub(crate) fn raised<'a>(facts: &'a Facts, called: &[&Callable]) -> Raised<'a> {
    let of = |c: &&Callable| match c.decl {
        Named::Rule(r) => Some(Callee::Rule(r)),
        Named::Fn(f) => Some(Callee::Fn(f)),
        Named::Type(_) | Named::Const(_) | Named::State(_) | Named::Event(_) | Named::Flow(_) => None,
    };
    let mut out = Raised::new();
    for (name, ty) in called.iter().filter_map(of).flat_map(|c| &facts.callee(c).raises) {
        out.entry(name).or_default().insert(*ty);
    }
    out
}

/// What the constant `Taken.status` is.
fn status(lir: &Lir, error: &str) -> Option<i128> {
    let whole = format!("{error}.{STATUS}");
    let (id, _) = (0..).map(ConstId).zip(&lir.consts).find(|(_, c)| c.info.qualified == whole)?;
    match Machine::nowhere(lir).constant(id) {
        Ok(Value::Int(n)) => Some(n),
        _ => None,
    }
}
