#!/usr/bin/env python3
"""A second verifier of Psefo: it proves the claims of a tree again, and says where it and the first one differ.

It was written from docs/spec/STANDARD.md and docs/spec/language.md, in another language, and shares no code with the engine.
What it does not do is read a .psefo: the tree comes from `psefo tree`, so an error in reading the text is not one it can find.
A claim that it does not know how to prove is counted and named, never passed over in silence.

    psefo tree book/*.psefo > tree.json
    psefo check book/*.psefo --data data --json > answers.json 2> warnings.txt
    python3 second/verify.py tree.json data --against answers.json --told warnings.txt
"""
import argparse
import collections
import datetime
import hashlib
import json
import os
import re
import sys
import unicodedata
from fractions import Fraction as F

TRUE, FALSE, OPEN = "true", "false", "unproven"


class Skip(Exception):
    """A form that this verifier does not know."""


class Open(Exception):
    """The data do not decide."""


# --- numbers: a centre and the error of each rounded cell, so that x - x is 0 -------------------------------------------


class Near:
    def __init__(self, mid, err=None, stored=None):
        """`stored`: the decimals of a single cell that was rounded before it was frozen."""
        self.mid, self.err, self.stored = F(mid), {k: v for k, v in (err or {}).items() if v}, stored

    def plus(self, other, sign=1):
        err = dict(self.err)
        for k, v in other.err.items():
            err[k] = err.get(k, 0) + sign * v
        return Near(self.mid + sign * other.mid, err)

    def times(self, k):
        return Near(self.mid * k, {s: v * k for s, v in self.err.items()})

    def range(self):
        r = sum((abs(v) for v in self.err.values()), F(0))
        return self.mid - r, self.mid + r


def divide(a, b):
    """The range of a / b; what is shared by both is not followed."""
    (a0, a1), (b0, b1) = a, b
    if b0 <= 0 <= b1:
        raise Open("the divisor is, or may be, zero")
    all_ = [x / y for x in (a0, a1) for y in (b0, b1)]
    return min(all_), max(all_)


def half_away(x, decimals):
    if isinstance(x, float):
        return x  # a side that nobody knows
    scaled = abs(x) * 10**decimals
    n = (2 * scaled.numerator + scaled.denominator) // (2 * scaled.denominator)
    return F(n if x >= 0 else -n, 10**decimals)


def number(v):
    if isinstance(v, bool) or v is None:
        raise Open("a cell without a number")
    try:
        # a float is the shortest decimal that says it, as it was written
        return F(repr(v)) if isinstance(v, float) else F(str(v))
    except ValueError:
        raise Open(f"{v!r} is not a number") from None


def text(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, float) and v.is_integer():
        return str(int(v))
    return str(v)


# --- three-valued logic ------------------------------------------------------------------------------------------------


def both(all_):
    all_ = list(all_)
    return FALSE if FALSE in all_ else OPEN if OPEN in all_ else TRUE


def either(all_):
    all_ = list(all_)
    return TRUE if TRUE in all_ else OPEN if OPEN in all_ else FALSE


def nay(x):
    return {TRUE: FALSE, FALSE: TRUE, OPEN: OPEN}[x]


def holds(sign, x, limit):
    """Whether every number of a range is on one side of a limit."""
    (a, b), (c, d) = x, limit
    if sign == "gt":
        return TRUE if a > d else FALSE if b <= c else OPEN
    if sign == "gte":
        return TRUE if a >= d else FALSE if b < c else OPEN
    if sign == "lt":
        return holds("gt", limit, x)
    if sign == "lte":
        return holds("gte", limit, x)
    return TRUE if a == b == c == d else FALSE if b < c or a > d else OPEN


# --- rows ----------------------------------------------------------------------------------------------------------------


def load(folder, name):
    base = os.path.join(folder, name)
    if os.path.exists(base + ".jsonl"):
        with open(base + ".jsonl", encoding="utf-8") as f:
            return [json.loads(line, parse_float=F) for line in f if line.strip()]
    if os.path.exists(base + ".json"):
        with open(base + ".json", encoding="utf-8") as f:
            return json.load(f, parse_float=F)
    if os.path.exists(base + ".parquet"):
        import pyarrow.parquet  # only who keeps rows in Parquet needs it

        return pyarrow.parquet.read_table(base + ".parquet").to_pylist()
    if os.path.exists(base + ".csv"):
        raise Skip("rows in CSV")
    raise Open(f"no rows of {name}")


def folded(s):
    """A text with no capitals and no accents."""
    return "".join(c for c in unicodedata.normalize("NFD", s) if not unicodedata.combining(c)).lower()


def is_search(want):
    return isinstance(want, dict) and set(want) == {"contains"}


def accepts(want, cell):
    """One value, a list of values, or what goes from one to another."""
    if cell is None:
        return False
    if isinstance(want, list):
        return any(accepts(w, cell) for w in want)
    if is_search(want):
        return folded(text(want["contains"])) in folded(text(cell))
    if isinstance(want, dict):
        if set(want) - {"from", "to"}:
            raise Skip(f"a filter with {sorted(want)}")
        try:
            low, high, x = want.get("from"), want.get("to"), F(text(cell))
            return (low is None or F(text(low)) <= x) and (high is None or x <= F(text(high)))
        except ValueError:
            x = text(cell)
            return (low is None or text(low) <= x) and (high is None or x <= text(high))
    if text(want) == text(cell):
        return True
    try:
        return not isinstance(want, str) and F(text(want)) == F(text(cell))
    except ValueError:
        return False


class Verifier:
    def __init__(self, tree, folder):
        self.tree, self.folder, self.only = tree, folder, None  # only: the one row being looked at
        self.tables, self.indexes, self.sets = {}, {}, {}

    # -- tables

    def table(self, name, joins=()):
        at = (name, json.dumps(list(joins)))
        if at not in self.tables:
            rows = [dict(r, **{"\0row": i}) for i, r in enumerate(load(self.folder, name))] if not joins else None
            for j in joins:
                rows = rows or [dict(r) for r in self.table(name)]
                right, prefix = {}, j.get("prefix", "")
                for r in self.table(j["table"]):
                    k = text(r.get(j["onRight"]))
                    if k in right:
                        raise Open(f"{j['table']} has two rows of {k}")
                    right[k] = r
                for r in rows:
                    for c, v in right.get(text(r.get(j["onLeft"])), {}).items():
                        if c == "\0row":
                            continue
                        if prefix + c in r and not prefix and c != j["onRight"]:
                            raise Open(f"two columns {c}")
                        r.setdefault(prefix + c, v)
            self.tables[at] = rows
        return self.tables[at]

    def rows(self, measure, filters):
        """The rows that pass every filter. One column with one value is looked up, not searched."""
        name, joins = measure["data"], measure.get("joins", [])
        table, filters = self.table(name, joins), [f for f in filters if f]
        for f in filters:
            for column, want in f.items():
                if isinstance(want, (str, int)) and not isinstance(want, bool):
                    at = (name, json.dumps(joins), column)
                    if at not in self.indexes:
                        index = collections.defaultdict(list)
                        for r in table:
                            index[text(r.get(column))].append(r)
                        self.indexes[at] = index
                    table = self.indexes[at].get(text(want), [])
                    break
            else:
                continue
            break
        own = [r for r in table if all(accepts(w, r.get(c)) for f in filters for c, w in f.items())]
        return own if self.only is None else [r for r in own if r["\0row"] == self.only]

    # -- the value of a measure

    def cell(self, m, column, row):
        x = number(row.get(column))
        places = m.get("rounded")
        if places is None:
            return Near(x)
        return Near(x, {(m["data"], column, row["\0row"]): F(1, 2 * 10**places)}, places)

    def read(self, name, filters):
        """A measure over the rows of some filters: a Near, a range, or a text."""
        m = self.tree["measures"][name]
        each = m["period"]["each"] if isinstance(m.get("period"), dict) else None
        if "derived" in m:
            return self.derived(m, filters)
        rows = self.rows(m, [m.get("for"), *filters])
        if m.get("partial") and not rows:
            raise Open("the rows are only some of them")
        if not rows:
            if m.get("absent") and not each:
                return Near(0)
            raise Open("no row")
        if m.get("rows"):
            return Near(len(rows))
        if "column" in m:
            if len(rows) != 1:
                raise Open("more than one row")
            if m["unit"] == "text":
                v = rows[0].get(m["column"])
                if v is None or v == "":
                    raise Open("an empty cell")
                return text(v)
            if m["unit"] == "date":
                try:
                    return datetime.date.fromisoformat(text(rows[0].get(m["column"]))).isoformat()
                except ValueError:
                    raise Open("the cell is not a day of the calendar") from None
            return self.cell(m, m["column"], rows[0])
        if "sum" in m:
            return self.total(m, [m["sum"]], rows)
        if "ratio" in m:
            part, whole = ([c] if isinstance(c, str) else c for c in m["ratio"])
            x = divide(self.total(m, part, rows).range(), self.total(m, whole, rows).range())
            return tuple(v * (100 if m["unit"] == "%" else 1) for v in x)
        if "leader" in m:
            votes = collections.defaultdict(F)
            for r in rows:
                votes[text(r.get(m["leader"]["of"]))] += number(r.get(m["leader"]["by"]))
            best = [k for k, v in votes.items() if v == max(votes.values())]
            if len(best) > 1 or m.get("rounded") is not None:
                raise Skip("a tie of names, or a leader by rounded numbers")
            return best[0]
        raise Skip("a measure of another form")

    def total(self, m, columns, rows):
        out, err = F(0), {}
        for r in rows:
            for c in columns:
                x = self.cell(m, c, r)
                out += x.mid
                for k, v in x.err.items():
                    err[k] = err.get(k, 0) + v
        return Near(out, err)

    def derived(self, m, filters):
        d = m["derived"]
        if "over" in d["left"] or "over" in d["right"]:
            raise Skip("a window of several points")
        a, b = (self.read(p["measure"], [*filters, p.get("for")]) for p in (d["left"], d["right"]))
        if isinstance(a, str) or isinstance(b, str):
            raise Skip("a measure derived from names")
        if d["op"] in ("plus", "minus"):
            sign = 1 if d["op"] == "plus" else -1
            if isinstance(a, Near) and isinstance(b, Near):
                return a.plus(b, sign)
            (a0, a1), (b0, b1) = spread(a), spread(b)
            return (a0 + b0, a1 + b1) if sign == 1 else (a0 - b1, a1 - b0)
        by = 100 if d["op"] == "share_of" or m["unit"] == "%" else 1
        return tuple(v * by for v in divide(spread(a), spread(b)))

    # -- sets

    def members(self, over, scope, except_=(), subset=()):
        at = json.dumps([over, scope, except_, subset], sort_keys=True, default=str)
        if at in self.sets:
            return self.sets[at]
        u = self.tree["universes"][over]
        if any(is_search(w) for w in (scope or {}).values()):
            keys = self.searched(u, over, scope)
            return self.apart(u, over, at, keys, except_, subset)
        # an entity may have many rows, one for each year or each place: it is counted once
        keys = list(dict.fromkeys(text(r[u["key"]]) for r in self.rows(u, [u.get("for"), scope]) if r.get(u["key"]) is not None))
        lacks = [text(x["key"]) for x in u.get("lacks", []) if not scope or not x.get("in") or x["in"] == scope]
        keys += [k for k in lacks if k not in keys]
        want = self.size(u, scope)
        if want is not None and want != len(keys):
            raise Open(f"{over} has {len(keys)}, not {want}")
        return self.apart(u, over, at, keys, except_, subset)

    def searched(self, u, over, scope):
        """Who a search finds: all of them, when the set that is searched is whole and each one has a text there."""
        rest = {c: w for c, w in scope.items() if not is_search(w)}
        looked = set(self.members(over, rest or None))
        rows = [r for r in self.rows(u, [u.get("for"), rest]) if text(r.get(u["key"])) in looked]
        if looked - {text(r[u["key"]]) for r in rows}:
            raise Open("one of the set has no row: it cannot be searched")
        if any(r.get(c) is None for r in rows for c, w in scope.items() if is_search(w)):
            raise Open("one of the set has no text there: it cannot be searched")
        keys = list(dict.fromkeys(text(r[u["key"]]) for r in rows if all(accepts(w, r.get(c)) for c, w in scope.items())))
        if not keys:
            raise Open("a search that finds nobody proves nothing")
        return keys

    def apart(self, u, over, at, keys, except_, subset):
        """A set with no one that the text leaves out, and with only who it keeps."""
        gone = {self.key(u, e) for e in except_}
        # the size of the set counts each of them out
        if not gone <= set(keys):
            raise Open(f"{min(gone - set(keys))} is not in the set")
        keys = [k for k in keys if k not in gone]
        if subset:
            kept = [(k, self.conditions(subset, over, k)) for k in keys]
            if any(t == OPEN for _, t in kept):
                raise Open("who is in the set is not decided")
            keys = [k for k, t in kept if t == TRUE]
        self.sets[at] = keys
        return keys

    @staticmethod
    def size(u, scope):
        if not scope:
            return u["size"]
        if len(scope) != 1:
            return None
        ((column, v),) = scope.items()
        if isinstance(v, dict) and column == u["key"] and isinstance(v.get("from"), int) and isinstance(v.get("to"), int):
            return v["to"] - v["from"] + 1
        if isinstance(v, (dict, list)):
            return None
        return u.get("sizes", {}).get(column, {}).get(text(v))

    @staticmethod
    def key(u, who):
        if isinstance(who, dict):
            if set(who) == {u["key"]}:
                return text(who[u["key"]])
            raise Skip("an entity by its name")
        return text(who)

    def of(self, scalar, over, key):
        """A measure at one entity of a set."""
        u, m = self.tree["universes"][over], self.tree["measures"][scalar["measure"]]
        while "derived" in m:
            m = self.tree["measures"][m["derived"]["left"]["measure"]]
        column = u.get("keyIn", u.get("key_in", {})).get(m["data"], u["key"])
        return self.read(scalar["measure"], [scalar.get("for"), {column: key}])

    def quantity(self, q):
        if "over" not in q:
            return self.read(q["measure"], [q.get("for"), q.get("at")])
        over, m = q["over"], self.tree["measures"][q["measure"]]
        keys = self.members(over, q.get("in"), q.get("except", []), q.get("subset", []))
        if "top" in q:
            keys = self.top(q["top"], over, keys)
        how = q.get("summary")
        if how is None:
            return self.together(m, q, over, keys)
        found = [self.perhaps(q, over, k) for k in keys]
        if not found or any(isinstance(x, str) for x in found):
            raise Skip("a summary of names, or of nobody")
        weight = how.get("weightedMean") if isinstance(how, dict) else None
        if NOBODY_KNOWS in found and (how == "mean" or weight):
            raise Open("a mean needs each value")
        if weight:
            by = [self.of(weight, over, k) for k in keys]
            if any(not isinstance(x, Near) or x.err for x in by):
                raise Skip("a weight that is rounded")
            whole = sum((w.mid for w in by), F(0))
            if whole <= 0 or any(w.mid < 0 for w in by):
                raise Open("weights that do not add to more than zero")
            return tuple(sum((w.mid * spread(x)[side] for w, x in zip(by, found)), F(0)) / whole for side in (0, 1))
        if how == "mean" and all(isinstance(x, Near) for x in found):
            out = Near(0)
            for x in found:
                out = out.plus(x)
            return out.times(F(1, len(found)))
        low, high = (sorted(side) for side in zip(*map(spread, found)))
        n = len(found)
        pick = {
            "mean": lambda s: sum(s, F(0)) / n,
            "median": lambda s: between(s, F(1, 2)),
            "percentile": lambda s: between(s, number(how["percentile"]) / 100),
            "highest": lambda s: s[-1],
            "lowest": lambda s: s[0],
        }
        name = how if isinstance(how, str) else next(iter(how))
        if name not in pick:
            raise Skip(f"the summary {name}")
        return pick[name](low), pick[name](high)

    def perhaps(self, q, over, k):
        """A value that is missing may be any: the others may settle a median all the same."""
        try:
            return self.of(q, over, k)
        except Open:
            return NOBODY_KNOWS

    def together(self, m, q, over, keys):
        """All the entities as one: their parts are added before a ratio is taken."""
        if not keys:
            raise Skip("the value of nobody")
        if "derived" in m:
            d = m["derived"]
            if "over" in d["left"] or "over" in d["right"]:
                raise Skip("a window of several points")
            a, b = (
                self.together(self.tree["measures"][p["measure"]], {"measure": p["measure"], "for": {**(q.get("for") or {}), **(p.get("for") or {})}}, over, keys)
                for p in (d["left"], d["right"])
            )
            if d["op"] in ("plus", "minus") and isinstance(a, Near) and isinstance(b, Near):
                return a.plus(b, 1 if d["op"] == "plus" else -1)
            if d["op"] in ("plus", "minus"):
                raise Skip("a sum of ratios")
            by = 100 if d["op"] == "share_of" or m["unit"] == "%" else 1
            return tuple(v * by for v in divide(spread(a), spread(b)))
        if m.get("ratio"):
            part, whole = ([c] if isinstance(c, str) else c for c in m["ratio"])
            sides = (self.together(dict(m, sum=c, ratio=None), q, over, keys) for c in (part, whole))
            x = divide(*map(spread, sides))
            return tuple(v * (100 if m["unit"] == "%" else 1) for v in x)
        if not ("sum" in m or m.get("rows")):
            named = [x for k in keys for x in [self.of({"measure": q["measure"], "for": q.get("for")}, over, k)] if isinstance(x, str)]
            if named:
                raise Open("a set has no single name")
            raise Skip("the value of many, of a column that is not a sum")
        u, out = self.tree["universes"][over], Near(0)
        column = u.get("keyIn", u.get("key_in", {})).get(m["data"], u["key"])
        each = isinstance(m.get("period"), dict)
        for k in keys:
            rows = self.rows(m, [{column: k}, m.get("for"), q.get("for")])
            if not rows:
                if m.get("absent") and not each:
                    continue
                raise Open(f"no row of {k}")
            columns = [m["sum"]] if isinstance(m.get("sum"), str) else m.get("sum")
            out = out.plus(Near(len(rows)) if m.get("rows") else self.total(m, columns, rows))
        return out

    def top(self, top, over, keys):
        found = [(spread(self.of(top["by"], over, k)), k) for k in keys]
        found.sort(key=lambda x: x[0], reverse=not top.get("bottom"))
        n = top["n"]
        if n > len(found):
            raise Open("there are not so many")
        if n < len(found):
            a, b = found[n - 1][0], found[n][0]
            if (a[1] >= b[0]) if top.get("bottom") else (a[0] <= b[1]):
                raise Open("who is among the first is not decided")
        return [k for _, k in found[:n]]

    # -- bounds and conditions

    def operand(self, o):
        if isinstance(o, (int, float)):
            return (number(o),) * 2
        if "exact" in o:
            return (F(o["exact"]),) * 2
        if "ratio" in o:
            return (number(o["ratio"][0]) / number(o["ratio"][1]),) * 2
        if "number" in o:
            return (number(self.tree["numbers"][o["number"]]["value"]),) * 2
        x = self.quantity(o)
        if isinstance(x, str):
            raise Skip("a limit that is a name")
        return spread(x)

    def bounded(self, x, bounds, decimals=None, whole=None):
        if decimals is not None and isinstance(whole, Near) and whole.stored == decimals:
            x = (whole.mid, whole.mid)  # it is the number already printed
        out = []
        for sign in ("gt", "gte", "lt", "lte", "equals"):
            if bounds.get(sign) is None:
                continue
            limit, own = self.operand(bounds[sign]), x
            if sign == "equals" and decimals is not None:
                own = tuple(half_away(v, decimals) for v in x)
            out.append(holds(sign, own, limit))
        return both(out)

    def condition(self, c, over, key):
        try:
            return self.condition_(c, over, key)
        except Open:
            return OPEN

    def conditions(self, all_, over, key):
        return both(self.condition(c, over, key) for c in all_)

    def condition_(self, c, over, key):
        if "not" in c:
            return nay(self.condition(c["not"], over, key))
        if "and" in c:
            return self.conditions(c["and"], over, key)
        if "or" in c:
            return either(self.condition(x, over, key) for x in c["or"])
        if "term" in c:
            return self.conditions(self.tree["terms"][c["term"]]["where"], over, key)
        if "row" in c:
            return self.some_row(c["row"], over, key)
        if "previous" in c:
            return self.step(c, over, key)
        if "from" in c:
            a, b = self.of(c["from"], over, key), self.of(c["to"], over, key)
            return self.bounded(minus(b, a), c, c.get("decimals"))
        x = self.of(c, over, key)
        if c.get("among") or c.get("tied"):
            raise Skip("one of several names")
        if "against" in c:
            same = x == self.of(c["against"], over, key)
            return TRUE if same == (c["against"]["is"] == "equal") else FALSE
        if "is" in c:
            want = [c["is"]] if isinstance(c["is"], str) else c["is"]
            return TRUE if x in want else FALSE  # "one_of": any of the names
        return self.bounded(spread(x), c, c.get("decimals"), x)

    def some_row(self, all_, over, key):
        """One row of the entity where every condition holds: the same row for all of them."""
        u, m = self.tree["universes"][over], self.tree["measures"][all_[0]["measure"]]
        if "data" not in m or self.only is not None:
            raise Skip("a row of a derived measure")
        column = u.get("keyIn", u.get("key_in", {})).get(m["data"], u["key"])
        found, said = self.rows(m, [{column: key}]), []
        if not found:
            raise Open(f"no row of {key}")
        for r in found:
            self.only = r["\0row"]
            try:
                said.append(self.conditions(all_, over, key))
            finally:
                self.only = None
        return either(said)

    def step(self, c, over, key):
        """From the point before: the one of the year before is a year less."""
        u = self.tree["universes"][over]
        if c["previous"] != u["key"]:
            raise Skip("the previous point of a column that is not the key")
        before = [k for k in self.all_keys(c, u) if F(k) < F(key)]
        if not before:
            raise Open("there is no point before")
        near = max(before, key=F)
        a, b = self.of(c, over, near), self.of(c, over, key)
        return self.moved(a, b, c["direction"], c.get("percent"), c, c.get("decimals"))

    def all_keys(self, c, u):
        try:
            return [k for k in {text(r.get(u["key"])) for r in self.rows(self.tree["measures"][c["measure"]], [])} if F(k) is not None]
        except (ValueError, KeyError):
            raise Skip("a series without numbers") from None

    def moved(self, a, b, direction, percent, bounds, decimals):
        d = minus(b, a)
        way = {"rise": holds("gt", d, (0, 0)), "fall": holds("lt", d, (0, 0)), "change": TRUE}[direction]
        if percent:
            first = spread(a)
            if first[0] <= 0:
                raise Open("a percent of what is not above zero")
            # b / a - 1, where the range of each is read once
            d = tuple(100 * (v - 1) for v in divide(spread(b), first))
        if direction == "fall":
            d = (-d[1], -d[0])
        return both([way, self.bounded(d, bounds, decimals)])

    # -- claims

    def named(self, x):
        """A claim says an entity by its name: here it is the key of the one row with that name."""
        if isinstance(x, list):
            return [self.named(v) for v in x]
        if not isinstance(x, dict):
            return x
        if set(x) != {"name", "in"}:
            return {k: self.named(v) for k, v in x.items()}
        at = ("name", x["in"])
        if at not in self.indexes:
            u, index = self.tree["universes"][x["in"]], collections.defaultdict(set)
            for r in self.rows(u, [u.get("for")]):
                index[text(r.get(u.get("label", u["key"])))].add(text(r[u["key"]]))
            self.indexes[at] = index
        keys = self.indexes[at].get(x["name"], ())
        if len(keys) != 1:
            raise Open(f"{len(keys)} in {x['in']} have the name {x['name']}")
        return next(iter(keys))

    def said(self, entry, is_):
        """What the claim says its number is: a limit, or the number that the text prints."""
        if is_:
            return is_, None if entry.get("exact") else entry.get("decimals")
        if "value" not in entry:
            return {}, None
        return {"equals": entry["value"]}, None if entry.get("exact") else entry.get("decimals", 0)

    def claim(self, entry):
        try:
            return self.claim_(entry, self.named(entry["claim"]))
        except Open:
            return OPEN

    def claim_(self, entry, c):
        op, (bounds, decimals) = c["op"], self.said(entry, c.get("is") if isinstance(c.get("is"), dict) else None)
        if op == "quote":
            return self.quote(c)
        if op == "value":
            x = self.quantity(c["of"])
            if isinstance(x, str) or c.get("text"):
                want = c.get("text", entry.get("value"))
                want = [want] if isinstance(want, str) else want
                return TRUE if [x] == want else FALSE
            return self.bounded(spread(x), bounds, decimals, x)
        if op in ("count", "every", "some", "none", "most", "only"):
            return self.counted(entry, c, bounds, decimals)
        if op == "rank":
            return self.rank(c)
        if op == "compare":
            a, b = self.quantity(c["left"]), self.quantity(c["right"])
            if isinstance(a, str):
                if c["is"] not in ("equal", "different"):
                    raise Skip("an order of names")
                return TRUE if (a == b) == (c["is"] == "equal") else FALSE
            if c["is"] == "equal" and c.get("decimals") is not None:
                a, b = (tuple(half_away(v, c["decimals"]) for v in spread(x)) for x in (a, b))
                return holds("equals", a, b)
            return holds({"greater": "gt", "less": "lt", "equal": "equals"}[c["is"]], minus(a, b), (0, 0))
        if op in ("times", "share"):
            a, b = (c["left"], c["right"]) if op == "times" else (c["part"], c["whole"])
            x = divide(spread(self.quantity(a)), spread(self.quantity(b)))
            return self.bounded(tuple(v * (100 if op == "share" else 1) for v in x), bounds, decimals)
        if op == "difference":
            a, b = self.quantity(c["left"]), self.quantity(c["right"])
            less = c.get("less")
            way = holds("lt" if less else "gt", minus(a, b), (0, 0))
            if c.get("as") == "percent":
                d = tuple(100 * (v - 1) for v in divide(spread(a), spread(b)))
            else:
                d = minus(a, b)
            return both([way, self.bounded((-d[1], -d[0]) if less else d, bounds, decimals)])
        if op == "change":
            a, b = self.quantity(c["from"]), self.quantity(c["to"])
            if c["as"] == "times":
                return self.bounded(divide(spread(b), spread(a)), bounds, decimals)
            return self.moved(a, b, c.get("direction", "change"), c["as"] == "percent", bounds, decimals)
        if op == "movement":
            a, b = (self.read(c["measure"], [c.get("for"), c[end]]) for end in ("from", "to"))
            return self.moved(a, b, c["direction"], c["as"] == "percent", bounds, decimals)
        raise Skip(f"the form {op}")

    def counted(self, entry, c, bounds, decimals):
        op, over = c["op"], c["over"]
        keys = self.members(over, c.get("in"), c.get("except", []), c.get("subset", []))
        found = [self.conditions(c["where"], over, k) for k in keys]
        yes, perhaps, n = found.count(TRUE), found.count(OPEN), len(keys)
        # of nobody, "all" and "none" would be so of anything
        if op in ("every", "none", "most") and not n:
            raise Open("nobody is in the set")
        if op == "every":
            return both(found)
        if op == "some":
            return either(found)
        if op == "none":
            return nay(either(found))
        if op == "most":
            return holds("gt", (F(2 * yes), F(2 * (yes + perhaps))), (F(n), F(n)))
        if op == "only":
            who = {self.key(self.tree["universes"][over], w) for w in c["who"]}
            return both(t if k in who else nay(t) for k, t in zip(keys, found))
        x = F(yes), F(yes + perhaps)
        if c.get("as") == "percent":
            if not n:
                raise Open("a percent of nobody")
            x = tuple(100 * v / n for v in x)
        return self.bounded(x, bounds, decimals)

    def rank(self, c):
        u = self.tree["universes"][c["over"]]
        keys, who = self.members(c["over"], c.get("in"), c.get("except", []), c.get("subset", [])), self.key(u, c["who"])
        if who not in keys:
            raise Open("who is ranked is not in the set")

        def by(k):
            if "from" in c["by"]:
                return minus(self.of(c["by"]["to"], c["over"], k), self.of(c["by"]["from"], c["over"], k))
            x = self.of(c["by"], c["over"], k)
            if c.get("decimals") is None:
                return spread(x)
            if isinstance(x, Near) and x.stored == c["decimals"]:
                return x.mid, x.mid
            return tuple(half_away(v, c["decimals"]) for v in spread(x))

        def perhaps(k):
            try:
                return by(k)
            except Open:
                return NOBODY_KNOWS  # it may come before, after, or be tied

        want = {self.key(u, t) for t in c["ties"]}
        if who in want:
            return FALSE  # nobody is tied with itself
        own = by(who)
        better, ties = [], []
        for k in keys:
            if k == who:
                continue
            x = perhaps(k)
            better.append(holds("gt" if c["order"] == "highest" else "lt", x, own))
            same = holds("equals", x, own)
            ties.append(same if k in want else nay(same))
        before = F(better.count(TRUE)), F(better.count(TRUE) + better.count(OPEN))
        return both([holds("equals", before, (F(c["position"] - 1),) * 2), *ties])


    def quote(self, c):
        """The words are in the archived text, whose print is the declared one, and so is the name of who said them."""
        raw = self.document(c["in"])
        if raw is None:
            return OPEN
        if hashlib.sha256(raw).hexdigest() != c["text_sha256"]:
            return FALSE
        nfc = [unicodedata.normalize("NFC", t) for t in (raw.decode("utf-8"), c["text"])]
        text, words = (" ".join(t.split()) for t in nfc) if c.get("normalize") else nfc
        at = c.get("offset")
        if not (words in text if at is None else text[at : at + len(words)] == words):
            return FALSE
        flat = lambda t: " ".join(unicodedata.normalize("NFC", t).split()).lower()
        who = c.get("said_by")
        return TRUE if who is None or flat(who) in flat(raw.decode("utf-8")) else OPEN

    def document(self, name):
        for end in ("", ".txt", ".md", ".html", ".json"):
            path = os.path.join(self.folder, name + end)
            if os.path.isfile(path):
                with open(path, "rb") as f:
                    return f.read()
        return None


NOBODY_KNOWS = (float("-inf"), float("inf"))


def between(s, part):
    """The value at a part of the way from the first to the last, in a line between the two nearest."""
    at = (len(s) - 1) * part
    i = at.numerator // at.denominator
    return s[i] if at == i else s[i] * (1 - (at - i)) + s[i + 1] * (at - i)


def spread(x):
    if isinstance(x, str):
        raise Skip("a name where a number goes")
    return x.range() if isinstance(x, Near) else x


def minus(a, b):
    if isinstance(a, Near) and isinstance(b, Near):
        return a.plus(b, -1).range()
    (a0, a1), (b0, b1) = spread(a), spread(b)
    return a0 - b1, a1 - b0


def answers_of(tree, folder):
    v, out = Verifier(tree, folder), {}
    for name, entry in tree["numbers"].items():
        if "claim" in entry:
            try:
                out[name] = v.claim(entry)
            except Skip as why:
                out[name] = f"not known: {why}"
    return out


def fits(form, got, given):
    """Whether two parts of a tree are the same, when "?a" in the form stands for one value, any."""
    if isinstance(form, str) and len(form) > 1 and form[0] == "?":
        return given.setdefault(form[1:], got) == got
    if isinstance(form, list) and isinstance(got, list):
        return len(form) == len(got) and all(fits(f, g, given) for f, g in zip(form, got))
    if isinstance(form, dict) and isinstance(got, dict):
        return form.keys() == got.keys() and all(fits(form[k], got[k], given) for k in form)
    return type(form) is type(got) and form == got


def conclusions(tree, answers):
    """Each conclusion of a tree: "holds", "falls", "not known", or "no step" when its rule does not give it."""
    entries, rules, out, values = tree["numbers"], tree.get("rules", {}), {}, {}

    def step(id_, e):
        rule = rules.get(e["rule"])
        if rule is None or len(rule["when"]) != len(e["premises"]):
            return None
        given = {}
        for name, needed in zip(e["premises"], rule["when"]):
            other = entries.get(name, {})
            if "by" in needed and "with" in needed:
                of = values.get(name) if other.get("rule") == needed["by"] else None
                if of is None or not all(k in of and fits(f, of[k], given) for k, f in needed["with"].items()):
                    return None
            else:
                if "claim" not in other or not fits(needed["claim"], other["claim"], given):
                    return None
                # a size that the form says is a part of it
                if "value" in needed and needed["value"] != other.get("value"):
                    return None
        return given

    def state(name, path):
        e = entries.get(name)
        if e is None or name in path:
            return "no step"
        if "claim" in e:
            return {"true": "holds", "false": "falls", "unproven": "falls"}.get(answers.get(name), "not known")
        if e.get("kind") in ("unchecked", "gap"):
            return "falls"
        if e.get("kind") != "concluded":
            return "holds"
        if name not in out:
            below = [state(p, path + [name]) for p in e["premises"]]
            against = [state(p, path + [name]) for p in e.get("unless", [])]
            if e.get("rule") is not None:
                values[name] = step(name, e)
            if "no step" in below + against or values.get(name, {}) is None:
                out[name] = "no step"
            elif "falls" in below or "holds" in against:
                out[name] = "falls"
            else:
                out[name] = "not known" if "not known" in below + against else "holds"
        return out[name]

    for name, e in entries.items():
        if e.get("kind") == "concluded":
            state(name, [])
    return out


def main():
    a = argparse.ArgumentParser(description="Prove the claims of a Psefo tree again, with code of its own.")
    a.add_argument("tree"), a.add_argument("data"), a.add_argument("--against", help="the answer of `psefo check --json`")
    a.add_argument("--told", help="the warnings of the same check, for its conclusions")
    a = a.parse_args()
    with open(a.tree, encoding="utf-8") as f:
        tree = json.load(f)
    own = answers_of(tree, a.data)
    known = {k: v for k, v in own.items() if not v.startswith("not known")}
    print(json.dumps(collections.Counter(known.values())), f"{len(known)} of {len(own)} claims proved again")
    for why, n in collections.Counter(v for v in own.values() if v.startswith("not known")).most_common():
        print(f"{n:>6} {why}")
    steps = conclusions(tree, own)
    if steps:
        print(f"{sum(v == 'holds' for v in steps.values())} of {len(steps)} conclusions hold")
    if not a.against:
        return 1 if "no step" in steps.values() else 0
    with open(a.against, encoding="utf-8") as f:
        other = json.load(f)
    # the answer has claims only: a conclusion that falls is in the warnings
    told = open(a.told, encoding="utf-8").read() if a.told else None
    fallen = None if told is None else set(re.findall(r"the conclusion (\S+) falls:", told))
    other = {k: v["verdict"] for k, v in other.get("numbers", other.get("answers", other)).items()}
    wrong = [(k, v, other.get(k)) for k, v in known.items() if other.get(k) != v]
    same = len(known) - len(wrong)
    for k, mine in steps.items():
        its = mine if fallen is None else "falls" if k in fallen else "holds"
        if mine == "no step" or mine != "not known" and mine != its:
            wrong.append((k, mine, its))
    for k, mine, its in wrong:
        print(f"DIFFERENT {k}: here {mine}, there {its}")
    print(f"{same} the same, {len(wrong)} different")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
