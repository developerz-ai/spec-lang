//! Whether a value is what a schema of `tools.json` says, for the words of JSON Schema that file uses.

use spec_lang_wire::{Json, Object};

/// The error says where, `edits[0].op`, and what belongs there.
pub(crate) fn holds(value: &Json, schema: &Json, at: &str) -> Result<(), String> {
    let place = if at.is_empty() { "the arguments" } else { at };
    let options: Vec<&str> = list(schema, "enum").iter().filter_map(Json::as_str).collect();
    if !options.is_empty() && !value.as_str().is_some_and(|v| options.contains(&v)) {
        return Err(format!("`{place}` is one of {}", options.join(", ")));
    }
    let kind = schema.get("type").and_then(Json::as_str).unwrap_or("string");
    let (is_it, a) = match kind {
        "object" => (value.as_obj().is_some(), "an object"),
        "array" => (value.as_arr().is_some(), "a list"),
        "integer" => (value.as_int().is_some(), "a whole number"),
        "boolean" => (value.as_bool().is_some(), "true or false"),
        _ => (value.as_str().is_some(), "a text"),
    };
    if !is_it {
        return Err(format!("`{place}` is {a}"));
    }
    if let (Some(n), Some(least)) = (value.as_int(), schema.get("minimum").and_then(Json::as_int))
        && n < least
    {
        return Err(format!("`{place}` is {least} or more"));
    }
    if let Some(items) = schema.get("items") {
        let all = value.as_arr().unwrap_or_default().iter().enumerate();
        return all.into_iter().try_for_each(|(i, item)| holds(item, items, &format!("{at}[{i}]")));
    }
    value.as_obj().map_or(Ok(()), |members| object(members, schema, at))
}

fn object(members: &Object, schema: &Json, at: &str) -> Result<(), String> {
    let inside = |key: &str| if at.is_empty() { key.to_string() } else { format!("{at}.{key}") };
    let missing = list(schema, "required").iter().filter_map(Json::as_str).find(|key| members.get(key).is_none());
    if let Some(key) = missing {
        return Err(format!("`{}` is missing", inside(key)));
    }
    let known = schema.get("properties").and_then(Json::as_obj);
    // `false`, or what every other member is.
    let others = schema.get("additionalProperties").filter(|o| o.as_obj().is_some());
    for (key, value) in members.iter() {
        match known.and_then(|known| known.get(key)).or(others) {
            Some(schema) => holds(value, schema, &inside(key))?,
            None => {
                let names: Vec<&str> = known.into_iter().flat_map(Object::iter).map(|(name, _)| name).collect();
                return Err(format!("there is no `{}`: it takes {}", inside(key), names.join(", ")));
            }
        }
    }
    Ok(())
}

fn list<'a>(schema: &'a Json, key: &str) -> &'a [Json] {
    schema.get(key).and_then(Json::as_arr).unwrap_or_default()
}
