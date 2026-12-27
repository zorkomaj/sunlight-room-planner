//! Readable labels and catalogue categories from the packs' file names.

/// Words that the pack puts first but English puts last ("bedDouble" -> "Double bed").
pub fn label(name: &str, heads: &[&str], drop_prefix: &[&str], renames: &[(&str, &str)]) -> String {
    if let Some((_, label)) = renames.iter().find(|(n, _)| *n == name) {
        return (*label).into();
    }
    let mut words = split_words(name);
    if words.len() > 1 && drop_prefix.contains(&words[0].as_str()) {
        words.remove(0);
    }
    // Variant letters, numbers and finishes stay at the end.
    let mut suffix = Vec::new();
    while words.len() > 1 {
        let last = &words[words.len() - 1];
        let variant = last.len() == 1 || last.chars().all(|c| c.is_ascii_digit());
        if !(variant || last == "wood" || last == "decorated") {
            break;
        }
        suffix.insert(0, match words.pop().unwrap() {
            w if w.len() == 1 => w.to_uppercase(),
            w if w == "wood" || w == "decorated" => format!("({w})"),
            w => w,
        });
    }
    if words.len() > 1 && heads.contains(&words[0].as_str()) {
        words.rotate_left(1);
    }
    words.extend(suffix);
    let mut text = words.join(" ");
    if let Some(first) = text.get(..1) {
        text = first.to_uppercase() + &text[1..];
    }
    text
}

/// Lowercased words, split at underscores, camelCase humps and digits.
fn split_words(name: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut previous = '_';
    for c in name.chars() {
        if c != '_' {
            let boundary = previous == '_'
                || (c.is_ascii_uppercase() && !previous.is_ascii_digit())
                || (c.is_ascii_digit() != previous.is_ascii_digit());
            if boundary {
                words.push(String::new());
            }
            if let Some(word) = words.last_mut() {
                word.push(c.to_ascii_lowercase());
            }
        }
        previous = c;
    }
    words
}

/// Category by the first rule with a keyword in the name; the order settles overlaps.
pub fn category(name: &str) -> &'static str {
    const RULES: &[(&str, &[&str])] = &[
        ("Kitchen", &["kitchen", "toaster", "hood"]),
        ("Bathroom", &["bathroom", "bathtub", "shower", "toilet", "washer", "washingmachine", "dryer"]),
        ("Storage", &["cabinet", "nightstand"]),
        ("Seating", &["chair", "sofa", "couch", "stool", "bench"]),
        ("Lighting", &["lamp", "light_"]),
        ("Plants", &["plant", "cactus"]),
        ("Tables & desks", &["table", "desk"]),
        ("Storage", &["bookcase", "bookshelf", "shelf", "drawer", "coatrack"]),
        ("Beds", &["bed"]),
        ("Electronics", &["computer", "laptop", "television", "radio", "speaker", "ceilingfan"]),
    ];
    let name = name.to_ascii_lowercase();
    let wanted = RULES
        .iter()
        .find(|(_, keys)| keys.iter().any(|k| name.contains(k)))
        .map_or("Decor", |(category, _)| category);
    // Only names that the app knows are handed out.
    sunroom_catalog::CATEGORIES.iter().find(|c| **c == wanted).copied().unwrap_or("Decor")
}

/// Where an item hangs, judged by its label, or None for things that stand on something.
pub fn mount(label: &str, height: f32) -> Option<&'static str> {
    let label = label.to_ascii_lowercase();
    let has = |key: &str| label.contains(key);
    // The last three hang from a cord or sit on the ceiling, which their names do not say.
    if has("ceiling") || has("chandelier") || has("pendant") || has("cube light") || has("icosahedron light")
        || label == "small light"
    {
        return Some("ceiling");
    }
    // Low shelves hang; tall ones and bookshelves stand.
    let wall_shelf = has("shelf") && !has("bookshelf") && height < 0.8;
    let hung_picture = has("picture frame") && !has("standing");
    let wall = has("wall lamp") || has("mirror") || has("painting") || has("range hood") || has("cabinet upper")
        || label == "towel" || has("towel rail") || label == "toilet paper" || label == "coat rack" || (has("clock") && !has("alarm"));
    (wall || wall_shelf || hung_picture).then_some("wall")
}
