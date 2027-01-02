//! `buy ana`: a call as a shell has it, as one of a program.

use spec_lang_engine::Value;
use spec_lang_engine::display::show;
use spec_lang_ir::{DeclRef, ModuleId, Param, Program, RuleId, Trigger, Ty, TypeDef, TypeId, UseItem, Variant};

/// `buy ana` as a call, and the module it is read in. An app is asked as its user does: by the command.
pub(super) fn call(p: &Program, d: DeclRef, words: &[&str]) -> Result<(String, ModuleId), String> {
    let Some(app) = p.apps.iter().find(|a| matches!(d, DeclRef::App(_)) && a.info.name_span == p.info(d).name_span)
    else {
        return written(p, d, words);
    };
    let command = |r: &RuleId| {
        let words = p
            .rule(*r)
            .triggers
            .iter()
            .filter_map(|t| if let Trigger::Word { word, .. } = t { Some(word) } else { None });
        words.filter_map(|w| w.text("command")).map(|name| (name.to_string(), DeclRef::Rule(*r))).next()
    };
    let commands: Vec<(String, DeclRef)> = app.rules.iter().filter_map(command).collect();
    let names = commands.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(", ");
    let name = &app.info.name;
    let (command, words) = words.split_first().ok_or_else(|| format!("which command of {name}? {names}"))?;
    let found = commands.iter().find(|(name, _)| name == command);
    let (_, rule) = found.ok_or_else(|| format!("{name} has no command `{command}`: {names}"))?;
    written(p, *rule, words)
}

fn written(p: &Program, d: DeclRef, words: &[&str]) -> Result<(String, ModuleId), String> {
    let info = p.info(d);
    let params: &[Param] = match d {
        DeclRef::Rule(r) => &p.rule(r).params,
        DeclRef::Fn(f) => &p.func(f).params,
        DeclRef::State(_) | DeclRef::Const(_) if words.is_empty() => return Ok((info.name.clone(), info.module)),
        _ => return Err(format!("`{}` is a {}: a rule, a fn, a state or a const is run", info.name, p.kind_of(d))),
    };
    let takes = || {
        let one =
            |x: &Param| format!("{}: {}", x.name, p.snippet(x.span).split_once(':').map_or("", |(_, t)| t.trim()));
        format!("`{}` takes {}", info.name, params.iter().map(one).collect::<Vec<_>>().join(", "))
    };
    let needed = params.iter().filter(|x| x.default.is_none()).count();
    if words.len() < needed || words.len() > params.len() {
        return Err(if params.is_empty() { format!("`{}` takes nothing", info.name) } else { takes() });
    }
    let args = params.iter().zip(words).enumerate().map(|(i, (x, word))| {
        let value = value(p, &x.ty, word, info.module)?;
        Ok(if i == 0 { value } else { format!("{}: {value}", x.name) })
    });
    Ok((format!("{}({})", info.name, args.collect::<Result<Vec<_>, String>>()?.join(", ")), info.module))
}

/// A word of a shell as a value of type `ty`: a text gets its quotes, a variant its capital. Any other is left as it is
/// written in a program.
fn value(p: &Program, ty: &Ty, word: &str, from: ModuleId) -> Result<String, String> {
    match ty {
        Ty::Len(of, ..) | Ty::Where(of, _) => value(p, of, word, from),
        Ty::Text if !word.starts_with('"') => Ok(show(p, &Value::Text(word.into()))),
        Ty::Option(of) if word != "none" && !word.starts_with("Some(") => {
            Ok(format!("Some({})", value(p, of, word, from)?))
        }
        Ty::Named(t, _) => match &p.ty(*t).def {
            TypeDef::Alias(of) => value(p, of, word, from),
            TypeDef::Sum(variants) => variant(p, *t, variants, word, from),
            _ => Ok(word.to_string()),
        },
        _ => Ok(word.to_string()),
    }
}

/// As a printed app reads it: the name, or the name in small letters where no other variant is the same but for its
/// capitals. `ana` is `cards.Ana` in a module that has the type by `use cards;`.
fn variant(p: &Program, t: TypeId, all: &[Variant], word: &str, from: ModuleId) -> Result<String, String> {
    let info = &p.ty(t).info;
    let plain = || all.iter().filter(|v| v.fields.is_empty());
    let mut alike = plain().filter(|v| v.name.to_lowercase() == word);
    let only = alike.next().filter(|_| alike.next().is_none());
    let Some(meant) = plain().find(|v| v.name == word).or(only) else {
        let names: Vec<&str> = plain().map(|v| v.name.as_str()).collect();
        return if names.len() == all.len() && word.chars().all(char::is_alphanumeric) {
            Err(format!("`{word}` is no {}: one of {}", info.name, names.join(", ")))
        } else {
            Ok(word.to_string())
        };
    };
    let alias = p.module(from).uses.iter().find_map(|u| match u {
        UseItem::Module { alias, module, .. } if *module == info.module && info.module != from => Some(alias),
        _ => None,
    });
    Ok(alias.map_or(meant.name.clone(), |alias| format!("{alias}.{}", meant.name)))
}

/// What one line has as words; `"buy milk"` is one, without its quotes.
pub(super) fn split(line: &str) -> Vec<String> {
    let (mut words, mut word, mut quoted) = (Vec::new(), None::<String>, false);
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            c if c.is_whitespace() && !quoted => words.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn quotes_hold_a_word_together() {
        assert_eq!(split("add \"buy  milk\" 2 \"\""), ["add", "buy  milk", "2", ""]);
        assert!(split("  ").is_empty());
    }
}
