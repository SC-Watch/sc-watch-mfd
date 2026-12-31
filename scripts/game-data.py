#!/usr/bin/env python3
"""Makes data/game-data.json, the facts behind the MINING and BLUEPRINTS pages, from the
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


def system(name):
    if name.startswith("Region"):
        return ["PYRO"]
    return [s for s in ("STANTON", "PYRO", "NYX") if s.capitalize() in name]


def title(contract):
    text = contract.get("Title") or ""
    kind = (contract.get("MissionType") or {}).get("Name") or "Contract"
    names = {"TargetName": "a target", "Location": "a site", "Ship": "a ship", "Objects": "a site"}
    text = re.sub(r"~mission\((\w+)[^)]*\)", lambda m: names.get(m.group(1), "…"), text).strip()
    text = re.sub(r"\s+", " ", re.sub(r"<[^>]*>", "", text))
    text = text[:1].upper() + text[1:]
    return text if re.search(r"\w{3}", text) else kind


def giver(contract):
    """Who gives it. Some name one only once the mission is there."""
    name = contract.get("MissionGiver") or ""
    return "" if "~mission" in name else name


def giving(root):
    """Which missions give which blueprint. The same mission in several places is one."""
    missions, by_blueprint = {}, collections.defaultdict(dict)
    for file in sorted((root / "contracts").glob("*.json")):
        contract = load(file)
        if contract.get("NotForRelease") or contract.get("WorkInProgress"):
            continue
        for pool in contract.get("Blueprints") or []:
            contents = pool.get("PoolContents") or []
            key = (title(contract), giver(contract), (contract.get("MinStanding") or {}).get("Name") or "")
            where = missions.setdefault(key, [len(missions), set()])
            for at in contract.get("AvailabilityLocations") or []:
                where[1].update(system(at.get("Name") or ""))
            for blueprint in contents:
                # A pool of 11 of which one is given; the best odds if several contracts share a name.
                odds = [len(contents), pool.get("Chance", 1)]
                had = by_blueprint[blueprint["BlueprintUUID"]].get(where[0])
                if not had or odds[1] / odds[0] > had[1] / had[0]:
                    by_blueprint[blueprint["BlueprintUUID"]][where[0]] = odds
    listed = [[t, g, r, sorted(where)] for (t, g, r), (_, where) in sorted(missions.items(), key=lambda i: i[1][0])]
    return listed, by_blueprint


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
    missions, by_blueprint = giving(root)
    found, effects = {}, {}
    for blueprint in load(root / "blueprints.json"):
        made = blueprint["Output"]
        name = (made.get("Name") or "").strip()
        if blueprint["Kind"] != "creation" or not name or "PLACEHOLDER" in name or "Test #" in name:
            continue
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
        one["from"].sort(key=lambda f: (ranks.index(missions[f[0]][2]) if missions[f[0]][2] in ranks else 99, -f[2] / f[1]))
    return missions, sorted(found.values(), key=lambda b: b["name"].lower()), [json.loads(e) for e in effects]


def main():
    root, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    said = subprocess.run(["git", "-C", str(root), "log", "-1", "--abbrev=8", "--format=%s|%h"], capture_output=True, text=True, check=True)
    version, commit = said.stdout.strip().split("|")
    lasers, modules, gadgets = gear(root)
    missions, prints, effects = blueprints(root)
    data = {
        "format": 1, "version": version,
        "source": f"StarCitizenWiki/scunpacked-data {commit}",
        "rocks": rocks(root), "lasers": lasers, "modules": modules, "gadgets": gadgets, "miners": miners(root),
        "effects": effects, "missions": missions, "blueprints": prints,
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
          f"{len(prints)} blueprints, {len(missions)} missions, {out.stat().st_size // 1024} KB")


main()
