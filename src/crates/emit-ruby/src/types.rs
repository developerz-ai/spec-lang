//! Declared types as Ruby values (`Spec::Type`), and whether a check against one can ever fail.

use crate::code;
use crate::gen_::{Fx, R};
use spec_lang_emit::model::declared;
use spec_lang_ir::num::{Dim, DimAtom};
use spec_lang_ir::{Brand, TypeId, dim_text};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{ClaimId, DTy, LTy, TypeDef};

impl Fx<'_> {
    /// Whether a value of the right `LTy` can be outside `t`: a range or a claim inside. A record or a sum
    /// checks its own fields when it is made, so naming one adds nothing, unless it is a view, which asks for more.
    pub(crate) fn strict(&self, t: &DTy) -> bool {
        self.strict_in(t, &mut Vec::new())
    }

    fn strict_in(&self, t: &DTy, seen: &mut Vec<TypeId>) -> bool {
        match t {
            DTy::Unit
            | DTy::Bool
            | DTy::Int
            | DTy::Text
            | DTy::Time
            | DTy::Decimal { .. }
            | DTy::Exact
            | DTy::Id(_)
            | DTy::Date
            | DTy::Url
            | DTy::Token
            | DTy::Regex
            | DTy::Float
            | DTy::Bytes
            | DTy::Data
            | DTy::Func(..)
            | DTy::Unchecked(_)
            | DTy::Trace(_)
            // Each way that it changes gives a value of its word.
            | DTy::Atomic(_) => false,
            DTy::Range { .. }
            | DTy::Between { .. }
            | DTy::FloatRange { .. }
            | DTy::Len { .. }
            | DTy::Word(_)
            | DTy::Where(..) => true,
            DTy::Option(t) | DTy::List(t) | DTy::Array(t, _) | DTy::Set(t) | DTy::Qty(t, _) => self.strict_in(t, seen),
            DTy::Map(k, v) => self.strict_in(k, seen) || self.strict_in(v, seen),
            DTy::Tuple(ts) => ts.iter().any(|t| self.strict_in(t, seen)),
            DTy::Named(id) => {
                if seen.contains(id) {
                    return false;
                }
                seen.push(*id);
                let decl = self.g.lir.ty(*id);
                let is_view = decl.view_of.is_some();
                match &decl.def {
                    TypeDef::Alias { of } => self.strict_in(of, seen),
                    TypeDef::Record { fields } if is_view => fields.iter().any(|f| self.strict_in(&f.check, seen)),
                    TypeDef::Sum { variants } if is_view => {
                        variants.iter().flat_map(|v| &v.fields).any(|f| self.strict_in(&f.check, seen))
                    }
                    _ => false,
                }
            }
        }
    }

    /// The `Spec::Type` of a declared type.
    pub(crate) fn dty(&mut self, t: &DTy) -> R<String> {
        Ok(match t {
            DTy::Unit => "Spec::Type::UNIT".into(),
            DTy::Bool => "Spec::Type::BOOL".into(),
            DTy::Int => "Spec::Type::INT".into(),
            DTy::Text => "Spec::Type::TEXT".into(),
            DTy::Trace(_) => "Spec::Type::TRACE".into(),
            DTy::Time => "Spec::Type::TIME".into(),
            DTy::Decimal { scale } => format!("Spec::Type.decimal({scale})"),
            DTy::Exact => "Spec::Type::EXACT".into(),
            DTy::Word(w) => format!("Spec::Type.word(\"{}\")", w.name()),
            DTy::Id(of) => self.id(of),
            DTy::Date => "Spec::Type::DATE".into(),
            DTy::Url => "Spec::Type::URL".into(),
            DTy::Token => "Spec::Type::TOKEN".into(),
            DTy::Float => "Spec::Type::FLOAT".into(),
            DTy::Bytes => "Spec::Type::BYTES".into(),
            DTy::Qty(of, unit) => measured(&self.dty(of)?, unit),
            DTy::Between { of, lo, hi, inclusive } => {
                between(&self.dty(of)?, &lo.to_string(), &hi.to_string(), *inclusive)
            }
            DTy::FloatRange { of, lo, hi, inclusive } => {
                between(&self.dty(of)?, &code::float(*lo), &code::float(*hi), *inclusive)
            }
            DTy::Len { of, lo, hi } => format!("Spec::Type.sized({}, {lo}, {hi})", self.dty(of)?),
            DTy::Regex => "Spec::Type::REGEX".into(),
            DTy::Func(..) => "Spec::Type::PLAIN".into(),
            // What the kernel keeps: nobody checks or draws it, but the store of an app has it.
            DTy::Unchecked(of) => match declared(of) {
                Some(d) => self.dty(&d)?,
                None => self.shown_as(of).unwrap_or_else(|| "Spec::Type::PLAIN".into()),
            },
            DTy::Data => UNPRINTED.into(),
            DTy::Named(id) => self.type_ref(*id),
            DTy::Option(t) => format!("Spec::Type.option({})", self.dty(t)?),
            DTy::List(t) => format!("Spec::Type.list({})", self.dty(t)?),
            DTy::Array(t, n) => format!("Spec::Type.array({}, {n})", self.dty(t)?),
            // One thread: an atomic place is what it holds.
            DTy::Atomic(t) => self.dty(t)?,
            DTy::Set(t) => format!("Spec::Type.set({})", self.dty(t)?),
            DTy::Map(k, v) => format!("Spec::Type.map({}, {})", self.dty(k)?, self.dty(v)?),
            DTy::Tuple(ts) => {
                let items = ts.iter().map(|t| self.dty(t)).collect::<R<Vec<_>>>()?;
                format!("Spec::Type.tuple({})", items.join(", "))
            }
            DTy::Range { lo, hi, inclusive: true } => format!("Spec::Type.range({lo}, {hi})"),
            DTy::Range { lo, hi, inclusive: false } => format!("Spec::Type.range({lo}, {hi}, exclusive: true)"),
            DTy::Where(base, claim) => {
                let text = code::string(&self.g.lir.claim(*claim).text);
                let head = format!("Spec::Type.where({}, {text}, -> {{ {} }})", claim.0, self.dty(base)?);
                self.with_claim(&head, *claim)?
            }
        })
    }

    /// The `Spec::Type` that says how a value of `t` is shown, or nothing where there is only one way: a number is an
    /// `Int`, a String a `Text`, and what has fields knows their types.
    pub(crate) fn shown_as(&self, t: &LTy) -> Option<String> {
        let of = |head: &str, t: &LTy| self.shown_as(t).map(|t| format!("Spec::Type.{head}({t})"));
        // Where one part needs its type, each has it.
        let all = |ts: &[&LTy]| {
            let types: Vec<Option<String>> = ts.iter().map(|t| self.shown_as(t)).collect();
            types.iter().any(Option::is_some).then(|| {
                types
                    .into_iter()
                    .map(|t| t.unwrap_or_else(|| "Spec::Type::PLAIN".into()))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
        };
        match t {
            LTy::Time => Some("Spec::Type::TIME".into()),
            LTy::Decimal { scale } => Some(format!("Spec::Type.decimal({scale})")),
            LTy::Word(w) => Some(format!("Spec::Type.word(\"{}\")", w.name())),
            LTy::Id(of) => Some(self.id(of)),
            LTy::Date => Some("Spec::Type::DATE".into()),
            LTy::Url => Some("Spec::Type::URL".into()),
            LTy::Token => Some("Spec::Type::TOKEN".into()),
            LTy::Exact => Some("Spec::Type::EXACT".into()),
            LTy::Float => Some("Spec::Type::FLOAT".into()),
            LTy::Bytes => Some("Spec::Type::BYTES".into()),
            LTy::Qty(of, unit) => {
                Some(measured(&self.shown_as(of).unwrap_or_else(|| "Spec::Type::PLAIN".into()), unit))
            }
            LTy::Option(t) => of("option", t),
            LTy::List(t) | LTy::Array(t, _) => of("list", t),
            LTy::Atomic(t) => self.shown_as(t),
            LTy::Set(t) => of("set", t),
            LTy::Outcome(t) => of("outcome", t),
            LTy::Range(t) => of("interval", t),
            LTy::Map(k, v) => all(&[k, v]).map(|ts| format!("Spec::Type.map({ts})")),
            LTy::Tuple(ts) => all(&ts.iter().collect::<Vec<_>>()).map(|ts| format!("Spec::Type.tuple({ts})")),
            LTy::Unit
            | LTy::Bool
            | LTy::Int
            | LTy::Text
            | LTy::Regex
            | LTy::Data
            | LTy::Named(_)
            | LTy::Func(..)
            | LTy::Event(_)
            | LTy::Reply(_)
            | LTy::Failure
            | LTy::Step(_)
            | LTy::World
            | LTy::Trace(_)
            | LTy::Never => None,
        }
    }

    fn id(&self, of: &Brand) -> String {
        let name = match of {
            Brand::Name(name) => name.as_str(),
            Brand::Type(id) => &self.g.lir.ty(*id).info.name,
            Brand::Param(_) => UNPRINTED,
        };
        format!("Spec::Type.id({})", code::string(name))
    }

    /// `head { |this| ... }`: a call that takes the claim as its block.
    pub(crate) fn with_claim(&mut self, head: &str, claim: ClaimId) -> R<String> {
        let c = self.g.lir.claim(claim);
        self.in_block(|fx| {
            let this = fx.bind_param("self");
            let body = fx.expr(&c.body)?.s;
            Ok(code::block(head, &[this], &[body]).s)
        })
    }

    /// `T.check(value, "what")` when the check can fail, else the value.
    pub(crate) fn checked(&mut self, t: &DTy, value: String, what: &str) -> R<String> {
        if !self.strict(t) {
            return Ok(value);
        }
        Ok(code::call(&format!("{}.check", self.dty_recv(t)?), &[value, code::string(what)]).s)
    }

    /// What a body checks the value it gives against, or nothing when every value conforms.
    pub(crate) fn result_type(&mut self, t: Option<&DTy>) -> R<Option<String>> {
        match t {
            Some(t) if self.strict(t) => Ok(Some(self.dty_recv(t)?)),
            _ => Ok(None),
        }
    }

    fn dty_recv(&mut self, t: &DTy) -> R<String> {
        let d = self.dty(t)?;
        Ok(if d.contains('\n') || d.contains(" do") || d.contains(" {") { format!("({d})") } else { d })
    }

    /// The value a state without an initial value starts with.
    pub(crate) fn empty_of(t: &LTy) -> Option<&'static str> {
        match t {
            LTy::Map(..) => Some("Spec::Maps::EMPTY"),
            LTy::Set(_) => Some("Spec::Sets::EMPTY"),
            LTy::List(_) => Some("[]"),
            LTy::Option(_) => Some("Spec::NONE"),
            _ => None,
        }
    }
}

fn between(of: &str, lo: &str, hi: &str, inclusive: bool) -> String {
    let end = if inclusive { "" } else { ", exclusive: true" };
    format!("Spec::Type.between({of}, {lo}, {hi}{end})")
}

/// A number with a unit: one currency is money.
fn measured(of: &str, unit: &Dim) -> String {
    let head = match unit.powers().collect::<Vec<_>>().as_slice() {
        [(DimAtom::Cur(_), 1)] => "money",
        _ => "measured",
    };
    format!("Spec::Type.{head}({of}, \"{}\")", dim_text(unit))
}
