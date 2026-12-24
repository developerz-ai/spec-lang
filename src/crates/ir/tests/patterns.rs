//! Which texts the patterns and the size of a type leave.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_ir::*;

const TYPES: &str = r#"
type Slug = Text where self.matches(re"[a-z0-9-]+");
type Short = Slug where self.matches(re".{2,}") and self != "admin";
type Sized = Text[3..=5] where self.matches(re"(ab)*") or self.matches(re"x+");
type Neither = Slug where not self.matches(re"-.*|.*-");
type Asked = Text where is_name(self);
type Named = Text where self.matches(word);
type Implied = Text where self.matches(re"[ab]*") and (self.matches(re"a.*") implies self.matches(re"a{3}"));
type Never = Slug where self.matches(re"[A-Z]+");
type Plain = Text where self.size > 3 or self.matches(re"a+");
type Rest = Text where self.matches(re"a+") and (self.matches(re"b+") or self.size > 3);
type Again = Text where round(self);
type Strict = Text where checked(self);
type Number = Int where self > 3;

const word: Regex = re"\w+";
fn is_name(t: Text) -> Bool = is_word(t) and not t.matches(re"\d.*");
fn is_word(of: Text) -> Bool = of.matches(word);
fn round(t: Text) -> Bool = round(t) or t.matches(re"a+");
@pre(t != "")
fn checked(t: Text) -> Bool = t.matches(word);
"#;

fn named(p: &Program, name: &str) -> Ty {
    Ty::Named((0..).map(TypeId).zip(&p.types).find(|(_, t)| t.info.name == name).unwrap().0, Vec::new())
}

/// The texts that a type leaves: those of these it takes, the size of its shortest and of its longest; or why there are none.
fn left<'t>(p: &Program, name: &str, some: &[&'t str]) -> Result<(Vec<&'t str>, u64, Option<u64>), &'static str> {
    match p.fitting(&named(p, name)) {
        Some(Patterned::Texts(f)) => Ok((some.iter().copied().filter(|t| f.takes(t)).collect(), f.least, f.most)),
        Some(Patterned::Nothing) => Err("no text"),
        None => Err("no pattern"),
    }
}

#[test]
fn claims_leave_the_texts_that_all_their_patterns_and_sizes_take() {
    let p = load_sources(vec![("m".into(), "m.slg".into(), TYPES.into())]).unwrap_or_else(|f| panic!("{}", f.render()));
    let left = |name, some| left(&p, name, some);
    assert_eq!(left("Slug", &["a", "a-1", "A", ""]), Ok((vec!["a", "a-1"], 1, None)));
    // That it is no `admin` is asked of what is drawn.
    assert_eq!(left("Short", &["a", "ab", "admin"]), Ok((vec!["ab", "admin"], 2, None)));
    assert_eq!(
        left("Sized", &["ab", "abab", "xxx", "xxxxx", "xxxxxx"]),
        Ok((vec!["abab", "xxx", "xxxxx"], 3, Some(5)))
    );
    assert_eq!(left("Neither", &["-", "a", "a-b", "a-"]), Ok((vec!["a", "a-b"], 1, None)));
    assert_eq!(left("Asked", &["a1", "1a", "_", ""]), Ok((vec!["a1", "_"], 1, None)));
    assert_eq!(left("Named", &["a1", "-"]), Ok((vec!["a1"], 1, None)));
    assert_eq!(left("Implied", &["", "ba", "aaa", "aa"]), Ok((vec!["", "ba", "aaa"], 0, None)));
    assert_eq!(left("Never", &[]), Err("no text"));
    // Beside a pattern something else may hold, and a contract may stop the claim.
    for name in ["Plain", "Again", "Strict", "Number"] {
        assert_eq!(left(name, &[]), Err("no pattern"), "{name}");
    }
    assert_eq!(left("Rest", &["a", "aaaa"]), Ok((vec!["a", "aaaa"], 1, None)));
    let taken = |name, text| p.is_taken(&named(&p, name), text);
    assert_eq!(
        [taken("Sized", "ab"), taken("Sized", "abx"), taken("Asked", "1a")],
        [Some(true), Some(false), Some(false)]
    );
    assert_eq!([taken("Never", "a"), taken("Plain", "a")], [Some(false), None]);
}
