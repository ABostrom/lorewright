"""v.py: ask a vault of linked notes. Run from the vault's folder; prints one name per line.
  get NOTE FIELD | refs NOTE | path A B | near NOTE KIND DEPTH | query KIND FIELD=NAME ...
  up NOTE FIELD DEPTH | chain NOTE FIELD FIELD ... | missing | orphans | unlinked NOTE
  phrase TEXT | unset KIND FIELD | tag TAG       (refs takes several notes: links to them all)"""
import glob, os, re, sys, yaml

from urllib.parse import unquote
WIKI = re.compile(r"\[\[([^\]|#\\]+)[^\]]*\]\]|\]\(<?(?!\w+:)((?:[^()<>]|\([^()]*\))+?)\.md[^()]*?>?\)")
CODE = re.compile(r"^(```|~~~).*?^\1|(?<=\n\n)(?: {4}.*\n?)+|`[^`\n]+`", re.M | re.S)
class LINK:
    findall = staticmethod(lambda t: [re.sub(r"\.md$", "", unquote(a or b).split("/")[-1]) for a, b in WIKI.findall(t)])
    search = WIKI.search
name, head, body, fields = {}, {}, {}, {}  # all by lower-case name, as links ignore case
for p in glob.glob("docs/**/*.md", recursive=True):
    n = os.path.basename(p)[:-3]
    k = n.lower()
    name[k] = n
    text = open(p, encoding="utf-8-sig").read()
    head[k], body[k] = text.split("\n---\n", 1) if text.startswith("---\n") else ("", text)
    head[k], body[k] = re.sub(r"^#.*", "", head[k], flags=re.M), CODE.sub("", body[k])
    fields[k] = {}
    for f, v in (yaml.load(head[k][4:], yaml.BaseLoader) or {}).items() if head[k] else ():
        v = [str(x) for x in (v if isinstance(v, list) else [v]) if x not in ("", "null", None)]
        fields[k][f] = [x.lower() for y in v for x in LINK.findall(y) or [y]]
    head[k] = "\n".join(re.findall(r"\[\[.*?\]\]", " ".join(re.sub(r"''", "'", head[k]).split("\n"))))

def out(k, text=True):
    return {x.lower() for x in LINK.findall(head[k] + (body[k] if text else ""))}

def kinds(k):
    return fields[k].get("components", [])

def show(ks):
    print(*sorted(name.get(k, k) for k in ks), sep="\n")

def walk(start, text):
    near = {}
    for k in name:
        for x in out(k, text):
            near.setdefault(k, set()).add(x)
            near.setdefault(x, set()).add(k)
    dist, queue = {start: 0}, [start]
    for k in queue:
        for x in near.get(k, ()):
            if x not in dist:
                dist[x] = dist[k] + 1
                queue.append(x)
    return dist

cmd, *a = sys.argv[1:]
one = a[0].lower() if a else ""
if cmd == "get":
    show(fields.get(one, {}).get(a[1], []))
elif cmd == "refs":
    to = {x.lower() for x in a}
    show(k for k in name if to <= out(k) and k not in to)
elif cmd == "path":
    print(walk(one, True).get(a[1].lower(), "none"))
elif cmd == "near":
    show(k for k, d in walk(one, False).items() if 0 < d <= int(a[2]) and k in name and a[1] in kinds(k))
elif cmd == "query":
    want = [w.lower().split("=", 1) for w in a[1:]]
    show(k for k in name if a[0] in kinds(k) and all(v in fields[k].get(f, []) for f, v in want))
elif cmd == "up":
    seen, now = set(), {one}
    for _ in range(int(a[2])):
        now = {x for k in now if k in name for x in fields[k].get(a[1], [])} - seen
        seen |= now
    show(seen)
elif cmd == "chain":
    now = {one}
    for f in a[1:]:
        now = {x for k in now if k in name for x in fields[k].get(f, [])}
    show(now)
elif cmd == "orphans":
    show(set(name) - set().union(*(out(k) - {k} for k in name)))
elif cmd == "unset":
    show(k for k in name if a[0] in kinds(k) and not fields[k].get(a[1]))
elif cmd == "tag":
    tag = re.compile(rf"(?<!\w)#{a[0]}(?![\w-])", re.I)
    show(k for k in name if tag.search(" ".join("#" + t for t in fields[k].get("tags", [])) + " " + body[k]))
elif cmd == "missing":
    show(set().union(*(out(k) for k in name)) - set(name))
elif cmd == "unlinked":
    raw = open(next(p for p in glob.glob("docs/**/*.md", recursive=True) if os.path.basename(p)[:-3].lower() == one), encoding="utf-8-sig").read()
    al = (yaml.load(raw[4:].split("\n---\n")[0], yaml.BaseLoader) or {}).get("aliases") if raw.startswith("---\n") else []
    ALIAS = {one: al if isinstance(al, list) else [al] if al else []}
    longer = [re.escape(n) for n in name.values() if a[0] in n and n != a[0]]
    skip = re.compile("|".join([r"\[\[.*?\]\]"] + longer))
    word = re.compile(r"(?<!\w)(?:" + "|".join(map(re.escape, a[:1] + ALIAS[one])) + r")(?!\w)")
    show(k for k in name if k != one and word.search(skip.sub("", re.sub(r"(?<!\n)\n(?!\n)", " ", body[k]))))
elif cmd == "phrase":
    show(k for k in name if a[0].lower() in " ".join(re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]|[*]", r"\1", body[k]).lower().split()))
