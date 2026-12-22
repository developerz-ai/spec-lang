//! A [`Story`] as text, as Markdown with its diagram, and as JSON.

use super::{Line, Story, Word};
use crate::Loaded;
use crate::reply::{Diagnostics, Reply};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};

impl Story {
    /// The word of each line, `and` where it goes on as the one before it, and whether it is the last that was still
    /// told when the check went wrong.
    fn worded(&self) -> Vec<(&'static str, &Line, bool)> {
        let broke = self.lines.iter().rposition(|line| line.step.is_some() && line.step == self.broke_at);
        let mut last: Vec<Option<Word>> = Vec::new();
        let mut out = Vec::new();
        for (i, line) in self.lines.iter().enumerate() {
            last.resize(line.depth + 1, None);
            let again = last[line.depth] == Some(line.word) && !matches!(line.word, Word::Each | Word::If);
            last[line.depth] = Some(line.word);
            out.push((if again { "and" } else { line.word.as_str() }, line, broke == Some(i)));
        }
        out
    }

    pub fn text(&self) -> String {
        let mut out = format!("{}  ({} {})\n", capital(&self.title), self.kind, self.check);
        out.extend(self.whys.iter().map(|(name, why)| format!("  {name}: \"{why}\"\n")));
        out.extend(self.claims.iter().map(|claim| format!("  {claim}\n")));
        for (word, line, broke) in self.worded() {
            let wrong = if broke { "    <- here" } else { "" };
            out += &format!("  {:indent$}{:<8} {}{wrong}\n", "", capital(word), line.text, indent = 4 * line.depth);
        }
        out + &format!("  {}\n", self.ends)
    }

    /// For a page: the lines, then who calls what as a diagram.
    pub fn markdown(&self) -> String {
        let mut out = format!("### {}\n\n", capital(&self.title));
        out.extend(self.whys.iter().map(|(name, why)| format!("> `{name}`: \"{why}\"\n\n")));
        if !self.claims.is_empty() {
            out += &format!("{}.\n\n", capital(&self.claims.join("; ")));
        }
        for (word, line, broke) in self.worded() {
            let wrong = if broke { " ← **here**" } else { "" };
            out += &format!("{:indent$}- **{}** {}{wrong}\n", "", capital(word), line.text, indent = 2 * line.depth);
        }
        let gap = if self.lines.is_empty() { "" } else { "\n" };
        out += &format!("{gap}{}\n", self.ends);
        if let Some(diagram) = &self.diagram {
            out += &format!("\n```mermaid\n{diagram}```\n");
        }
        out + &format!("\n<sub>{} `{}`</sub>\n", self.kind, self.check)
    }

    pub fn json(&self) -> Object {
        let line = |(word, line, broke): (&str, &Line, bool)| {
            let broke = broke.then_some(true);
            Object::new().set("word", word).set("text", &line.text).set("depth", line.depth).set_opt("broke", broke)
        };
        let why = |(name, why): &(String, String)| Object::new().set("of", name).set("why", why);
        Object::new()
            .set("check", &self.check)
            .set("kind", self.kind)
            .set("title", &self.title)
            .set("whys", self.whys.iter().map(why).collect::<Json>())
            .set("claims", &self.claims)
            .set("lines", self.worded().into_iter().map(line).collect::<Json>())
            .set("status", self.status.as_str().to_lowercase())
            .set("ends", &self.ends)
            .set_opt("diagram", self.diagram.as_ref())
    }
}

/// The answer to `story`: a check that does not hold has a story too, so it is no failure of the verb.
pub fn reply(loaded: &Loaded<Checked>, stories: &[Story]) -> Reply {
    let result = Object::new().set("stories", stories.iter().map(Story::json).collect::<Json>());
    Reply::about(loaded, "story", true, result, Diagnostics::default())
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}
