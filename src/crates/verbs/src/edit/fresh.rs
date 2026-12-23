//! Whether what the author went by still stands.

use super::refused::{Current, Refused, error};
use super::request::Request;
use super::tree::{Found, Tree};
use crate::{Overlay, Project};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ident::{Prefix, Space};
use spec_lang_syntax::SourceMap;

/// Nothing the author went by has changed since.
pub(super) fn fresh(project: &Project, unwritten: &Overlay, tree: &Tree, request: &Request) -> Result<(), Refused> {
    let bases = request.edits.iter().filter_map(|e| Some((e.target.as_str(), e.base.as_deref()?)));
    let read: Vec<(&str, &str)> =
        bases.chain(request.reads.iter().map(|(name, h)| (name.as_str(), h.as_str()))).collect();
    let (mut errors, mut current) = (Vec::new(), Vec::new());
    // Only a program whose names mean something has hashes of what its declarations say.
    let needs_program = read.iter().any(|(_, h)| h.parse::<Prefix>().is_ok_and(|p| p.space != Space::Written));
    let loaded = if needs_program { project.load(unwritten).ok() } else { None };
    for (name, had) in read {
        let prefix: Prefix = match had.parse() {
            Ok(prefix) => prefix,
            Err(e) => {
                errors.push(error(name, e.to_string()));
                continue;
            }
        };
        let at = match tree.find(name) {
            Ok(Found::Decl(at)) => at,
            Ok(Found::Module(_)) => {
                errors.push(error(name, format!("`{name}` is a module: a handle is of a declaration")));
                continue;
            }
            Err(others) => {
                errors.push(tree.unknown(name, &others));
                continue;
            }
        };
        let Some(now) = Current::of(tree, &at) else { continue };
        let handles = match prefix.space {
            Space::Written => vec![now.handle],
            _ => match loaded.as_ref().map(|l| l.index().by_name(&now.decl)) {
                Some(Some(entry)) => vec![entry.handle(), entry.iface_handle()],
                _ => {
                    let why = format!(
                        "the program has errors, so whether `{had}` still holds is not known: read it again and use its handle `{}`",
                        now.handle
                    );
                    errors.push(error(&now.decl, why));
                    current.push(now);
                    continue;
                }
            },
        };
        if prefix.find(handles.iter().map(|h| (*h, ()))).is_err() {
            let why = format!("`{}` changed since it was read as `{had}`", now.decl);
            errors.push(Diag::new(Severity::Error, "E-STALE", why).with_decl(now.decl.clone()));
            current.push(now);
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(Refused { current, ..Refused::new(errors, SourceMap::new()) }) }
}
