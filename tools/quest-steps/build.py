#!/usr/bin/env python3
"""Reads what each quest asks for next out of rathena's NPC scripts, into src/ui/quest/steps.txt.

Usage: build.py <rathena dir> [output file]

A line is a quest's ID and its parts, tabs between them:
  at:map,x,y,sprite,name   the NPC that takes the quest on (up to three; an empty name for a spot with nobody shown)
  via:map,x,y,sprite,name  who to talk to before that, in order, while the log says nothing new
  item:id,count     what that NPC takes for it
  zeny:amount       and the zeny
  fight:name        monsters the script calls when the quest starts
  next:id           the quest that follows
  end               the quest ends there
  back:map,x,y,sprite,name who gives the quest, where nothing shows who takes it on
  by:map,x,y        who gives it, else (up to three)
A line is only as good as the script is plain: quest numbers held in variables aren't followed.
"""
import collections
import os
import re
import sys

ROOT, OUT = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else os.path.join(os.path.dirname(__file__), "../../src/ui/quest/steps.txt")


def read(path):
    with open(os.path.join(ROOT, path), encoding="utf-8", errors="replace") as file:
        return file.read()


def loaded_scripts():
    """The scripts the server loads, in order."""
    files, seen = {}, set()

    def conf(path):
        if path in seen or not os.path.exists(os.path.join(ROOT, path)):
            return
        seen.add(path)
        for line in read(path).splitlines():
            found = re.match(r"\s*(npc|delnpc|import):\s*(\S+)", line)
            if not found or line.lstrip().startswith("//"):
                continue
            kind, name = found.groups()
            if kind == "import":
                conf(name)
            elif kind == "npc":
                files[name] = True
            else:
                files.pop(name, None)

    conf("npc/re/scripts_main.conf")
    return [name for name in files if os.path.exists(os.path.join(ROOT, name))]


def names(files, key):
    """A YAML database's IDs by their Aegis names, and names by ID."""
    ids, shown = {}, {}
    for path in files:
        if not os.path.exists(os.path.join(ROOT, path)):
            continue
        at = None
        for line in read(path).splitlines():
            if found := re.match(r"  - Id: (\d+)", line):
                at = int(found[1])
            elif at and (found := re.match(r"    " + key + r": (\S+)", line)):
                ids[found[1].strip("'\"").lower()] = at
            elif at and (found := re.match(r"    Name: (.+)", line)):
                shown[at] = found[1].strip().strip("'\"")
    return ids, shown


ITEMS, _ = names([f"db/re/item_db_{part}.yml" for part in ("equip", "etc", "usable")] + ["db/import/item_db.yml"], "AegisName")
MOBS, MOB_NAMES = names(["db/re/mob_db.yml", "db/import/mob_db.yml"], "AegisName")

TOKEN = re.compile(r'"(?:\\.|[^"\\\n])*"|/\*.*?\*/|//[^\n]*|[^"/{}();:]+|.', re.S)
HEAD = re.compile(r"^([^\t\n]+)\t(script|function|duplicate|shop|warp)(?:\(([^)\n]*)\)|\(([A-Z_|]+)\))?(?:\([A-Z_|]+\))?\t([^\t\n]+)(?:\t([^\n{]*))?(\{)?", re.M)
QUEST = r"\s*\(?\s*(\d+)"


def real(place):
    return bool(place) and place[1:3] not in ((0, 0), (1, 1)) and not re.match(r"sec_|1@", place[0])


def bases(name):
    return [found[1]] if (found := re.match(r"(.+?)_?[a-d]$", name)) else []


class Npc:
    def __init__(self, name, sprite, place):
        # Where it stands, with the sprite and the name each copy shows there.
        shown = name.split("::")[0].split("#")[0].strip()
        self.spots = [(*place, sprite.removeprefix("JT_"), shown)] if real(place) else []
        self.blocks, self.labels = [], {}

    def places(self):
        """Without the same spot on a map's own copies (izlude_a, prt_fild08b)."""
        maps = {(spot[0], spot[1:3]) for spot in self.spots}
        return [spot for spot in self.spots if not any((base, spot[1:3]) in maps for base in bases(spot[0]))]


class Block:
    """The statements of one brace, case or label, and what it stands in."""

    def __init__(self, up, start):
        self.up, self.start, self.says = up, start, []

    def before(self, at):
        """What was said on the way to a statement: in its own block, and before each block round it."""
        block = self
        while block:
            for place, words in block.says:
                if block is self or place < at:
                    yield words
            at, block = block.start, block.up

    def guards(self):
        """The values of a character's own variables that lead in here: {variable: values}."""
        block, found = self, {}
        while block:
            head = getattr(block, "head", "")
            if head.startswith(("if", "else", "case")) and "!" not in head:
                for name, value in re.findall(r"(?<![.@$#\w])([A-Za-z_]\w*)\s*==\s*(\d+)", head):
                    found.setdefault(name, set()).add(int(value))
                if case := re.match(r"case\s+(\d+)\s*$", head):
                    up = block.up
                    while up and getattr(up, "case", False):
                        up = up.up
                    if up and (on := re.match(r"switch\s*\(\s*([A-Za-z_]\w*)\s*\)$", getattr(up, "head", ""))):
                        found.setdefault(on[1], set()).add(int(case[1]))
            block = block.up
        return found


def sets(says):
    """The character's own variables the statements give a number, with the last one each."""
    values = {}
    for say in says:
        if found := re.match(r"(?:.*\)\s*)?(?:set\s*\(?\s*)?([A-Za-z_]\w*)\s*[,=]\s*(\d+)\)?$", say):
            values[found[1]] = int(found[2])
    return values


def route(edges, start, goals):
    """The shortest way from a value to one of the goals, as the edges to take; none when it's there or there's no way."""
    paths, seen = [(start, [])], {start}
    while paths:
        value, path = paths.pop(0)
        if value in goals:
            return path
        for edge in edges.get(value, ()):
            if edge[0] not in seen and len(path) < 8:
                seen.add(edge[0])
                paths.append((edge[0], path + [edge]))
    return []


def parse(npc, text, start):
    """Reads a body from its brace on; gives where it ends."""
    block = Block(None, start)
    npc.blocks.append(block)
    words, begun, depth, round_brackets = "", start, [], 0

    def say(at):
        nonlocal words
        if line := words.strip():
            block.says.append((at, line))
        words = ""

    def enter(at):
        nonlocal block
        block = Block(block, at)
        npc.blocks.append(block)

    for token in TOKEN.finditer(text, start + 1):
        bit, at = token[0], token.start()
        if bit.startswith(("//", "/*")):
            continue
        if bit == "{":
            depth.append(block)
            head = words.strip()
            say(at)
            enter(at)
            block.head = head
        elif bit == "}":
            say(at)
            if not depth:
                return at
            block = depth.pop()
        elif bit == ";" and not round_brackets:
            say(at)
        elif bit == ":" and re.fullmatch(r"\s*(case\s+[^\"]+|default)", words):
            # A case ends the one before it.
            head, words = words.strip(), ""
            if depth and block is not depth[-1] and getattr(block, "case", False):
                block = block.up
            enter(at)
            block.case, block.head = True, head
        elif bit == ":" and re.fullmatch(r"\s*(On|L_|S_)?\w+", words) and not round_brackets and not depth:
            label = words.strip()
            words = ""
            block = Block(None, at)
            npc.blocks.append(block)
            npc.labels[label] = block
            block.label = label
        else:
            round_brackets = max(0, round_brackets + (bit == "(") - (bit == ")"))
            words += bit
    return len(text)


def load(files):
    npcs, by_name = [], {}
    copies = []
    for path in files:
        text, end = read(path), 0
        # Copies of a quest's NPC can stand in a file that has no quest itself.
        quests = "quest" in text
        for head in HEAD.finditer(text):
            if head.start() < end or head[0].startswith("//"):
                continue
            place = re.match(r"([\w@-]+),(\d+),(\d+)", head[1])
            place = (place[1], int(place[2]), int(place[3])) if place else None
            sprite = (head[6] or "").split(",")[0].strip()
            if head[2] == "duplicate":
                copies.append((head[3], Npc(head[5], sprite, place)))
            elif head[2] == "script" and head[7] and quests:
                npc = Npc(head[5], sprite, place)
                end = parse(npc, text, head.end() - 1)
                npcs.append(npc)
                by_name[head[5].split("::")[-1]] = by_name[head[5].split("::")[0]] = npc
    for source, copy in copies:
        if source in by_name:
            by_name[source].spots += copy.spots
    return npcs, by_name


def number(word, ids):
    word = word.strip()
    return int(word) if word.isdigit() else ids.get(word.lower())


def fights(says, by_name, deep=True):
    """The monsters the statements call, and those of an event they start."""
    for words in says:
        if found := re.search(r'\b(?:area)?monster\s*\(?\s*("[^"]*"|[^,]+)((?:,[^,"]+)+),\s*"([^"]*)"\s*,\s*(\w+)', words):
            mob = number(found[4], MOBS)
            name = found[3].split("#")[0].strip()
            if name in ("", "--ja--", "--en--"):
                name = MOB_NAMES.get(mob, "")
            if name:
                yield name
        elif deep and (found := re.search(r'\bdonpcevent\s*\(?\s*(?:"|strnpcinfo\(\d\)\s*\+\s*")([^"]*)::(\w+)"', words)):
            if (npc := by_name.get(found[1])) and (label := npc.labels.get(found[2])):
                yield from fights([say for _, say in label.says], by_name, False)


def takes(says):
    taken = {}
    for say in says:
        for item, count in re.findall(r"\bdelitem\s*\(?\s*(\w+)\s*,\s*(\d+)", say):
            if item := number(item, ITEMS):
                taken[item] = max(taken.get(item, 0), int(count))
    return taken


def main():
    npcs, by_name = load(loaded_scripts())
    steps = collections.defaultdict(lambda: {"ways": [], "from": [], "fight": [], "sets": [], "guards": []})
    # What moves a variable on: {variable: {from: [(to, spots, what is taken)]}}.
    edges = collections.defaultdict(lambda: collections.defaultdict(list))
    given = set()
    for npc in npcs:
        for block in npc.blocks:
            guards = block.guards()
            own = sets(words for _, words in block.says)
            if (moved := set(guards) & set(own)) and (spots := npc.places()):
                taken = takes(block.before(len(ROOT) + (1 << 40)))
                for name in moved:
                    for value in guards[name] - {own[name]}:
                        edges[name][value].append((own[name], spots, taken))
            for at, words in block.says:
                turns = [(int(a), int(b)) for a, b in re.findall(r"\bchangequest" + QUEST + r"\s*,\s*(\d+)", words)]
                ends = [int(a) for a in re.findall(r"\b(?:completequest|erasequest)" + QUEST, words)]
                starts = [int(a) for a in re.findall(r"\bsetquest" + QUEST, words)]
                given.update([b for _, b in turns] + starts)
                around = list(block.before(at))
                spots = npc.places()
                for quest in [b for _, b in turns] + starts:
                    steps[quest]["sets"].append(sets(around))
                    steps[quest]["from"] += [spot for spot in spots if spot not in steps[quest]["from"]]
                    steps[quest]["fight"] += [name for name in fights(around, by_name) if name not in steps[quest]["fight"]]
                follow = [int(a) for say in around for a in re.findall(r"\bsetquest" + QUEST, say)]
                for quest, after in turns + [(quest, None) for quest in ends]:
                    taken, zeny = takes(around), 0
                    for say in around:
                        for cost in re.findall(r"\bZeny\s*(?:-=\s*|,\s*Zeny\s*-\s*|=\s*Zeny\s*-\s*)(\d+)", say):
                            zeny = int(cost)
                    after = [after] if after else [a for a in follow if a != quest]
                    # A quest only wiped, with nothing taken or given, was called off.
                    rewards = any(re.search(r"\b(getitem|getexp|delitem|set|completequest)\b", say) for say in around)
                    sure = bool(after or rewards or re.search(r"\bcompletequest\b", words))
                    if sure:
                        steps[quest]["guards"].append(guards)
                    steps[quest]["ways"].append((sure, spots, taken, zeny, after, not re.search(r"\berasequest\b", words)))
    lines = []
    for quest in sorted(given):
        step, parts = steps[quest], []
        ways = [way for way in step["ways"] if way[0]] or step["ways"]
        spots = list(dict.fromkeys(spot for _, own, *_ in ways for spot in own))
        # Many of one name: any does.
        if len(spots) > 3 and len({(spot[0], spot[4]) for spot in spots}) == 1:
            spots = spots[:1]
        if not ways and len(step["from"]) == 1:
            parts += ["back:%s,%d,%d,%s,%s" % step["from"][0]]
        elif len(step["from"]) <= 3:
            parts += ["by:%s,%d,%d" % spot[:3] for spot in step["from"]]
        if len(spots) <= 3:
            parts += ["at:%s,%d,%d,%s,%s" % spot for spot in spots]
        # Only what every way on takes.
        # One that finishes it counts before one that wipes it, which may be for a later round.
        taken = [way[2] for way in ways if way[5]] or [way[2] for way in ways]
        items = {item: min(way[item] for way in taken) for item in (set.intersection(*map(set, taken)) if taken else ())}
        # The talks between that only a variable of the script counts.
        paths = [route(edges[name], start[name], ends[name]) for start in step["sets"] for ends in step["guards"] for name in start.keys() & ends.keys()]
        reached = any(start.get(name) in ends[name] for start in step["sets"] for ends in step["guards"] for name in start.keys() & ends.keys())
        paths = [path for path in paths if path]
        if paths and not reached and len(spots) == 1:
            path = min(paths, key=len)
            parts += ["via:%s,%d,%d,%s,%s" % edge[1][0] for edge in path]
            for edge in path:
                for item, count in edge[2].items():
                    items[item] = max(items.get(item, 0), count)
        parts += [f"item:{item},{count}" for item, count in sorted(items.items())]
        if ways and (zeny := min(way[3] for way in ways)):
            parts.append(f"zeny:{zeny}")
        parts += [f"fight:{name}" for name in step["fight"][:3]]
        follows = list(dict.fromkeys(quest for way in ways for quest in way[4]))
        if len(follows) == 1:
            parts.append(f"next:{follows[0]}")
        elif ways and not follows:
            parts.append("end")
        if parts:
            lines.append("\t".join([str(quest), *parts]))
    with open(OUT, "w", encoding="utf-8") as file:
        file.write("# Made by tools/quest-steps/build.py from rathena's scripts. Fixes by hand go in steps_extra.txt.\n" + "\n".join(lines) + "\n")
    count = lambda part: sum(f"\t{part}" in line for line in lines)
    print(f"{len(given)} quests given, {len(lines)} with steps:", {part: count(part) for part in ("at:", "via:", "back:", "item:", "zeny:", "fight:", "next:", "end")})


main()
