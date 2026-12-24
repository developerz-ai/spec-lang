//! `src/patterns.ts`: every `re"..."` of the program, as the table that the compiler made of it.

use crate::file::Printed;
use crate::names::string_literal;
use crate::out::Out;
use crate::plan::{PATTERNS, Plan};
use spec_lang_diag::Diag;
use spec_lang_lir::Automaton;

const PATH: &str = "src/patterns.ts";

/// The file; none where the program has no pattern.
pub fn patterns_file(plan: &Plan<'_>) -> Option<Result<Printed, Vec<Diag>>> {
    if plan.lir.patterns.is_empty() {
        return None;
    }
    let mut out = Out::new(plan, PATH, ": its patterns, each as a table that reads a text once.", None);
    let new = out.rt("Pattern");
    for (i, p) in plan.lir.patterns.iter().enumerate() {
        out.file.blank();
        let (text, table) = (string_literal(&p.text), table(&p.automaton));
        out.file.line(format!("export const {} = new {new}({i}, {text}, {table});", name(i)));
    }
    Some(out.finish())
}

/// The classes, the next states and the states a text may end in.
pub fn table(of: &Automaton) -> String {
    let classes = of.classes.iter().map(|(first, last, class)| format!("[{first}, {last}, {class}]"));
    let next = of.next.iter().map(|states| format!("[{}]", join(states.iter())));
    let ends = of.accept.iter().enumerate().filter(|(_, ends)| **ends).map(|(state, _)| state);
    format!("[{}], [{}], [{}]", join(classes), join(next), join(ends))
}

fn join<T: ToString>(items: impl Iterator<Item = T>) -> String {
    items.map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
}

fn name(index: usize) -> String {
    format!("re{index}")
}

impl Out<'_, '_> {
    /// The pattern with this index, from another file.
    pub fn pattern(&mut self, index: i128) -> String {
        self.file.namespace(PATH, PATTERNS);
        format!("{PATTERNS}.{}", name(usize::try_from(index).unwrap_or(usize::MAX)))
    }
}
