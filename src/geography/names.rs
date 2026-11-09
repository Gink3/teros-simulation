//! Stable persisted names derived from setting identities.
use serde_json::Value;

const FIRST: &[&str] = &[
    "Ada", "Alden", "Anwen", "Bram", "Cora", "Dara", "Edric", "Elin", "Fen", "Gareth", "Hana",
    "Idris", "Iona", "Jory", "Kael", "Lena", "Mara", "Neri", "Orin", "Petra", "Quinn", "Rhea",
    "Rowan", "Sela", "Tamsin", "Tobin", "Una", "Vera", "Wren", "Yara", "Zev", "Edda",
];
const FAMILY_ROOT: &[&str] = &[
    "Ash", "Barrow", "Briar", "Brook", "Cedar", "Clay", "Crow", "Elm", "Fern", "Flint", "Fox",
    "Grey", "Hart", "Hazel", "Hollow", "Iron", "Juniper", "Lark", "Moss", "Oak", "Pine", "Reed",
    "Rook", "Rowan", "Sedge", "Stone", "Thorn", "Vale", "Willow", "Winter", "Wolf", "Yew",
];
const FAMILY_END: &[&str] = &[
    "ley", "ford", "wood", "well", "wick", "field", "hill", "mere", "ward", "brook", "dale",
    "croft", "borne", "worth", "ridge", "shaw",
];

pub fn roll(seed: i64, identity: &str, salt: &str, count: usize) -> usize {
    super::roll(seed, identity, salt, count)
}

pub fn character(seed: i64, identity: &str) -> String {
    format!(
        "{} {}{}",
        FIRST[roll(seed, identity, "given", FIRST.len())],
        FAMILY_ROOT[roll(seed, identity, "family", FAMILY_ROOT.len())],
        FAMILY_END[roll(seed, identity, "ending", FAMILY_END.len())]
    )
}

pub fn theme(site: &Value) -> &'static str {
    let has = |name: &str| {
        site.get("biomes")
            .and_then(Value::as_array)
            .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(name)))
    };
    if has("mountains") || has("hills") {
        "highland"
    } else if has("desert") {
        "desert"
    } else if has("tundra") || has("ice") {
        "tundra"
    } else if ["dense_woods", "woodland", "rainforest"]
        .iter()
        .any(|b| has(b))
    {
        "forest"
    } else if has("wetland") || has("riverbank") {
        "river"
    } else {
        "farming"
    }
}

pub fn settlement(seed: i64, identity: &str, livelihood: &str) -> String {
    let (roots, ends): (&[&str], &[&str]) = match livelihood {
        "forest" => (
            &["Alder", "Hazel", "Moss", "Pine", "Rowan", "Willow"],
            &["grove", "wood", "hollow", "glade"],
        ),
        "farming" => (
            &["Barley", "Golden", "Clover", "Rye", "Amber", "Wheat"],
            &["field", "meadow", "croft", "stead"],
        ),
        "highland" => (
            &["High", "Grey", "Cloud", "Eagle", "Wind", "Stone"],
            &["ridge", "crag", "peak", "watch"],
        ),
        "desert" => (
            &["Amber", "Saffron", "Sun", "Ochre", "Red", "Dune"],
            &["well", "rest", "haven", "gate"],
        ),
        "tundra" => (
            &["Frost", "Winter", "Pale", "White", "Snow", "North"],
            &["haven", "hearth", "reach", "hold"],
        ),
        "river" => (
            &["Reed", "Silver", "Otter", "Brook", "Clear", "Heron"],
            &["ford", "bridge", "bank", "water"],
        ),
        _ => (
            &["Barley", "Golden", "Clover", "Rye", "Amber", "Wheat"],
            &["field", "meadow", "croft", "stead"],
        ),
    };
    format!(
        "{}{}",
        roots[roll(seed, identity, "root", roots.len())],
        ends[roll(seed, identity, "place", ends.len())]
    )
}

pub fn faction(seed: i64, identity: &str, ideology: &str, homeland: &str) -> String {
    let forms: &[&str] = match ideology {
        "monarchist" => &["Crown of %s", "Kingdom of %s"],
        "republican" => &["Republic of %s", "%s Civic League"],
        "socialist" => &["%s Workers' Commonwealth", "%s Cooperative Federation"],
        "communist" => &["%s Communal Union", "%s Council Union"],
        "autocratic" => &["%s Directorate", "Dominion of %s"],
        _ => &["%s League"],
    };
    forms[roll(seed, identity, "title", forms.len())].replace("%s", homeland)
}

pub fn unique(candidate: &str, used: &mut std::collections::BTreeSet<String>) -> String {
    let mut result = candidate.to_owned();
    let mut n = 2;
    while used.contains(&result) {
        result = format!("{candidate} {n}");
        n += 1;
    }
    used.insert(result.clone());
    result
}
