//! Counted nouns in the editor's sentences: "1 zone", "3 zones", "1 piece of scenery", "0
//! errors" (never "1 zones" or "error(s)"). The editor's window and its core's messages use the
//! same few functions.

/// "Items", "Classes", "Pieces of scenery": several of a kind (an English plural of a label).
pub fn plural(label: &str) -> String {
    // (A phrase with "of": its first part counts, "pieces of scenery".)
    if let Some((head, tail)) = label.split_once(" of ") {
        return format!("{} of {tail}", plural(head));
    }
    let ends = |e: &str| label.ends_with(e);
    if ends("s") || ends("x") || ends("ch") || ends("sh") {
        format!("{label}es")
    } else if ends("y") && !ends("ay") && !ends("ey") && !ends("oy") && !ends("uy") {
        format!("{}ies", &label[..label.len() - 1])
    } else {
        format!("{label}s")
    }
}

/// A kind's label inside a sentence: "cut-scenes", but "3D models" and "UI skins" (a word with
/// capitals after its first letter, or starting with a digit, keeps them).
pub fn lower(label: &str) -> String {
    label
        .split(' ')
        .map(|w| {
            let mut chars = w.chars();
            let first = chars.next();
            if first.is_some_and(|c| c.is_ascii_digit()) || chars.any(char::is_uppercase) {
                w.to_string()
            } else {
                w.to_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "1 contagion", "3 3D models", "0 errors": how many of a kind, in a sentence (the label in the
/// singular, as a kind is named).
pub fn count_of(n: usize, label: &str) -> String {
    if n == 1 {
        format!("1 {}", lower(label))
    } else {
        format!("{n} {}", lower(&plural(label)))
    }
}

/// [`count_of`] with both forms given, for what the rule doesn't know ("1 character, object or
/// item" / "3 characters, objects and items").
pub fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counted_nouns_agree_with_their_number() {
        assert_eq!(count_of(1, "zone"), "1 zone");
        assert_eq!(count_of(0, "error"), "0 errors");
        assert_eq!(count_of(2, "Place"), "2 places");
        assert_eq!(count_of(1, "piece of scenery"), "1 piece of scenery");
        assert_eq!(count_of(475, "piece of scenery"), "475 pieces of scenery");
        assert_eq!(count_of(3, "3D model"), "3 3D models");
        assert_eq!(count_of(2, "Class"), "2 classes");
        assert_eq!(count_of(2, "match"), "2 matches");
        assert_eq!(count_of(2, "Ability"), "2 abilities");
        assert_eq!(count_of(2, "day"), "2 days");
        assert_eq!(plural("Visual script"), "Visual scripts");
        assert_eq!(counted(1, "character, object or item", "characters, objects and items"), "1 character, object or item");
        assert_eq!(counted(130, "character, object or item", "characters, objects and items"), "130 characters, objects and items");
    }
}
