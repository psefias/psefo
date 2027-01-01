#!/usr/bin/env python3
"""The second verifier against the first: the conformance cases, and claims made at random over rows made at random.

    python3 second/test_verify.py target/debug/psefo [how many random books] [seed]
"""
import json
import os
import random
import subprocess
import sys
import tempfile

import verify

HERE = os.path.dirname(os.path.abspath(__file__))


def both(psefo, text, data, texts=None):
    """The answers of the two verifiers for one text; none when the text is refused."""
    with tempfile.TemporaryDirectory() as d:
        for name, rows in data.items():
            with open(os.path.join(d, name + ".jsonl"), "w", encoding="utf-8") as f:
                f.writelines(json.dumps(r, ensure_ascii=False) + "\n" for r in rows)
        for name, said in (texts or {}).items():
            with open(os.path.join(d, name), "w", encoding="utf-8") as f:
                f.write(said)
        path = os.path.join(d, "a.psefo")
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)

        def run(*args):
            return subprocess.run([psefo, *args], capture_output=True, text=True, check=False)

        tree = run("tree", path)
        if tree.returncode:
            return None, tree.stderr
        said = run("check", path, "--data", d, "--json")
        try:
            first = {k: v["verdict"] for k, v in json.loads(said.stdout).items()}
        except ValueError:
            return None, said.stderr
        return first, verify.answers_of(json.loads(tree.stdout), d)


def conformance(psefo):
    with open(os.path.join(HERE, "..", "conformance", "cases.json"), encoding="utf-8") as f:
        all_ = json.load(f)
    wrong, unknown, n = [], [], 0
    for c in (c for c in all_["cases"] if c["kind"] == "verdict"):
        data = {**all_["data"], **c.get("data", {})}
        first, own = both(psefo, all_["vocabulary"] + "\n" + c.get("vocabulary", "") + "\n" + c["claim"] + "\n", data)
        if first is None:
            unknown.append(f"{c['id']}: {own.strip()[:90]}")
            continue
        for k, v in own.items():
            n += 1
            if v.startswith("not known"):
                unknown.append(f"{c['id']}: {v}")
            elif v != c["verdict"]:
                wrong.append(f"{c['id']}: {v}, and the norm says {c['verdict']}")
    return n, wrong, unknown


VOCABULARY = """period p
  covers 2026

universe cities
  from "city"
  key id
  label name
  size {n}

universe years
  from "year"
  key year
  size 4

measure exactly
  from "city"
  value a
  unit "books"
  during p

measure other
  from "city"
  value b
  unit "books"
  during p

measure near
  from "city"
  value c
  unit "books"
  during p
  rounded 1

measure added
  from "city"
  sum a
  unit "books"
  during p

measure part
  from "city"
  ratio b / a
  unit "%"
  base "books"
  during p

measure series
  from "year"
  value v
  unit "books"
  during each year
"""


def speech(psefo):
    """What was said, and who said it: one case for each way it can be wrong. The archived text is a file of its own."""
    said, wrong = "Ana  Lima: We will open.\nNobody pays.\n", []
    print_ = verify.hashlib.sha256(said.encode()).hexdigest()
    cases = [
        ('quote "open. Nobody pays."', " normalize", ' said_by "ana lima"', print_, "true"),
        ('quote "open. Nobody pays."', "", "", print_, "false"),
        ('quote "We will open."', " offset 11", "", print_, "true"),
        ('quote "We will open."', " offset 10", "", print_, "false"),
        ('quote "We will open."', "", ' said_by "Rui Costa"', print_, "unproven"),
        ('quote "We will shut."', "", ' said_by "Ana Lima"', print_, "false"),
        ('quote "We will open."', "", "", "0" * 64, "false"),
    ]
    for words, how, who, sha, verdict in cases:
        text = f'claim x\n  {words} in "session" text_sha256 "{sha}"{how}{who}\n'
        first, own = both(psefo, text, {}, {"session.txt": said})
        if first is None or (first["x"], own["x"]) != (verdict, verdict):
            wrong.append(f"{words}{how}{who}: {first} and {own}, and it is {verdict}")
    return wrong


def book(r):
    """A small book: some cells are missing, some are equal, and about half of its claims are false."""
    n = r.randint(3, 7)
    cell = lambda: r.choice([None] + [r.randint(0, 9)] * 6 + [r.randint(0, 90) / 10] * 3)
    city = [{"id": i, "name": f"C{i}", "a": cell(), "b": cell(), "c": r.choice([None] + [r.randint(0, 90) / 10] * 9)} for i in range(1, n + 1)]
    year = [{"year": y, "v": cell()} for y in range(2020, 2024)]
    m = lambda: r.choice(["exactly", "other", "near", "part"])
    amount = lambda: r.choice(["exactly", "other", "near"])
    who, lim = lambda: r.randint(1, n), lambda: r.choice([r.randint(0, 9), r.randint(0, 90) / 10])
    sign, year_ = lambda: r.choice([">", "<", ">=", "<="]), lambda: r.randint(2020, 2023)
    value = lambda key, of: next((x[of] for x in (city if key < 100 else year) if x.get("id", x.get("year")) == key), None)

    def near(x):
        return lim() if x is None or r.random() < 0.4 else x

    def condition(unit=True):
        k = m()
        c = f"{k} {sign()} {lim()}" + ("%" if k == "part" else "")
        return c if r.random() < 0.6 or not unit else f"{c} {r.choice(['and', 'or'])} {condition(False)}"

    def one():
        k, w = r.randrange(13), who()
        if k == 0:
            name, column = r.choice([("exactly", "a"), ("other", "b"), ("near", "c")])
            return f"{name} of id {w}\n  is {near(value(w, column))}"
        if k == 1:
            return f"{r.randint(0, n)} of {n} cities\n  have {condition()}"
        if k == 2:
            return f"{r.choice(['all', 'no', 'some', 'most'])} cities\n  have {condition()}"
        if k == 3:
            tie = "without_ties" if r.random() < 0.7 else f"tied_with id {who()}"
            return f"id {w} is {r.randint(1, n)}{{}} {r.choice(['highest', 'lowest'])} of cities by {amount()} {tie}"
        if k == 4:
            return f"{amount()} of id {w}\n  is {r.choice(['higher_than', 'lower_than', 'equal_to'])} {amount()} of id {who()}"
        if k == 5:
            a, b = year_(), year_()
            if a == b:
                return None
            a, b = sorted((a, b))
            x, y = value(a, "v"), value(b, "v")
            way, pct = r.choice(["rise", "fall"]), r.random() < 0.5
            real = None if x is None or y is None or (pct and not x) else abs(round(100 * (y - x) / x if pct else y - x, 1))
            return f"{way} in series from year {a} to year {b} is {near(real)}{'%' if pct else ''}"
        if k == 6:
            return f"added of id {w}\n  is {lim()}% share_of added of all cities"
        if k == 7:
            return f"added of all cities is {near(round(sum(x['a'] or 0 for x in city), 1))}"
        if k == 8:
            x, of = amount(), r.choice(["simple mean", "median", "percentile 90"])
            cells = sorted(c[{"exactly": "a", "other": "b", "near": "c"}[x]] or 0 for c in city)
            return f"{of} {x} of all cities is {near(round(sum(cells) / n if 'mean' in of else cells[n // 2], 1))}"
        if k == 9:
            return f"{amount()} of id {w} is {lim()} times {amount()} of id {who()}"
        if k == 10:
            return f"all years except {r.randint(2020, 2021)}\n  have {r.choice(['rise', 'fall'])} in series from the previous year > 0"
        if k == 11:
            return f"only id {w} of {n} cities\n  have {condition()}"
        return f"{amount()} of id {w} is {lim()} {r.choice(['more_than', 'less_than'])} {amount()} of id {who()}"

    ordinal = {1: "st", 2: "nd", 3: "rd"}
    claims = []
    for i in range(40):
        c = one()
        if c:
            if "{}" in c:
                k = int(c.split(" is ")[1].split("{")[0])
                c = c.replace("{}", ordinal.get(k, "th"))
            claims.append(f"claim c{i}\n  {c}\n")
    return VOCABULARY.format(n=n), claims, {"city": city, "year": year}


def at_random(psefo, books, seed=1):
    r, wrong, unknown, seen, refused = random.Random(seed), [], {}, {}, {}
    for b in range(books):
        vocabulary, claims, data = book(r)
        first, own = both(psefo, vocabulary + "\n" + "\n".join(claims), data)
        if first is None:
            # one that the language refuses takes the others with it: each goes alone
            first, own = {}, {}
            for c in claims:
                x, y = both(psefo, vocabulary + "\n" + c, data)
                if x is None:
                    refused[" ".join(c.split()[2:5])] = y.strip()[-160:]
                else:
                    first.update(x), own.update(y)
        for k, v in own.items():
            if v.startswith("not known"):
                unknown[v] = unknown.get(v, 0) + 1
                continue
            seen[v] = seen.get(v, 0) + 1
            if v != first[k]:
                text = next(c for c in claims if c.startswith(f"claim {k}\n"))
                wrong.append(f"book {b}: here {v}, there {first[k]}\n{text}{json.dumps(data)}")
    return seen, wrong, unknown, refused


def main():
    psefo, books, seed = os.path.abspath(sys.argv[1]), *(int(x) for x in (sys.argv[2:] + ["20", "1"][len(sys.argv) - 2 :]))
    n, wrong, unknown = conformance(psefo)
    print(f"conformance: {n} claims, {len(wrong)} wrong, {len(unknown)} not known")
    print("\n".join(wrong + unknown))
    spoken = speech(psefo)
    print(f"speech: {len(spoken)} wrong", *spoken, sep="\n")
    seen, different, strange, refused = at_random(psefo, books, seed)
    print(f"at random: {seen}, {len(different)} different, not known {strange}, refused {len(refused)}")
    print("\n".join(different[:8]))
    for k, v in list(refused.items())[:12]:
        print("refused:", k, "|", v)
    return 1 if wrong or spoken or different else 0


if __name__ == "__main__":
    sys.exit(main())
