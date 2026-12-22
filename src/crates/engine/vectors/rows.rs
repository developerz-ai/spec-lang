//! Rows of the files here as one program: what `numbers.rs` in `engine/tests` and in `lir/tests` ask their evaluator.

use spec_lang_ir::load_sources;
use spec_lang_types::Checked;
use std::collections::BTreeMap;

/// A row: an expression, the type its place has when it has one, its value.
struct Row<'v> {
    e: &'v str,
    place: &'v str,
    want: &'v str,
}

/// All rows, each a constant on a line of its own after the lines `consts`, and the code each refused one is refused
/// with, by the front end or by its type. A refused one is left out of the next attempt.
fn program(consts: &[&str], rows: &[Row]) -> (Checked, BTreeMap<usize, String>) {
    let mut refused: BTreeMap<usize, String> = BTreeMap::new();
    loop {
        let line = |(i, r): (usize, &Row)| match (refused.contains_key(&i), r.place) {
            (true, _) => String::new(),
            (false, "") => format!("const x{i} = {};", r.e),
            (false, place) => format!("const x{i}: {place} = {};", r.e),
        };
        let lines: Vec<String> =
            consts.iter().map(|c| (*c).to_string()).chain(rows.iter().enumerate().map(line)).collect();
        let src = lines.join("\n");
        let errors = match load_sources(vec![("m".into(), "m.slg".into(), src.clone())]) {
            Ok(p) => match Checked::typed(p) {
                Ok(p) => return (p, refused),
                Err(errors) => errors,
            },
            Err(f) => f.errors,
        };
        for d in errors {
            let at = src[..d.span.unwrap().lo as usize].matches('\n').count();
            let row = at.checked_sub(consts.len()).unwrap_or_else(|| panic!("{}: {}", consts[at], d.message));
            refused.entry(row).or_insert(d.code.to_string());
        }
    }
}

/// Holds an evaluator to `count` rows: of a program and the numbers of its constants it gives the text of each, or what
/// it ends with. A line `const ..` is declared beside the rows.
pub fn agree(vectors: &str, count: usize, evaluate: impl FnOnce(&Checked, &[usize]) -> Vec<String>) {
    let (consts, rows): (Vec<&str>, Vec<&str>) = vectors.lines().partition(|l| l.starts_with("const "));
    let rows: Vec<Row> = rows
        .iter()
        .map(|l| {
            let [e, place, want] = l.split('\t').collect::<Vec<_>>().try_into().unwrap();
            Row { e, place, want }
        })
        .collect();
    assert_eq!(rows.len(), count);
    let (program, mut got) = program(&consts, &rows);
    let there: Vec<usize> = (0..rows.len()).filter(|i| !got.contains_key(i)).collect();
    let consts: Vec<usize> = there
        .iter()
        .map(|i| program.prog.consts.iter().position(|c| c.info.name == format!("x{i}")).unwrap())
        .collect();
    got.extend(there.into_iter().zip(evaluate(&program, &consts)));
    let wrong: Vec<String> = rows
        .iter()
        .enumerate()
        .filter(|(i, r)| got.get(i).is_none_or(|got| got != r.want))
        .map(|(i, r)| format!("{} {}: {:?}, not {}", r.e, r.place, got.get(&i), r.want))
        .collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
