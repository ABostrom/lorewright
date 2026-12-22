//! What World Anvil's templates and keys mean here: which traits an article takes, which fields a
//! key may fill, what each key is called, and which keys aren't lore at all.

/// What an article becomes.
pub(super) struct Kind {
    /// What to call it, to a person.
    pub name: &'static str,
    /// The traits it may take, best first: the vault's own decides.
    pub traits: &'static [&'static str],
    /// Fields its type alone fills, where the vault has them.
    pub says: Vec<(&'static str, &'static str)>,
}

/// World Anvil's templates, as `templateType` and an article's `entityClass` name them.
const TEMPLATES: &[(&str, &str, &[&str])] = &[
    ("article", "article", &["essay"]),
    ("condition", "condition", &["essay"]),
    ("document", "document", &["chronicle", "document"]),
    ("ethnicity", "culture", &["culture"]),
    ("formation", "military formation", &["organisation", "faction"]),
    ("item", "item", &["item"]),
    ("landmark", "building", &["landmark"]),
    ("language", "language", &["language"]),
    ("law", "natural law", &["essay"]),
    ("location", "place", &["region"]),
    ("material", "material", &["resource"]),
    ("militaryconflict", "conflict", &["event"]),
    ("myth", "myth", &["myth"]),
    ("organization", "organisation", &["faction", "organisation"]),
    ("person", "person", &["character"]),
    ("plot", "plot", &["essay"]),
    ("profession", "profession", &["essay"]),
    ("prose", "prose", &["essay"]),
    ("rank", "title", &["title"]),
    ("report", "session report", &["essay"]),
    ("ritual", "tradition", &["tradition"]),
    ("settlement", "settlement", &["settlement"]),
    ("species", "species", &["race"]),
    ("spell", "spell", &["essay"]),
    ("technology", "technology", &["technology"]),
    ("vehicle", "vehicle", &["item"]),
    // Not articles, but notes here all the same.
    ("history", "timeline event", &["event"]),
    ("category", "category", &["essay"]),
];

pub(super) fn is_template(class: &str) -> bool {
    TEMPLATES.iter().any(|(t, ..)| *t == class)
}

/// What an article of this template and type (a village, a forest, a guild) becomes.
pub(super) fn of(template: &str, type_: &str) -> Kind {
    let (_, name, traits) = TEMPLATES
        .iter()
        .find(|(t, ..)| *t == template)
        .unwrap_or(&TEMPLATES[0]);
    let mut kind = Kind {
        name,
        traits,
        says: Vec::new(),
    };
    let lower = type_.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    let is = |any: &[&str]| words.iter().any(|w| any.contains(w));
    match template {
        "location" => (kind.traits, kind.says) = place(&lower, &is),
        "settlement" => {
            let size = match lower.as_str() {
                "hamlet" => "hamlet",
                "village" => "village",
                "town" | "large town" => "town",
                "city" => "city",
                "large city" | "metropolis" | "megalopolis" => "great-city",
                _ => return kind,
            };
            kind.says.push(("size", size));
        }
        "organization" => {
            if is(&["family", "clan"]) || lower.contains("great house") {
                kind.traits = &["house", "faction", "organisation"];
            } else if lower.starts_with("geopolitical")
                && is(&[
                    "country",
                    "empire",
                    "kingdom",
                    "queendom",
                    "republic",
                    "principality",
                    "state",
                ])
                && !lower.contains("city")
            {
                kind.says.push(("scale", "nation"));
            } else if is(&["guild"]) {
                kind.says.push(("scale", "guild"));
            } else if is(&["cult"]) {
                kind.says.push(("scale", "cult"));
            } else if is(&["tribe"]) {
                kind.says.push(("scale", "tribe"));
            } else if lower.contains("organised religion") {
                kind.says.push(("scale", "religion"));
            } else if is(&["order"]) {
                kind.says.push(("scale", "order"));
            }
        }
        _ => {}
    }
    kind
}

/// Traits, best first, and the fields a type fills.
type Taken = (&'static [&'static str], Vec<(&'static str, &'static str)>);

/// A place in nature: World Anvil has one template for all of them, and the type tells them apart.
fn place(lower: &str, is: &dyn Fn(&[&str]) -> bool) -> Taken {
    const WATER: &[&str] = &["waterway", "feature", "region"];
    const RANGE: &[&str] = &["range", "feature", "region"];
    const FEATURE: &[&str] = &["feature", "region"];
    let kind = |traits, k| (traits, vec![("kind", k)]);
    if lower.contains("lava") || lower.contains("river basin") {
        (&["region"], Vec::new())
    } else if is(&["continent", "subcontinent", "supercontinent"]) {
        (&["continent", "region"], Vec::new())
    } else if is(&["plane", "universe", "multiverse", "dimensional"]) || lower == "magical realm" {
        (&["realm", "region"], Vec::new())
    } else if lower.contains("mountain range") {
        kind(RANGE, "range")
    } else if lower == "mountain / hill" || lower == "summit" {
        kind(RANGE, "peak")
    } else if is(&["reef", "atoll"]) {
        kind(FEATURE, "reef")
    } else if is(&["volcano"]) {
        kind(FEATURE, "volcano")
    } else if is(&["jungle"]) {
        kind(FEATURE, "jungle")
    } else if is(&["forest", "woods", "taiga", "grove", "copse"]) {
        kind(FEATURE, "forest")
    } else if is(&["desert"]) {
        kind(FEATURE, "desert")
    } else if is(&["swamp", "wetland"]) {
        kind(FEATURE, "swamp")
    } else if is(&["plain", "grassland", "savannah", "steppe", "meadow"]) {
        kind(FEATURE, "plains")
    } else if is(&["tundra"]) {
        kind(FEATURE, "tundra")
    } else if is(&["glacier"]) {
        kind(FEATURE, "glacier")
    } else if is(&["cave"]) {
        kind(FEATURE, "cavern")
    } else if is(&["estuary"]) {
        kind(WATER, "estuary")
    } else if is(&["river", "stream"]) && !is(&["jet"]) {
        kind(WATER, "river")
    } else if is(&["lake", "pond"]) && !is(&["crater"]) {
        kind(WATER, "lake")
    } else if is(&["sea", "ocean"]) {
        kind(WATER, "sea")
    } else if is(&["coast"]) {
        kind(WATER, "coast")
    } else {
        (&["region"], Vec::new())
    }
}

/// The fields a key may fill, in the order to try them. Each takes only what its own definition
/// allows (`to`, `values`), so one list serves every kind of note and every vault.
pub(super) fn fields(key: &str) -> &'static [&'static str] {
    match key {
        "parent" => &[
            "province",
            "inside",
            "part_of",
            "continent",
            "parent_realm",
            "realm",
            "parent_faction",
            "held_within",
        ],
        "articleParent" => &[],
        "location" | "currentLocation" => &["location"],
        "species" => &["race"],
        "ethnicity" => &["culture"],
        "organization" => &["affiliation", "controlled_by"],
        "relatedorganizations" | "families" | "familyorganization" => &["affiliation"],
        "person" => &["leadership", "controlled_by"],
        "parentBiological1" | "parentBiological2" | "parentAdopting1" | "parentAdopting2" => &["parents"],
        "currentRanks" => &["titles"],
        "currentHolders" => &["current_holder", "holders"],
        "professions" => &["profession"],
        "leader" | "headofstate" | "headofgovernment" => &["leadership"],
        "capital" => &["seats_of_power"],
        "belligerents" | "characters" | "organizations" => &["participants"],
        "startingDate" => &["date"],
        "endingDate" => &["end"],
        "documentauthors" => &["attributed_to"],
        "ethnicities" => &["society"],
        "gender" => &["gender"],
        "age" => &["age"],
        "rpgAlignment" => &["alignment"],
        "birthplace" => &["origin"],
        "rarity" => &["rarity"],
        "climate" => &["climate"],
        "population" => &["population"],
        "inventor" => &["invented_by"],
        "discipline" => &["discipline"],
        _ => &[],
    }
}

/// Keys only the author sees on World Anvil. The scrapbook is documented as such, and the
/// storyteller's seeds; author's notes aren't clear, so they are kept back too.
pub(super) fn hidden(key: &str) -> bool {
    matches!(key, "scrapbook" | "authornotes" | "seeded" | "secrets") || key.starts_with("ggm")
}

/// Keys about the page rather than the world, and those read in another way.
pub(super) fn skipped(key: &str) -> bool {
    const SKIP: &[&str] = &[
        "id",
        "title",
        "slug",
        "state",
        "isWip",
        "isDraft",
        "entityClass",
        "icon",
        "url",
        "subscribergroups",
        "folderId",
        "tags",
        "updateDate",
        "creationDate",
        "publicationDate",
        "notificationDate",
        "templateType",
        "template",
        "customArticleTemplate",
        "world",
        "category",
        "author",
        "editor",
        "editURL",
        "success",
        "isEditable",
        "position",
        "wordcount",
        "likes",
        "views",
        "fans",
        "badge",
        "passcodecta",
        "coverSource",
        "coverIsMap",
        "snippet",
        "metaTitle",
        "metaDescription",
        "timeline",
        "prompt",
        "gallery",
        "block",
        "orgchart",
        "locationTemplateType",
        "showDiplomacy",
        "significance",
        "year",
        "month",
        "day",
        "hour",
        "minute",
        "endingYear",
        "endingMonth",
        "endingDay",
        "endingHour",
        "endingMinute",
        "pagecover",
        "bookcover",
        "defaultarticlecover",
        "theme",
        "genres",
        "articles",
        "articleRedirect",
        "commentPlaceholder",
        "communityUpdate",
        "webhookUpdate",
        "systemMeta",
        "redirectedCategories",
        "metadata",
    ];
    SKIP.contains(&key)
        || ["parsed", "display", "allow", "show", "css"].iter().any(|p| {
            key.strip_prefix(p)
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_uppercase()))
        })
        || key.ends_with("Metadata")
        || (key.starts_with("is") && key[2..].starts_with(|c: char| c.is_uppercase()) && key != "isExtinct")
}

/// Whether a text is a fact to list rather than a passage of its own. One with BBCode or a comment
/// in it is a passage, which is where those are read.
pub(super) fn short(text: &str) -> bool {
    let t = text.trim();
    t.chars().count() <= 100 && !t.contains(['\n', '[']) && !t.contains("/*")
}

/// What to call a key: the editor's own name where the key alone doesn't say, or its words.
pub(super) fn label(key: &str) -> String {
    const NAMES: &[(&str, &str)] = &[
        ("affectedgroups", "Affected groups"),
        ("ancenstry", "Ancestry"),
        ("articleNext", "Next"),
        ("articleParent", "Part of"),
        ("articlePrevious", "Previous"),
        ("authornotes", "Author's notes"),
        ("battlefieldtype", "Battlefield type"),
        ("beam", "Width"),
        ("birthrights", "Birth and baptismal rites"),
        ("birthplace", "Place of birth"),
        ("biocycle", "Biological cycle"),
        ("cargocapacity", "Cargo and passenger capacity"),
        ("castingtime", "Casting time"),
        ("circumstancesBirth", "Circumstances of birth"),
        ("circumstancesDeath", "Circumstances of death"),
        ("codes", "Holy books and codes"),
        ("comingofagerights", "Coming of age rites"),
        ("compliment", "Crew"),
        ("constructed", "Founded"),
        ("createditems", "Created items"),
        ("crueltricks", "Cruel tricks"),
        ("culturalreception", "Cultural reception"),
        ("currentstatus", "Current status"),
        ("dateofrecording", "Date of recording"),
        ("dateofsetting", "Date of setting"),
        ("deathplace", "Place of death"),
        ("defences", "Defences"),
        ("divinepowers", "Divine powers"),
        ("dob", "Born"),
        ("dobDisplay", "Date of birth"),
        ("dod", "Died"),
        ("dodDisplay", "Date of death"),
        ("documentauthors", "Authors"),
        ("documentsauthored", "Documents written"),
        ("documentssigned", "Documents signed"),
        ("domains", "Divine domains"),
        ("dresscode", "Dress code"),
        ("economicsystem", "Economic system"),
        ("epidimiology", "Epidemiology"),
        ("fallingaction", "Falling action"),
        ("familyleader", "Head of the family"),
        ("familymembers", "Family members"),
        ("familynames", "Family names"),
        ("familyorganization", "Family"),
        ("femalenames", "Feminine names"),
        ("firstholder", "First holder"),
        ("firstname", "Given name"),
        ("florafauna", "Flora and fauna"),
        ("foreignrelations", "Foreign relations"),
        ("formofaddress", "Form of address"),
        ("freezingpoint", "Freezing point"),
        ("fullfooter", "Footer"),
        ("genderidentity", "Gender identity"),
        ("geo", "Geology and geography"),
        ("geographicdistribution", "Geographic distribution"),
        ("governmentsystem", "Government system"),
        ("growthrate", "Growth rate and stages"),
        ("halflife", "Half life"),
        ("headofgovernment", "Head of government"),
        ("headofstate", "Head of state"),
        ("historicalbasis", "Historical basis"),
        ("holysymbols", "Holy symbols"),
        ("lastname", "Family name"),
        ("lawtype", "Type"),
        ("leadertitle", "Leader's title"),
        ("likesDislikes", "Likes and dislikes"),
        ("maidenname", "Maiden name"),
        ("malenames", "Masculine names"),
        ("manufactureditems", "Manufactured items"),
        ("meltingpoint", "Melting point"),
        ("middlename", "Middle name"),
        ("moralquandaries", "Moral quandaries"),
        ("naturalresources", "Natural resources"),
        ("odor", "Smell"),
        ("organizationranks", "Ranks"),
        ("otherethnicities", "Other ethnicities"),
        ("othernames", "Other names"),
        ("person", "Ruler or owner"),
        ("otherpeople", "Other people"),
        ("parentsTech", "Parent technologies"),
        ("pastevents", "Past events"),
        ("powerstructure", "Power structure"),
        ("primarygeographicLocation", "Primary location"),
        ("publicreaction", "Public reaction"),
        ("rawmaterials", "Raw materials"),
        ("redherrings", "Red herrings"),
        ("relatedlanguages", "Related languages"),
        ("relatedlocation", "Related location"),
        ("relatedlocations", "Related locations"),
        ("relatedorganizations", "Related organisations"),
        ("relatedpeople", "Related people"),
        ("relatedprofessions", "Related professions"),
        ("relatedranks", "Related ranks"),
        ("relatedtechnologies", "Related technologies"),
        ("relatedvehicles", "Related vehicles"),
        ("risingaction", "Rising action"),
        ("rpgAlignment", "Alignment"),
        ("ruined", "Ruined"),
        ("rulingorganization", "Ruling organisation"),
        ("scrapbook", "Scrapbook"),
        ("secondarygeographicLocation", "Secondary location"),
        ("seeded", "Storyteller seeds"),
        ("sidebarcontent", "Sidebar"),
        ("sidebarcontentbottom", "Sidebar, below"),
        ("sidenotes", "Commentary"),
        ("sideeffects", "Side effects"),
        ("sidepanelcontent", "Side panel"),
        ("sidepanelcontenttop", "Side panel, top"),
        ("signatorycharacters", "Signed by"),
        ("signatoryorganizations", "Signed by organisations"),
        ("signeddocuments", "Signed documents"),
        ("socialstructure", "Social structure"),
        ("speciesDisplay", "Species"),
        ("spellrange", "Range"),
        ("statereligion", "State religion"),
        ("telling", "Told in"),
        ("textreferences", "References"),
        ("transmissionvectors", "Transmission"),
        ("trinominal", "Scientific name"),
        ("unisexnames", "Unisex names"),
        ("useCommon", "Common use"),
        ("useCultural", "Cultural use"),
        ("useIndustrial", "Industrial use"),
        ("alternativename", "Also called"),
    ];
    if let Some((_, name)) = NAMES.iter().find(|(k, _)| *k == key) {
        return name.to_string();
    }
    let key = key.strip_prefix("ggm").filter(|k| !k.is_empty()).unwrap_or(key);
    // `publicAgenda1` -> `Public agenda 1`
    let mut out = String::new();
    let mut before = ' ';
    for c in key.chars() {
        if c == '_' || c == '-' {
            out.push(' ');
        } else {
            let joins = c.is_uppercase() || (c.is_ascii_digit() && !before.is_ascii_digit());
            if joins && !out.is_empty() && before != ' ' {
                out.push(' ');
            }
            if out.is_empty() {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
        }
        before = c;
    }
    out
}
