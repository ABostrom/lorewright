"""What kind of knowledge base to invent. A profile names the kinds of note, how they link, and
how their names and sentences read. The tasks never look at a profile's words, only at the graph,
so every task runs on every profile.

A link rule: (from kind, field, to kind, how many, chance, inverse field on the target or None).
`how many` is (least, most); a rule with most == 1 is written as a single link.
"""

FANTASY = {
    "name": "fantasy-wiki",
    "about": "a game world: lands, places, powers and people",
    "kinds": {
        "continent": {"share": 0.004, "folder": "Geography", "names": "word3", "min": 1},
        "region": {"share": 0.025, "folder": "Geography/Regions", "names": "word2", "min": 2},
        "settlement": {"share": 0.14, "folder": "Geography/Places", "names": "place", "min": 4},
        "faction": {"share": 0.06, "folder": "Societies", "names": "faction", "min": 3},
        "event": {"share": 0.05, "folder": "History", "names": "event", "min": 2},
        "character": {"share": 0.72, "folder": "People", "names": "person", "min": 6},
    },
    "links": [
        ("region", "continent", "continent", (1, 1), 1.0, "provinces"),
        ("settlement", "province", "region", (1, 1), 1.0, "settlements"),
        ("settlement", "controlled_by", "faction", (1, 1), 0.8, None),
        ("faction", "seats_of_power", "settlement", (0, 2), 0.8, None),
        ("faction", "allied_factions", "faction", (0, 2), 0.5, None),
        ("character", "affiliation", "faction", (1, 2), 0.85, None),
        ("character", "location", "settlement", (1, 1), 0.7, None),
        ("character", "parents", "character", (1, 2), 0.6, "children"),
        ("event", "involved", "character", (1, 4), 1.0, None),
        ("event", "place", "settlement", (1, 1), 0.8, None),
    ],
    "leaders": ("faction", "leadership", "character", "affiliation"),
    "tree": ("character", "parents"),
    "filter": ("settlement", "province", "controlled_by"),
    "sentences": ["Travellers from {x} still speak of it.", "Its fortunes were tied to {x} for a generation.",
                  "Few remember that {x} once held sway here."],
    "loose": ["Old songs name {x} among the lost.", "Some say {x} was never what it claimed.",
              "The road toward {x} is long."],
    "ghosts": ["Codex", "Tower", "Accord", "Spire"],
    "phrases": ["salt toll", "iron oath", "drowned bell", "grey vigil", "ember tithe", "hollow crown",
                "silver ledger", "black ferry", "seventh lantern", "ash covenant", "glass orchard"],
}

CODE = {
    "name": "code-docs",
    "about": "an engineering wiki: areas, modules, services, APIs, decisions and owners",
    "kinds": {
        "area": {"share": 0.02, "folder": "Areas", "names": "area", "min": 2},
        "team": {"share": 0.03, "folder": "Teams", "names": "team", "min": 2},
        "service": {"share": 0.08, "folder": "Services", "names": "service", "min": 3},
        "module": {"share": 0.45, "folder": "Modules", "names": "module", "min": 6},
        "api": {"share": 0.12, "folder": "APIs", "names": "api", "min": 3},
        "decision": {"share": 0.08, "folder": "Decisions", "names": "decision", "min": 2},
        "person": {"share": 0.22, "folder": "People", "names": "person", "min": 3},
    },
    "links": [
        ("module", "area", "area", (1, 1), 1.0, "modules"),
        ("module", "depends_on", "module", (1, 3), 0.8, "used_by"),
        ("module", "owner", "team", (1, 1), 0.9, None),
        ("service", "built_from", "module", (1, 4), 1.0, None),
        ("service", "owner", "team", (1, 1), 1.0, None),
        ("api", "served_by", "service", (1, 1), 1.0, "apis"),
        ("api", "implemented_in", "module", (1, 2), 0.9, None),
        ("decision", "affects", "module", (1, 3), 1.0, None),
        ("decision", "decided_by", "person", (1, 2), 0.9, None),
        ("person", "team", "team", (1, 1), 0.95, "members"),
        ("person", "reviews", "module", (0, 3), 0.5, None),
    ],
    "leaders": ("team", "leads", "person", "team"),
    "tree": ("module", "depends_on"),
    "filter": ("module", "area", "owner"),
    "sentences": ["See {x} for the details.", "This calls into {x} on every request.",
                  "It was split out of {x} last year."],
    "loose": ["The old notes still mention {x}.", "Nobody is sure {x} is still used here.",
              "A comment in the code points at {x}."],
    "ghosts": ["RFC", "Migration", "Runbook", "Spec"],
    "phrases": ["retry budget", "cold start", "feature flag", "schema drift", "rate limit",
                "dead letter queue", "blue green deploy", "circuit breaker", "hot path", "write amplification"],
}

TEAM = {
    "name": "team-wiki",
    "about": "a company wiki: people, teams, projects, meetings and documents",
    "kinds": {
        "team": {"share": 0.03, "folder": "Teams", "names": "team", "min": 2},
        "project": {"share": 0.08, "folder": "Projects", "names": "project", "min": 3},
        "person": {"share": 0.3, "folder": "People", "names": "person", "min": 6},
        "meeting": {"share": 0.39, "folder": "Meetings", "names": "meeting", "min": 4},
        "document": {"share": 0.2, "folder": "Docs", "names": "document", "min": 3},
    },
    "links": [
        ("person", "team", "team", (1, 1), 0.95, "members"),
        ("person", "manager", "person", (1, 1), 0.7, "reports"),
        ("project", "owner", "team", (1, 1), 1.0, "projects"),
        ("project", "contributors", "person", (1, 5), 1.0, None),
        ("meeting", "project", "project", (1, 1), 0.9, "meetings"),
        ("meeting", "attendees", "person", (2, 6), 1.0, None),
        ("document", "project", "project", (1, 1), 0.8, "documents"),
        ("document", "authors", "person", (1, 3), 1.0, None),
    ],
    "leaders": ("team", "leads", "person", "team"),
    "tree": ("person", "manager"),
    "filter": ("meeting", "project", "attendees"),
    "sentences": ["Action items went to {x}.", "This follows on from {x}.", "Raised first by {x}."],
    "loose": ["Someone mentioned {x} in passing.", "Ask {x} if this is still true.",
              "The old plan relied on {x}."],
    "ghosts": ["Proposal", "Retro", "Roadmap", "Brief"],
    "phrases": ["quarterly goals", "launch checklist", "on call rota", "budget freeze", "hiring plan",
                "customer escalation", "design review", "postmortem", "release train", "offsite agenda"],
}

PROFILES = {p["name"]: p for p in (FANTASY, CODE, TEAM)}
