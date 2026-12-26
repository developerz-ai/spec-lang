//! `Trace[lines]` of a state: every rule that writes it (`docs/decisions/014-a-trace-of-a-state.md`). Which these are is
//! known when every body is read, and nothing that reads a finished program meets such a set. Beside a mistake the rules
//! are those that are known, and the set keeps its states: one more rule may write them.

use super::Lowerer;
use super::cx::R;
use crate::error::IrError;
use crate::ids::*;
use crate::laws;
use crate::program::*;
use crate::ty::{TraceSet, Ty};

fn traces(params: &[Param]) -> impl Iterator<Item = (&Param, &TraceSet)> {
    params.iter().filter_map(|x| if let Ty::Trace(set) = &x.ty { Some((x, set)) } else { None })
}

impl Lowerer {
    /// Give each trace that names a state the rules that write it. Then two traces of one law can be compared. `is_right`:
    /// no body is wrong, so these are all.
    pub(super) fn find_writers(&mut self, is_right: bool) {
        let mut wrong = Vec::new();
        let params = self.prog.laws.iter().map(|l| &l.params).chain(self.prog.fns.iter().map(|f| &f.params));
        let asked = params.flat_map(|x| traces(x)).flat_map(|(_, set)| &set.writers).copied().collect();
        let writers = laws::traced_writers(&self.prog, &asked);
        let laws = self.prog.laws.iter_mut().map(|l| (&l.info, &mut l.params));
        let fns = self.prog.fns.iter_mut().map(|f| (&f.info, &mut f.params));
        for (info, x) in laws.chain(fns).flat_map(|(info, params)| params.iter_mut().map(move |x| (info, x))) {
            let Ty::Trace(set) = &mut x.ty else { continue };
            let states = if is_right { std::mem::take(&mut set.writers) } else { set.writers.clone() };
            for s in states {
                let found = writers.get(&s).map_or(&[][..], Vec::as_slice);
                if found.is_empty() {
                    let what = format!(
                        "no rule that is called from outside writes `{}`, so this trace has no step",
                        self.prog.states[s.index()].info.name
                    );
                    wrong.push((info.clone(), IrError::error("E-VACUOUS", x.span, what)));
                }
                let new: Vec<RuleId> = found.iter().copied().filter(|r| !set.rules.contains(r)).collect();
                set.rules.extend(new);
            }
        }
        if !is_right {
            return;
        }
        for l in &self.prog.laws {
            if let [a, b] = traces(&l.params).collect::<Vec<_>>()[..]
                && let Err(e) = self.same_rules(l.info.module, a, b)
            {
                wrong.push((l.info.clone(), e));
            }
        }
        for (info, e) in wrong {
            let name = self.prog.qualified(&info);
            self.err(e.in_decl(&name));
        }
    }

    /// A law over two traces compares two runs of one thing: both name the same rules, in any order.
    pub(super) fn same_rules(
        &self,
        m: ModuleId,
        (a, first): (&Param, &TraceSet),
        (b, second): (&Param, &TraceSet),
    ) -> R<()> {
        let lone = |set: &TraceSet, other: &TraceSet| set.rules.iter().copied().find(|r| !other.rules.contains(r));
        let (has, lacks, rule) = match (lone(first, second), lone(second, first)) {
            (Some(rule), _) => (a, b, rule),
            (None, Some(rule)) => (b, a, rule),
            (None, None) => return Ok(()),
        };
        let rule = self
            .prog
            .name_in(m, DeclRef::Rule(rule))
            .unwrap_or_else(|| self.prog.qualified(&self.prog.rule(rule).info));
        let what = format!("`{}` traces `{rule}` and `{}` does not", has.name, lacks.name);
        // The first as the second would say it.
        let (written, wanted) =
            (self.prog.snippet(b.span), self.prog.snippet(a.span).trim_start_matches(a.name.as_str()));
        Err(IrError::error("E-TYPE-MISMATCH", b.span, what)
            .with_expected(format!("{}{wanted}", b.name), written)
            .with_note("a law over two traces compares two runs of the same rules"))
    }
}
