#!/usr/bin/env python3
"""Makes data/game-data.json, the facts behind the MINING, BLUEPRINTS and MISSIONS pages, from the
community's data repository (https://github.com/StarCitizenWiki/scunpacked-data):

    git clone --filter=blob:none --no-checkout https://github.com/StarCitizenWiki/scunpacked-data
    cd scunpacked-data
    git sparse-checkout set --no-cone /resources /blueprints.json '/contracts/*.json' \\
        '/items/mining_*.json' '/ships/*.json' '/items/cool_*.json' '/items/powr_*.json' \\
        '/items/qdrv_*.json' '/items/radr_*.json' '/items/shld_*.json'
    git checkout
    cd ..; python3 -I scripts/game-data.py scunpacked-data data/game-data.json

Run it again after a game patch. Only names and numbers are taken: no descriptions, artwork or
models. What the MFD expects of the file is in src/facts.rs, whose tests read it.
"""

import collections
import json
import pathlib
import re
import subprocess
import sys

ROCKS = {"SpaceShip_Mineables": "ship", "GroundVehicle_Mineables": "vehicle", "FPS_Mineables": "hand", "FPS mineables": "hand"}
TIERS = ["Legendary", "Epic", "Rare", "Uncommon", "Common"]
# The vehicles that mine, with the size of laser they take. `own`: only the one they come with.
MINERS = [
    ("misc_prospector", "PROSPECTOR", 1, [""], False),
    ("argo_mole", "MOLE", 2, ["LEFT", "MIDDLE", "RIGHT"], False),
    ("drak_golem", "GOLEM", 1, [""], True),
    ("gama_hyun", "HYUN", 1, [""], False),
    ("grin_roc", "ROC", 0, [""], False),
    ("grin_roc_ds", "ROC-DS", 0, [""], False),
    ("argo_atls_geo", "ATLS GEO", 0, [""], False),
]
KINDS = {
    "WeaponGun": "SHIP GUN", "WeaponPersonal": "HAND GUN", "WeaponAttachment": "ATTACHMENT",
    "PowerPlant": "POWER PLANT", "Cooler": "COOLER", "Shield": "SHIELD", "Radar": "RADAR",
    "QuantumDrive": "QUANTUM DRIVE", "WeaponMining": "MINING LASER", "Gadget": "MINING GADGET",
    "MiningModifier": "MINING MODULE", "SalvageModifier": "SALVAGE MODULE", "SalvageHead": "SALVAGE HEAD",
    "TractorBeam": "TRACTOR BEAM", "DockingCollar": "DOCKING COLLAR", "Char_Armor_Helmet": "HELMET",
    "Char_Armor_Torso": "TORSO ARMOUR", "Char_Armor_Arms": "ARM ARMOUR", "Char_Armor_Legs": "LEG ARMOUR",
    "Char_Armor_Backpack": "BACKPACK", "Char_Armor_Undersuit": "UNDERSUIT",
}
# Those with a grade and a class.
PARTS = ("POWER PLANT", "COOLER", "SHIELD", "RADAR", "QUANTUM DRIVE")


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def plain(name):
    """The name a recipe uses: Iron for `Iron (Ore)`, Silicon for `Raw Silicon`."""
    name = re.sub(r"^Raw | \((Ore|Raw|R)\)$", "", name)
    return "Pressurized Ice" if name == "Ice" else name


def place(provider, locations):
    """The place a player would look for, or None for one nobody can go to by name."""
    name = provider["Name"]
    system = locations[0]["System"] if locations else ""
    known = {
        "HPP_AaronHalo": ("Aaron Halo", "Stanton"),
        "HPP_Stanton2c_Belt": ("Yela's ring", "Stanton"),
        "HPP_Pyro_DeepSpaceAsteroids": ("Pyro deep space", "Pyro"),
    }
    if name in known:
        return known[name]
    if "ResourceRush" in name or name in ("HPP_Lagrange_G", "HPP_Lagrange_Occupied"):
        return None
    if name.startswith(("HPP_Lagrange_", "AsteroidCluster_", "HPP_Pyro_Cool", "HPP_Pyro_Warm")):
        return ("Lagrange points", system)
    if name.startswith("Loot_Caves"):
        return ("Caves", "Pyro" if name.endswith("Pyro") else "Stanton" if name.endswith("Stanton") else "")
    return (locations[0]["Name"], system) if locations and locations[0].get("Name") else None


def rocks(root):
    """Every kind of rock that is somewhere: what it is made of, and where it is."""
    by_id = {r["UUID"]: r for r in load(root / "resources/resources.json")}
    found = {}
    for spot in load(root / "resources/locations.json"):
        where = place(spot["Provider"], spot["Locations"])
        for group in spot["Groups"]:
            by = ROCKS.get(group["GroupName"])
            total = sum(d["RelativeProbability"] for d in group["Deposits"])
            if not by or not total:
                continue
            for deposit in group["Deposits"]:
                rock = by_id.get(deposit.get("ResourceUUID"))
                if not rock or not rock.get("Signature"):
                    continue
                # An ore can be in a rock twice: a little of it good, and most of it poor.
                parts = [
                    [plain(p["Name"]), round(p["MinPercentage"]) if p["Probability"] >= 1 else 0, round(p["MaxPercentage"]),
                     *([min(p["QualityQuantization"]), max(p["QualityQuantization"])] if p.get("QualityQuantization") else [0, 0])]
                    for p in rock["Composition"]["Parts"]
                ]
                parts = [p for i, p in enumerate(parts) if p not in parts[:i]]
                main = plain(rock["Composition"]["Parts"][0]["Name"])
                kept = found.setdefault((rock["Signature"], main), {
                    "name": main, "signal": rock["Signature"], "by": by,
                    "tier": next((t for t in TIERS if t in rock["Key"].replace("Uncommon", "Uncommon_")
                                  and (t != "Common" or "Uncommon" not in rock["Key"])), "").upper(),
                    "space": False, "ground": False, "group": [1, 1], "per_kg": rock["GlobalParams"]["DecayPerMass"],
                    "places": {}, "parts": parts,
                })
                sizes = deposit.get("Clustering") or {}
                if by == "ship" and sizes.get("Params"):
                    least = min(p["MinSize"] for p in sizes["Params"])
                    most = max(p["MaxSize"] for p in sizes["Params"])
                    had = kept["group"]
                    kept["group"] = [min(had[0], least) if had[1] > 1 else least, max(had[1], most)]
                if by == "ship":
                    kept["space" if "Asteroid" in rock["Key"] else "ground"] = True
                else:
                    kept["ground"] = True
                if where:
                    share = round(deposit["RelativeProbability"] / total * 100, 1)
                    kept["places"][where] = max(share, kept["places"].get(where, 0))
    # Recipes ask for these too, though the data doesn't say where they are.
    for rock in by_id.values():
        main = plain((rock.get("Composition") or {}).get("Parts", [{"Name": ""}])[0]["Name"]) if rock["Kind"] == "mineable" else ""
        by = {3000: "hand", 4000: "vehicle"}.get(rock.get("Signature"))
        if main in ("Sadaryx", "Saldynium", "Carinite") and by and not any(m == main for _, m in found):
            found[(rock["Signature"], main)] = {
                "name": main, "signal": rock["Signature"], "by": by, "tier": "", "space": False, "ground": True,
                "group": [1, 1], "per_kg": rock["GlobalParams"]["DecayPerMass"],
                "places": {}, "parts": [[main, 50, 100, 0, 0]],
            }
    # Nyx I has the same ores in rocks of its own: another scan number, and far harder to break for their mass. The data
    # doesn't say where they are; miners do (https://scminer.rocks/data/ore-by-location/Nyx%20I).
    for rock in by_id.values():
        if not rock["Key"].endswith("_v5") or not rock.get("Signature") or rock["Signature"] in (3000, 4000):
            continue
        main = plain(rock["Composition"]["Parts"][0]["Name"])
        usual = next(kept for (_, name), kept in found.items() if name == main and kept["by"] == "ship")
        usual["nyx"] = {"signal": rock["Signature"], "per_kg": rock["GlobalParams"]["DecayPerMass"]}
        usual["places"][("Nyx I", "Nyx")] = 0
        usual["ground"] = True
    out = []
    for rock in sorted(found.values(), key=lambda r: (r["signal"], r["name"])):
        rock["places"] = [[n, s, p] for (n, s), p in sorted(rock["places"].items(), key=lambda i: (-i[1], i[0][1], i[0][0]))]
        out.append(rock)
    return out


def gear(root):
    lasers, modules, gadgets = [], [], []
    for file in sorted((root / "items").glob("mining_*.json")):
        item = load(file)["Item"]["stdItem"]
        name = item.get("Name") or ("Hyun Mining Laser" if "gama_hyun" in file.name else "")
        if re.search("test|template|mpuv|modules[.]", file.name) or not name or "PLACEHOLDER" in name:
            continue
        laser, module = item.get("MiningLaser"), item.get("MiningModule")
        of = (laser or module or {}).get("Modifiers") or {}
        effects = [of.get("Resistance", 0), of.get("Instability", 0), of.get("OptimalChargeWindow", 0)]
        if laser and laser.get("PowerTransfer"):
            own = {"mining_laser_drak_golem_s1.json": "GOLEM", "mining_laser_gama_hyun_s1.json": "HYUN"}.get(file.name)
            lasers.append({
                "name": name.removesuffix(" Mining Laser"), "size": item["Size"], "only": own,
                "least": laser["MinPowerTransfer"], "power": laser["PowerTransfer"],
                "slots": laser.get("ModuleSlots") or 0, "effects": effects,
            })
        elif "gadget" in file.name and module:
            gadgets.append({"name": name, "effects": effects})
        elif module and "ROC" not in name and "vehiclemod" not in file.name.lower():
            modules.append({
                "name": name.removesuffix(" Module"), "active": module["Type"] == "Active",
                "power": of.get("DamageMultiplier", 1), "effects": effects,
            })
    return lasers, modules, gadgets


def miners(root):
    out = []
    lasers = {f.stem: load(f)["Item"]["stdItem"].get("Name", "") for f in (root / "items").glob("mining_laser_*.json")}
    for file, name, size, seats, own in MINERS:
        ship = load(root / f"ships/{file}.json")
        text = json.dumps(ship)
        stock = lasers[re.search(r"mining_laser_\w+?_s\d", text, re.I).group(0).lower()].removesuffix(" Mining Laser")
        out.append({"name": name, "class": ship["ClassName"], "size": size, "seats": len(seats), "own": own,
                    "stock": stock, "hold": ship.get("OreCapacity") or 0})
    return out


# Where in Pyro a mission of one of the game's four regions is, by a station there that players know.
REGIONS = {"RegionA": "NEAR CHECKMATE", "RegionB": "NEAR ORBITUARY", "RegionC": "NEAR GASLIGHT", "RegionD": "NEAR RUIN STATION"}
# What the game fills in when it offers a mission, where the data doesn't say with what.
BLANKS = {"TargetName": "a target", "Ship": "a ship", "Location": "a site", "NearbyLocation": "a site", "Destination": "a site",
          "Objects": "a site", "DefendLocationWrapperLocation": "a site", "Creature": "a creature", "Item": "an item",
          "Reward": "the pay", "ClaimNumber": "0000", "RaceType": "a race"}
# Those of one name that the data writes in several ways.
GIVERS = {"Citizens For Prosperity": "Citizens for Prosperity", "Rayari Inc.": "Rayari Incorporated", "NorthRock_Bounty": "Northrock Service Group",
          "CIVILIAN DEFENSE FORCE INITIATIVE": "Civilian Defense Force", "FTL Courier Assignment": "FTL Courier",
          "MicroTechBountyDepartment": "microTech Bounty Department"}
# What a giver's ranks are for, where one has several kinds of work with ranks of their own.
LADDERS = {"Hauling": "Hauling", "Courier": "Courier", "Security": "Security", "BountyHunter": "Bounty hunting",
           "Affinity": "Affinity", "Assassination": "Assassination", "HiredMuscle": "Hired muscle", "RacingShip": "Racing"}
UNFINISHED = re.compile(r"PLACEHOLDER|UNINITIALIZED|NOT FOUND|NOT AVAILABLE|\(WIP\)|TEMPLATE|How to Play|Roberts Space Industries")
# Up to this many orders, a mission's are worth a list. Haulers' go through every cargo there is.
ORDERS = 12


def system(name):
    if name.startswith("Region"):
        return ["PYRO"]
    return [s for s in ("STANTON", "PYRO", "NYX") if s.capitalize() in name]


def fill(text, tokens):
    """A text with what the game puts into it, in braces: `Defend {Fuel Tanks}`, `Wanted: {a target}`."""
    def put(found):
        name = found.group(1) or found.group(2)
        options = [o for o in tokens.get(name) or tokens.get(name.capitalize()) or [] if o]
        known = len(options) == 1 and len(options[0]) <= 40 and not re.search(r"[\[\]<\n]", options[0])
        name = name.split("|")[0]
        return "{" + (options[0] if known else BLANKS.get(name[:1].upper() + name[1:], "…")) + "}"
    text = re.sub(r"~mission\(([^)]*)\)|\[([^\]]+)\]", put, text)
    text = re.sub(r"\s+", " ", re.sub(r"<[^>]*>", "", text)).strip()
    return text[:1].upper() + text[1:]


def titles(contract):
    """What it can be called, the first being the one to show. Some have a few titles to pick from."""
    tokens = contract.get("MissionTokens") or {}
    text = (contract.get("Title") or "").strip()
    whole = re.fullmatch(r"~mission\(([^)]*)\)(?: - ~mission\(Reward\))?", text)
    options = tokens.get(whole.group(1)) or tokens.get(whole.group(1).capitalize()) or [] if whole else [text]
    found = [t for t in (fill(o, tokens) for o in options if len(o) < 90) if re.search(r"\w{3}", re.sub(r"\{[^}]*\}", "", t))]
    return list(dict.fromkeys(found))


def giver(contract):
    """Who gives it. Some name one only once the mission is there."""
    name = contract.get("MissionGiver") or ""
    if not name or "~mission" in name:
        named = (contract.get("MissionTokens") or {}).get("Contractor") or []
        firm = (contract.get("Faction") or {}).get("Name") or ""
        name = named[0] if len(named) == 1 and re.fullmatch(r"[\w .&'-]{3,40}", named[0]) else firm
    if name.startswith("MissionGiver_"):
        name = re.sub(r"(?<=[a-z])(?=[A-Z])", " ", name.removeprefix("MissionGiver_"))
    name = GIVERS.get(name, re.sub(r"(?<=\w)BountyDepartment$", " Bounty Department", name))
    return "" if UNFINISHED.search(name) or name == "N/A" else name


def order(contract):
    """What it asks for: `[name, SCU or None, pieces or None]`."""
    def one(want):
        kind, name = want.get("Kind"), want.get("Name") or ""
        if kind == "Or":
            options = [one(o[0]) for o in want.get("OrOptions") or [] if o]
            options = [o for o in options if o]
            if not options:
                return None
            same = all(o[1:] == options[0][1:] for o in options)
            return [" or ".join(o[0] for o in options), *(options[0][1:] if same else (None, None))]
        if kind == "MissionItem" and not name:
            names = {i.get("Name") for i in want.get("Items") or []}
            name = names.pop() if len(names) == 1 else "Package"
        if not name or UNFINISHED.search(name):
            return None
        scu = want.get("MinScu") or want.get("MaxScu") or None
        return [name, scu, None if scu else want.get("MinAmount") or want.get("MaxAmount") or None]
    found = []
    for want in filter(None, map(one, contract.get("HaulingOrders") or [])):
        # The same thing for several places is one order.
        had = next((f for f in found if f[0] == want[0]), None)
        if not had:
            found.append(want)
        else:
            had[1:] = [(a or 0) + (b or 0) or None for a, b in zip(had[1:], want[1:])]
    return found


def marks(contract, by):
    """What a contract has of one sort, to tell it from others of the same mission."""
    at = [a.get("Name") or "" for a in contract.get("AvailabilityLocations") or []]
    if by == "place":
        return {s for a in at for s in system(a)}
    if by == "region":
        return {REGIONS[a] for a in at if a in REGIONS}
    if by == "danger":
        return set((contract.get("MissionTokens") or {}).get("Danger") or [])
    if by == "goods":
        return {re.sub(r" or .*| \(.*", "", o[0]) for o in order(contract)}
    return {re.sub(r"(?<=[a-z])(?=[A-Z])", " ", w) for w in re.findall(r"[A-Za-z]{5,}", contract.get("DebugName") or "")}


def tell_apart(sets, ways=("place", "region", "danger", "goods", "word")):
    """A name for each of some sets of contracts of one mission: by the first thing that no two of them share."""
    def of(some, by):
        found = [marks(c, by) for c in some]
        return set.intersection(*found) if by == "word" else set().union(*found)
    for by in ways:
        mine = [of(some, by) for some in sets]
        if by == "word":
            mine = [m - set().union(*(o for j, o in enumerate(mine) if j != i)) for i, m in enumerate(mine)]
        if all(mine) and len(set().union(*mine)) == sum(map(len, mine)):
            return [" · ".join(sorted(m)[: 2 if by == "word" else None]).upper() for m in mine]
    if len(ways) < 4:
        return [f"KIND {chr(65 + i)}" for i in range(len(sets))]
    # Some places have two: those are told apart by themselves.
    where = [" · ".join(sorted(of(some, "region") or of(some, "place"))) for some in sets]
    named = list(where)
    for place in set(where):
        same = [i for i, w in enumerate(where) if w == place]
        if len(same) > 1:
            for i, more in zip(same, tell_apart([sets[i] for i in same], ("danger", "goods", "word"))):
                named[i] = f"{place} · {more}" if place else more
    return named


def choices(contracts, pools):
    """The pools a mission gives from, as `(name, [pool, …], contracts)`: several where that depends on the place or the job."""
    sets = collections.defaultdict(list)
    for contract in contracts:
        given = {(tuple(b["BlueprintUUID"] for b in p["PoolContents"]), p.get("Chance", 1)) for p in contract["Blueprints"]}
        sets[tuple(sorted(pools.setdefault(p, len(pools)) for p in sorted(given)))].append(contract)
    sets = sorted(sets.items())
    names = tell_apart([own for _, own in sets]) if len(sets) > 1 else [""]
    return [(name, list(some), own) for name, (some, own) in zip(names, sets)]


def span(values):
    values = [v for v in values if v]
    return [min(values), max(values)] if values else None


def giving(root, known):
    """Every mission, the same one in several places being one, those that give blueprints first; the pools
    they give from, as `(blueprint ids, chance)`; and which missions give which blueprint. `known`: the blueprints
    that count."""
    grouped, called = {}, {}
    for file in sorted((root / "contracts").glob("*.json")):
        contract = load(file)
        if contract.get("NotForRelease") or contract.get("WorkInProgress"):
            continue
        given = [{**p, "PoolContents": [b for b in p.get("PoolContents") or [] if b["BlueprintUUID"] in known]}
                 for p in contract.get("Blueprints") or []]
        contract["Blueprints"] = [p for p in given if p["PoolContents"]]
        kind = (contract.get("MissionType") or {}).get("Name") or ""
        names = titles(contract)
        if not contract.get("Blueprints"):
            said = " ".join([contract.get("Title") or "", contract.get("MissionGiver") or "", contract.get("DebugName") or ""])
            if not names or UNFINISHED.search(said):
                continue
        names = names or ["Bounty" if kind == "Bounty Hunter" else kind or "Contract"]
        rank = (contract.get("MinStanding") or {}).get("Name") or ""
        key = (names[0], giver(contract), "" if UNFINISHED.search(rank) else rank)
        grouped.setdefault(key, []).append(contract)
        called.setdefault(key, dict.fromkeys(names)).update(dict.fromkeys(names))

    missions, pools, by_blueprint = [], {}, collections.defaultdict(dict)
    keys = sorted(grouped, key=lambda k: not any(c.get("Blueprints") for c in grouped[k]))
    for key in keys:
        contracts = grouped[key]
        many = [c for c in contracts if c.get("Blueprints")] or contracts
        kinds = collections.Counter((c.get("MissionType") or {}).get("Name") or "" for c in contracts)
        one = {"title": key[0], "giver": key[1], "rank": key[2], "kind": kinds.most_common(1)[0][0],
               "systems": sorted({s for c in contracts for at in c.get("AvailabilityLocations") or [] for s in system(at.get("Name") or "")})}
        gains = [r.get("Amount") for c in many for r in (c.get("ReputationGained") or [])[:1]]
        ladders = collections.Counter(LADDERS.get(c.get("ReputationScope"), "") for c in contracts if c.get("MinStanding"))
        tokens = [(i["Name"], i.get("Amount") or 1) for c in many for r in c.get("RewardItems") or [] for i in r.get("Items") or [] if "Scrip" in i.get("Name", "")]
        foes = [((c.get("CombatSummary") or {}).get("Total") or {}) for c in many]
        extra = {
            "also": [n for n in called[key] if n != key[0]],
            "ladder": ladders.most_common(1)[0][0] if ladders and key[2] else "",
            "rep": (contracts[0].get("MinStanding") or {}).get("MinReputation"),
            "minutes": span([round(c.get("TimeToComplete") or 0) for c in many]),
            "foes": span([n for f in foes for n in (f.get("Min"), f.get("Max"))]),
            "gains": span(gains),
            "pays": span([(c.get("FixedReward") or {}).get("Amount") for c in many]),
            "scrip": [tokens[0][0], *span([n for _, n in tokens])] if tokens else None,
            "illegal": all(c.get("Illegal") for c in contracts),
            "once": all(c.get("OnceOnly") for c in contracts),
        }
        one.update({k: v for k, v in extra.items() if v})
        mine = choices(many, pools) if many[0].get("Blueprints") else []
        orders, ids = {}, collections.defaultdict(list)
        for contract in contracts:
            choice = next((i for i, (_, _, own) in enumerate(mine) if any(contract is o for o in own)), None)
            wants = json.dumps(order(contract), ensure_ascii=False)
            ids[choice, orders.setdefault(wants, len(orders)) if wants != "[]" else None].append(contract["UUID"][:8])
        if not mine and len(orders) > ORDERS:
            orders, ids = {}, {(None, None): [i for some in ids.values() for i in some]}
        if mine:
            one["choices"] = [[name, some] for name, some, _ in mine]
        if orders:
            one["orders"] = [json.loads(o) for o in orders]
        one["contracts"] = [[choice, wants, " ".join(some)] for (choice, wants), some in ids.items()]
        by_pool = list(pools)
        for _, some, _ in mine:
            for contents, chance in (by_pool[p] for p in some):
                for blueprint in contents:
                    # A pool of 11 of which one is given; the best odds if several contracts share a name.
                    odds = [len(contents), chance]
                    had = by_blueprint[blueprint].get(len(missions))
                    if not had or odds[1] / odds[0] > had[1] / had[0]:
                        by_blueprint[blueprint][len(missions)] = odds
        missions.append(one)
    return missions, list(pools), by_blueprint


def recipe(root_need):
    """The materials: `[part, material, SCU or None, pieces or None, least quality, effects]`. Where the player may
    choose, the first choices are taken and the others named."""
    out = []

    def walk(need, part, effects):
        kind = need["Kind"]
        if kind in ("resource", "item"):
            least = need.get("MinQuality") or 0
            out.append([part, plain(need["Name"]), need.get("QuantityScu"), need.get("Quantity"), least if least > 1 else 0, effects])
            return
        children = need.get("Children") or []
        count = min(need.get("RequiredCount") or len(children), len(children)) if kind == "group" else len(children)
        mine = effects + [e for e in map(effect, need.get("Modifiers") or []) if e]
        for child in children[:count]:
            walk(child, need.get("Name") or part, mine)
    walk(root_need, "", [])
    return out


def effect(modifier):
    """`[name, unit, [quality, value], …]`: what a material's quality does, in straight lines. `%`
    values are a change in per cent, `+` values are added."""
    points = []
    pieces = modifier.get("ValueSegments") or []
    if modifier.get("ValueRangeType") == "linear_integer_additive":
        for p in pieces:
            points += [[p["QualityMin"], p["AdditiveAtStart"]], [p["QualityMax"], p["AdditiveAtEnd"]]]
        return [modifier["Name"], "+", points] if points else None
    if pieces:
        for p in pieces:
            points += [[p["QualityMin"], p["ModifierAtStart"]], [p["QualityMax"], p["ModifierAtEnd"]]]
    elif modifier.get("ModifierRange") and modifier.get("QualityRange"):
        q, m = modifier["QualityRange"], modifier["ModifierRange"]
        points = [[q["Min"], m["AtMinQuality"]], [q["Max"], m["AtMaxQuality"]]]
    points = [[q, round((v - 1) * 100, 1)] for q, v in points]
    return [modifier["Name"], "%", points] if any(v for _, v in points) else None


def rating(root, made):
    """The grade and class of a part of a ship, as its description in the game gives them. (The size in
    there is wrong for some, so that comes from the item itself.)"""
    def texts(value):
        if isinstance(value, str):
            yield value
        elif isinstance(value, (dict, list)):
            for one in value.values() if isinstance(value, dict) else value:
                yield from texts(one)
    item = load(root / "items" / f"{made['Class'].lower()}.json")
    said = next((t for t in texts(item) if re.search(r"^(Class|Grade):", t, re.M)), "")
    found = dict(re.findall(r"^(Class|Grade):[ \xa0]*(\w+)", said, re.M))
    return {k.lower(): v for k, v in found.items()}


def blueprints(root):
    def named(blueprint):
        name = (blueprint["Output"].get("Name") or "").strip()
        return "" if blueprint["Kind"] != "creation" or "PLACEHOLDER" in name or "Test #" in name else name
    called = {b["UUID"]: (named(b), b) for b in load(root / "blueprints.json") if named(b)}
    missions, pools, by_blueprint = giving(root, called)
    found, effects = {}, {}
    for name, blueprint in called.values():
        made = blueprint["Output"]
        size = re.search(r"_s0?(\d+)(?:_|$)", made.get("Class") or "", re.I)
        kind = KINDS.get(made.get("Type") or "", "OTHER")
        if kind == "OTHER" and "Ore Pod" in name:
            kind = "ORE POD"
        personal = made.get("Type") in ("WeaponPersonal", "WeaponAttachment") or "Char_" in (made.get("Type") or "")
        tier = blueprint["Tiers"][0]
        needs = []
        for part, material, scu, pieces, least, changes in recipe(tier["Requirements"]):
            # The same few effects come over and over: kept once.
            numbers = [effects.setdefault(json.dumps(c), len(effects)) for c in changes]
            needs.append([part, material, scu, pieces, least, numbers])
        new = {
            "name": name, "id": made["UUID"], "kind": kind, "size": int(size.group(1)) if size and not personal else None,
            **(rating(root, made) if kind in PARTS else {}),
            "seconds": tier["CraftTimeSeconds"], "needs": needs,
            "start": bool(blueprint["Availability"]["Default"]),
            "event": any("Xenothreat" in p["Key"] for p in blueprint["Availability"]["RewardPools"]),
            "from": [[m, *odds] for m, odds in by_blueprint.get(blueprint["UUID"], {}).items()],
        }
        # Two of one name: the log only gives the name, so the one that missions give is kept.
        if name not in found or len(new["from"]) > len(found[name]["from"]):
            found[name] = new
    # Those to run first: the ones open to beginners with the best odds.
    ranks = ["", "Applicant", "Probationary Guild Member", "Jr. Contractor", "Prospective Associate", "Contractor",
             "Associate", "Sr. Contractor", "Trusted Associate", "Veteran Contractor", "Head Contractor", "Elite Contractor"]
    for one in found.values():
        one["from"].sort(key=lambda f: (ranks.index(missions[f[0]]["rank"]) if missions[f[0]]["rank"] in ranks else 99, -f[2] / f[1]))
    listed = sorted(found.values(), key=lambda b: b["name"].lower())
    # A pool is the blueprints in it, by their place in the list, and how likely one of them is given.
    at = {b["name"]: i for i, b in enumerate(listed)}
    pools = [[chance, *dict.fromkeys(at[called[b][0]] for b in contents)] for contents, chance in pools]
    return missions, pools, listed, [json.loads(e) for e in effects]


def main():
    root, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    said = subprocess.run(["git", "-C", str(root), "log", "-1", "--abbrev=8", "--format=%s|%h"], capture_output=True, text=True, check=True)
    version, commit = said.stdout.strip().split("|")
    lasers, modules, gadgets = gear(root)
    missions, pools, prints, effects = blueprints(root)
    data = {
        "format": 2, "version": version,
        "source": f"StarCitizenWiki/scunpacked-data {commit}",
        "rocks": rocks(root), "lasers": lasers, "modules": modules, "gadgets": gadgets, "miners": miners(root),
        "effects": effects, "missions": missions, "pools": pools, "blueprints": prints,
    }
    # A line for each entry, so a new patch shows as a readable change.
    lines = []
    for key, value in data.items():
        if isinstance(value, list):
            rows = ",\n".join(json.dumps(v, ensure_ascii=False, separators=(",", ":")) for v in value)
            lines.append(f"{json.dumps(key)}:[\n{rows}\n]")
        else:
            lines.append(f"{json.dumps(key)}:{json.dumps(value, ensure_ascii=False)}")
    out.write_text("{\n" + ",\n".join(lines) + "\n}\n", encoding="utf-8")
    print(f"{version}: {len(data['rocks'])} rocks, {len(lasers)} lasers, {len(modules)} modules, {len(gadgets)} gadgets, "
          f"{len(prints)} blueprints, {len(missions)} missions, {sum('choices' in m for m in missions)} of them with blueprints, {out.stat().st_size // 1024} KB")


main()
