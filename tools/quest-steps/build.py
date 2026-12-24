#!/usr/bin/env python3
"""Reads what each quest asks for next out of rathena's NPC scripts, into src/ui/quest/steps.txt.

Usage: build.py <rathena dir> [output file]

A line is a quest's ID and its parts, tabs between them:
  at:map,x,y,sprite,name   the NPC that takes the quest on (up to three; an empty name for a spot with nobody shown)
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


class Npc:
    def __init__(self, name, sprite, place):
        self.name, self.sprite, self.places, self.blocks, self.labels = name, sprite, [place] if place else [], [], {}

    def shown(self):
        return self.name.split("::")[0].split("#")[0].strip()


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
            say(at)
            enter(at)
        elif bit == "}":
            say(at)
            if not depth:
                return at
            block = depth.pop()
        elif bit == ";" and not round_brackets:
            say(at)
        elif bit == ":" and re.fullmatch(r"\s*(case\s+[^\"]+|default)", words):
            # A case ends the one before it.
            words = ""
            if depth and block is not depth[-1] and getattr(block, "case", False):
                block = block.up
            enter(at)
            block.case = True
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
        if "quest" not in text:
            continue
        for head in HEAD.finditer(text):
            if head.start() < end or head[0].startswith("//"):
                continue
            place = re.match(r"([\w@-]+),(\d+),(\d+)", head[1])
            place = (place[1], int(place[2]), int(place[3])) if place else None
            sprite = (head[6] or "").split(",")[0].strip()
            if head[2] == "duplicate":
                copies.append((head[3], Npc(head[5], sprite, place)))
            elif head[2] == "script" and head[7]:
                npc = Npc(head[5], sprite, place)
                end = parse(npc, text, head.end() - 1)
                npcs.append(npc)
                by_name[head[5].split("::")[-1]] = by_name[head[5].split("::")[0]] = npc
    for source, copy in copies:
        if source in by_name:
            by_name[source].places += copy.places
            by_name[source].copies = getattr(by_name[source], "copies", []) + [copy]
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


def real(place):
    return place and place[1:] not in ((0, 0), (1, 1)) and not re.match(r"sec_|1@", place[0])


def main():
    npcs, by_name = load(loaded_scripts())
    steps = collections.defaultdict(lambda: {"ways": [], "from": [], "fight": []})
    given = set()
    for npc in npcs:
        for block in npc.blocks:
            for at, words in block.says:
                turns = [(int(a), int(b)) for a, b in re.findall(r"\bchangequest" + QUEST + r"\s*,\s*(\d+)", words)]
                ends = [int(a) for a in re.findall(r"\b(?:completequest|erasequest)" + QUEST, words)]
                starts = [int(a) for a in re.findall(r"\bsetquest" + QUEST, words)]
                given.update([b for _, b in turns] + starts)
                around = list(block.before(at))
                spots = [(*place, npc.sprite.removeprefix("JT_"), npc.shown()) for place in npc.places if real(place)]
                for quest in [b for _, b in turns] + starts:
                    steps[quest]["from"] += [spot for spot in spots if spot not in steps[quest]["from"]]
                    steps[quest]["fight"] += [name for name in fights(around, by_name) if name not in steps[quest]["fight"]]
                follow = [int(a) for say in around for a in re.findall(r"\bsetquest" + QUEST, say)]
                for quest, after in turns + [(quest, None) for quest in ends]:
                    taken, zeny = {}, 0
                    for say in around:
                        for item, count in re.findall(r"\bdelitem\s*\(?\s*(\w+)\s*,\s*(\d+)", say):
                            if item := number(item, ITEMS):
                                taken[item] = max(taken.get(item, 0), int(count))
                        for cost in re.findall(r"\bZeny\s*(?:-=\s*|,\s*Zeny\s*-\s*|=\s*Zeny\s*-\s*)(\d+)", say):
                            zeny = int(cost)
                    after = [after] if after else [a for a in follow if a != quest]
                    # A quest only wiped, with nothing taken or given, was called off.
                    rewards = any(re.search(r"\b(getitem|getexp|delitem|set|completequest)\b", say) for say in around)
                    sure = bool(after or rewards or re.search(r"\bcompletequest\b", words))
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
    print(f"{len(given)} quests given, {len(lines)} with steps:", {part: count(part) for part in ("at:", "back:", "item:", "zeny:", "fight:", "next:", "end")})


main()
