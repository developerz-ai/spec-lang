//! `spec-lang laws`: what was always true and stands nowhere, as questions to a person.

use crate::args::{Args, SAMPLING};
use crate::render::{self, emit};
use spec_lang_cache::Store;
use spec_lang_ir::quote;
use spec_lang_verbs::ask::in_file;
use spec_lang_verbs::edit::{Refused, propose};
use spec_lang_verbs::laws::{Offer, Offered, laws};
use spec_lang_verbs::test::declarations;
use spec_lang_verbs::{Overlay, Project};

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let json = args.has("--json");
    let config = args.config()?;
    let wanted = args.value("--write").map(|_| args.number("--write", 0usize)).transpose()?;
    if args.value("--why").is_some() && wanted.is_none() {
        return Err("--why goes with --write: it is the reason of the law that is written".into());
    }
    let store = if args.has("--no-cache") { Store::Off } else { Store::of_user() };
    let (root, names) = args.project_and_names()?;
    let (root, file) = crate::questions_cmd::of_a_project(root);
    let read = Project::open(&root).and_then(|p| Ok((p.check(&Overlay::new())?, p)));
    let (loaded, mut project) = match read {
        Ok(read) => read,
        Err(stopped) => return Ok(render::stopped(&stopped, "laws", json)),
    };
    let decls = match &file {
        Some(file) if names.is_empty() => in_file(&project, &loaded, file),
        Some(_) => Err("name a file or declarations, not both".into()),
        None => declarations(&loaded, names),
    };
    let asked = Asked::of(args, names);
    // Somebody who waits reads the first while the others are looked for.
    let is_told = !json && wanted.is_none();
    let heard = |n: usize, offer: &Offer| {
        if is_told {
            emit(&format!("{}\n", offer.text(n, &asked.again)));
        }
    };
    let offered = match decls.and_then(|decls| laws(&project, &loaded, &decls, config, &store, &heard)) {
        Ok(offered) => offered,
        Err(why) => return Ok(render::unanswered(&why, &loaded, "laws", json)),
    };
    match wanted.map(|n| write(&mut project, &offered, n, args.value("--why"))) {
        None if json => render::reply(offered.reply(&loaded)),
        None => emit(&offered.summary(&asked.project)),
        Some(Ok(law)) if json => render::reply(offered.written(&loaded, &law)),
        Some(Ok(law)) => emit(&format!("{law} is written\n")),
        Some(Err(why)) => return Ok(render::unanswered(&why, &loaded, "laws", json)),
    }
    Ok(0)
}

/// How somebody asked, for the command that puts one of the offers in.
struct Asked {
    /// The project with a space behind it, nothing where none is named.
    project: String,
    again: String,
}

impl Asked {
    fn of(args: &Args<'_>, names: &[&str]) -> Asked {
        let named = args.words.len() - names.len();
        let project: String = args.words[..named].iter().map(|word| format!("{word} ")).collect();
        // Which laws are offered, and in which order, hangs on how much is sampled; never on the number of threads.
        let sampled = SAMPLING.iter().filter(|flag| **flag != "--jobs");
        let sampled = sampled.filter_map(|flag| Some(format!(" {flag} {}", args.value(flag)?)));
        let again = format!("spec-lang laws {project}{}", names.join(" ")).trim_end().to_string();
        let again = again + &sampled.collect::<String>();
        Asked { project, again }
    }
}

/// Puts the `n`-th offer into the files, and gives its name.
fn write(project: &mut Project, offered: &Offered, n: usize, why: Option<&str>) -> Result<String, String> {
    let there = offered.offers.len();
    let offer = n.checked_sub(1).and_then(|i| offered.offers.get(i));
    let offer = offer.ok_or_else(|| format!("--write {n}: there are {there} offers"))?;
    let refused = |why: Refused| {
        why.errors.first().map_or_else(|| "the law cannot be written".to_string(), |d| d.message.clone())
    };
    let request = offer.with_reason(why.map(quote).as_deref());
    let made = propose(project, &Overlay::new(), &request).map_err(refused)?;
    project.commit(&made.edits).map_err(|d| d.message)?;
    Ok(offer.path())
}
