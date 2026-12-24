//! [`Offered`] as text and as JSON.

use super::{ASKED, Hard, Offer, Offered, Unseen};
use crate::Loaded;
use crate::pin::written;
use crate::reply::{Diagnostics, Reply};
use spec_lang_engine::watch::Largest;
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

impl Hard {
    /// In the words of a report: `sampled(1300 traces of up to 1000 steps, 640 from lawful worlds)`.
    fn evidence(&self) -> String {
        match self {
            Hard { runs, steps: 0, .. } => format!("sampled({runs})"),
            Hard { runs, steps, lawful, .. } => {
                format!("sampled({runs} traces of up to {steps} steps, {lawful} from lawful worlds)")
            }
        }
    }

    /// What was tried, and that no more is known.
    fn text(&self) -> String {
        let Largest { text, items } = self.largest;
        let of = |n: usize, what: &str, of: &str| (n > 0).then(|| format!("{what} of up to {n} {of}"));
        let found = [of(text, "texts", "characters"), of(items, "lists, sets and maps", "items")];
        let found: Vec<String> = found.into_iter().flatten().collect();
        if found.is_empty() {
            return format!("{}: it held, which is no proof", self.evidence());
        }
        let sizes = found.join(" and ");
        format!("{}, {sizes}: it held there, which is no proof; of larger ones nothing is known", self.evidence())
    }
}

impl Offer {
    /// What the mistake is: a text for a text, or one that is not there.
    fn made(&self) -> String {
        let (was, is) = (one_line(&self.mistake.was), one_line(&self.mistake.is));
        let what = if is.is_empty() { format!("without `{was}`") } else { format!("with `{is}` for `{was}`") };
        format!("{what}: {}", self.mistake.at)
    }

    fn noticed(&self) -> String {
        match &self.mistake.noticed_by {
            Some(check) => format!("{check} notices it too"),
            None => "no check of the program notices it".to_string(),
        }
    }

    /// Offer number `n` of what `again` asks: `spec-lang laws shop`.
    pub fn text(&self, n: usize, again: &str) -> String {
        let mut out = format!("{n}. {}.\n", capital(&self.says));
        out.extend(self.law.lines().map(|l| format!("     {l}\n")));
        out += &format!("   tried    {}\n", self.hard.text());
        out += &format!("   catches  {} of the small mistakes that were tried", self.catches);
        if self.alone > 0 {
            // Not of all of them it is known.
            let at_least = if self.catches > ASKED { "at least " } else { "" };
            out += &format!(", {at_least}{} of them noticed by nothing else", self.alone);
        }
        out += &format!("\n   as       {}; {}\n", self.made(), self.noticed());
        out.extend(self.mistake.run.iter().map(|line| format!("              {line}\n")));
        out += "   Is this meant?\n";
        out += &format!("   yes      {again} --write {n}\n");
        if let Some(no) = &self.no {
            out += &format!("   no       {}", written(no, 14));
        }
        out
    }

    fn json(&self) -> Object {
        let Largest { text, items } = self.hard.largest;
        let largest = Object::new().set("text", text).set("items", items);
        let mistake = Object::new()
            .set("at", &self.mistake.at)
            .set("was", &self.mistake.was)
            .set("is", &self.mistake.is)
            .set("run", &self.mistake.run)
            .set("noticedBy", self.mistake.noticed_by.as_ref());
        Object::new()
            .set("law", self.path())
            .set("says", &self.says)
            .set("text", &self.law)
            .set("evidence", self.hard.evidence())
            .set("largest", largest)
            .set("catches", self.catches)
            .set("alone", self.alone)
            .set("mistake", mistake)
            .set("yes", self.yes.json())
            .set_opt("no", self.no.as_ref().map(crate::edit::Request::json))
    }
}

impl Unseen {
    fn text(&self) -> String {
        let laws = if self.says.len() == 1 { "a guess".to_string() } else { format!("{} guesses", self.says.len()) };
        format!("not offered: {laws} that held, though `{}` {} ({})", self.what, self.how, self.at)
    }

    fn json(&self) -> Object {
        Object::new().set("at", &self.at).set("what", &self.what).set("how", &self.how).set("says", &self.says)
    }
}

impl Offered {
    /// The reply of a call that put `law` into the program.
    pub fn written(&self, loaded: &Loaded<Checked>, law: &str) -> Reply {
        Reply { result: Object::new().set("written", law), ..self.reply(loaded) }
    }

    /// How the offers came about, in one line.
    fn counted(&self) -> String {
        let mut out = format!("{} guesses, {} never false", self.guesses, self.held);
        for (n, what) in [
            (self.said, "say what types or laws say already"),
            (self.idle, "would catch no small mistake"),
            (self.beside, "catch nothing that is not caught above"),
            (self.broke, "were false when they were tried harder"),
        ] {
            if n > 0 {
                out += &format!(", {n} {what}");
            }
        }
        out += &format!(". {} small mistakes tried", self.tried);
        if self.waiting > 0 {
            out += &format!(", {} left for want of steps", self.waiting);
        }
        out
    }

    pub fn text(&self) -> String {
        let offers = (1..).zip(&self.offers).map(|(n, offer)| offer.text(n, "spec-lang laws") + "\n");
        offers.collect::<String>() + &self.summary("")
    }

    /// What comes behind the offers of `project`, as somebody writes it with a space behind it, or nothing.
    pub fn summary(&self, project: &str) -> String {
        let mut out = if self.offers.is_empty() { "nothing to offer. ".to_string() } else { String::new() };
        out += &format!("{}\n", self.counted());
        out.extend(self.unseen.iter().map(|u| format!("{}\n", u.text())));
        if let Some(first) = self.offers.first() {
            out += &format!(
                "a law that is written may be shown for every run: spec-lang prove {project}{}\n",
                first.path()
            );
        }
        out
    }

    pub fn reply(&self, loaded: &Loaded<Checked>) -> Reply {
        let result = Object::new()
            .set("offers", self.offers.iter().map(Offer::json).collect::<Json>())
            .set("guesses", self.guesses)
            .set("held", self.held)
            .set("said", self.said)
            .set("idle", self.idle)
            .set("beside", self.beside)
            .set("broke", self.broke)
            .set("unseen", self.unseen.iter().map(Unseen::json).collect::<Json>())
            .set("tried", self.tried)
            .set("waiting", self.waiting);
        Reply::about(loaded, "laws", true, result, Diagnostics::default())
    }
}
