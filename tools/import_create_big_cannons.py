"""Standalone importer for Create Big Cannons (5.11.7, MC 1.21.1) -> Horizon native mod.
License compliance (Create-Big-Cannons/LICENSE.md):
- Code, data (recipes, loot tables, tags), and lang files: MIT License (Cannoneers of Create).
- Textures, blockstates, and models: CC BY-NC-SA 4.0 -> NOT copied here! Loaded at runtime from
  the official Modrinth jar via [[jar]] in horizon-mod.toml.
Only Horizon data JSONs, thin item-model wrappers (assets/createbigcannons/items/*.json),
MIT lang files, MIT recipes, MIT loot tables, and MIT tags are generated.
"""
import json, shutil
from pathlib import Path

SRC = Path(r"C:\Users\skrdm\Downloads\create mod on horizon\addon-sources\Create-Big-Cannons")
REPO = Path(r"C:\Users\skrdm\Downloads\create mod on horizon\addon-repos\horizon-create-big-cannons")

FLUID_BLOCKS = {"molten_bronze", "molten_cast_iron", "molten_nethersteel", "molten_steel"}

def write_json(path: Path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, indent=2) + "\n", encoding="utf-8")

def normalize_loot(obj):
    if isinstance(obj, dict):
        out = {}
        for k, v in obj.items():
            if k == "condition":
                out["type"] = v
            elif k == "function":
                out["type"] = v
            else:
                out[k] = normalize_loot(v)
        return out
    elif isinstance(obj, list):
        return [normalize_loot(x) for x in obj]
    return obj

def extract_bs_props(bs_obj):
    props = {}
    for k in bs_obj.get("variants", {}):
        if not k:
            continue
        for part in k.split(","):
            if "=" not in part:
                continue
            pk, pv = part.split("=", 1)
            props.setdefault(pk, set()).add(pv)
    for mp in bs_obj.get("multipart", []):
        when = mp.get("when", {})
        def collect(w):
            if isinstance(w, dict):
                for k, v in w.items():
                    if k in ("OR", "AND") and isinstance(v, list):
                        for sub in v:
                            collect(sub)
                    else:
                        for val in str(v).split("|"):
                            props.setdefault(k, set()).add(val)
        collect(when)
    return {k: sorted(v) for k, v in sorted(props.items())}

def build_state_props(raw_props):
    state_props = {}
    defaults = {}
    for k, vals in raw_props.items():
        if set(vals) <= {"true", "false"}:
            state_props[k] = {"type": "boolean"}
            defaults[k] = "false"
        elif all(v.isdigit() for v in vals):
            nums = sorted(int(v) for v in vals)
            state_props[k] = {"type": "enum", "values": [str(n) for n in nums]}
            defaults[k] = str(nums[0])
        else:
            state_props[k] = {"type": "enum", "values": vals}
            if "north" in vals:
                defaults[k] = "north"
            elif "y" in vals:
                defaults[k] = "y"
            else:
                defaults[k] = vals[0]
    return state_props, defaults

def block_props_for(bid: str):
    if "log_" in bid or "mould" in bid:
        return {"map_color": 13, "hardness": 2.0, "explosion_resistance": 3.0, "sounds": "minecraft:wood", "occludes": False}
    if "casting_sand" in bid:
        return {"map_color": 2, "hardness": 0.6, "explosion_resistance": 0.6, "sounds": "minecraft:sand", "occludes": True}
    if "traffic_cone" in bid:
        return {"map_color": 15, "hardness": 0.5, "explosion_resistance": 0.5, "sounds": "minecraft:wool", "occludes": False}
    if bid.endswith("_block"):
        return {"map_color": 6, "hardness": 5.0, "explosion_resistance": 6.0, "requires_tool": True, "sounds": "minecraft:metal", "occludes": True}
    if "nethersteel" in bid:
        return {"map_color": 29, "hardness": 8.0, "explosion_resistance": 12.0, "requires_tool": True, "sounds": "minecraft:netherite_block", "occludes": False}
    if "steel" in bid:
        return {"map_color": 6, "hardness": 6.0, "explosion_resistance": 9.0, "requires_tool": True, "sounds": "minecraft:metal", "occludes": False}
    if "bronze" in bid:
        return {"map_color": 15, "hardness": 4.5, "explosion_resistance": 6.0, "requires_tool": True, "sounds": "minecraft:copper", "occludes": False}
    return {"map_color": 6, "hardness": 3.5, "explosion_resistance": 5.0, "requires_tool": True, "sounds": "minecraft:metal", "occludes": False}

def main():
    # Gather all blockstates & item models from source (read-only metadata inspection)
    bs_files = {}
    for base in [SRC / "src/generated/resources/assets/createbigcannons/blockstates",
                 SRC / "src/main/resources/assets/createbigcannons/blockstates"]:
        if base.exists():
            for f in base.glob("*.json"):
                bs_files[f.stem] = f

    item_models = set()
    for base in [SRC / "src/generated/resources/assets/createbigcannons/models/item",
                 SRC / "src/main/resources/assets/createbigcannons/models/item"]:
        if base.exists():
            for f in base.glob("*.json"):
                item_models.add(f.stem)

    # 1. Generate Horizon block definitions + thin item wrappers
    blocks_done = []
    for bid in sorted(bs_files.keys()):
        if bid in FLUID_BLOCKS:
            continue
        bs_obj = json.loads(bs_files[bid].read_text(encoding="utf-8"))
        raw_props = extract_bs_props(bs_obj)
        state_props, defaults = build_state_props(raw_props)
        bdef = {
            "template": "minecraft:stone",
            "properties": block_props_for(bid),
        }
        if state_props:
            bdef["state_properties"] = state_props
            bdef["default_state"] = defaults
        write_json(REPO / f"data/createbigcannons/horizon/block/{bid}.json", bdef)
        # Item wrapper (points to model inside the Modrinth jar!)
        if bid in item_models:
            write_json(REPO / f"assets/createbigcannons/items/{bid}.json", {
                "model": {"type": "minecraft:model", "model": f"createbigcannons:item/{bid}"}
            })
        blocks_done.append(bid)

    # 2. Generate pure items + thin item wrappers
    pure_items = sorted(item_models - set(bs_files.keys()))
    items_done = []
    for iid in pure_items:
        stack = 1 if any(k in iid for k in ["bucket", "wand", "welder", "ram_rod", "worm", "gas_mask", "inspection_tool"]) else 64
        write_json(REPO / f"data/createbigcannons/horizon/item/{iid}.json", {"max_stack_size": stack})
        write_json(REPO / f"assets/createbigcannons/items/{iid}.json", {
            "model": {"type": "minecraft:model", "model": f"createbigcannons:item/{iid}"}
        })
        items_done.append(iid)

    all_known = set(blocks_done) | set(items_done)

    # 3. Copy MIT lang files (handwritten + generated merged, generated wins on newer keys)
    lang_merged = {}
    for base in [SRC / "src/main/resources/assets/createbigcannons/lang",
                 SRC / "src/generated/resources/assets/createbigcannons/lang"]:
        if not base.exists():
            continue
        for lf in base.glob("*.json"):
            try:
                d = json.loads(lf.read_text(encoding="utf-8"))
                lang_merged.setdefault(lf.name, {}).update(d)
            except Exception:
                pass
    for lname, ldata in lang_merged.items():
        write_json(REPO / f"assets/createbigcannons/lang/{lname}", ldata)

    # 4. Copy MIT loot tables (normalized to Horizon format)
    lt_count = 0
    for base in [SRC / "src/generated/resources/data/createbigcannons/loot_table",
                 SRC / "src/main/resources/data/createbigcannons/loot_table"]:
        if not base.exists():
            continue
        for lf in base.rglob("*.json"):
            try:
                data = normalize_loot(json.loads(lf.read_text(encoding="utf-8")))
                rel = lf.relative_to(base)
                write_json(REPO / "data/createbigcannons/loot_table" / rel, data)
                lt_count += 1
            except Exception:
                pass

    # Ensure every block has a fallback self-drop loot table if missing
    for bid in blocks_done:
        lt_path = REPO / f"data/createbigcannons/loot_table/blocks/{bid}.json"
        if not lt_path.exists():
            write_json(lt_path, {
                "type": "minecraft:block",
                "pools": [{
                    "rolls": 1, "bonus_rolls": 0,
                    "entries": [{"type": "minecraft:item", "name": f"createbigcannons:{bid}"}],
                    "conditions": [{"type": "minecraft:survives_explosion"}]
                }]
            })

    # 5. Copy MIT recipes (skipping unknown custom CBC-only recipe types or missing items)
    ALLOWED_RECIPE_TYPES = {
        "minecraft:crafting_shaped", "minecraft:crafting_shapeless",
        "minecraft:smelting", "minecraft:blasting", "minecraft:stonecutting",
        "create:mixing", "create:compacting", "create:pressing", "create:cutting",
        "create:deploying", "create:filling", "create:emptying", "create:crushing",
        "create:milling", "create:mechanical_crafting", "create:sequenced_assembly",
    }
    rec_count = 0
    for base in [SRC / "src/generated/resources/data/createbigcannons/recipe",
                 SRC / "src/main/resources/data/createbigcannons/recipe"]:
        if not base.exists():
            continue
        for rf in base.rglob("*.json"):
            try:
                data = json.loads(rf.read_text(encoding="utf-8"))
            except Exception:
                continue
            rtype = data.get("type", "")
            if rtype not in ALLOWED_RECIPE_TYPES:
                continue
            data.pop("neoforge:conditions", None)
            # Check result exists
            res = data.get("result")
            if isinstance(res, dict) and res.get("id", "").startswith("createbigcannons:"):
                if res["id"].split(":", 1)[1] not in all_known:
                    continue
            rel = rf.relative_to(base)
            write_json(REPO / "data/createbigcannons/recipe" / rel, data)
            rec_count += 1

    # 6. Copy MIT tags
    tag_count = 0
    for base in [SRC / "src/generated/resources/data/createbigcannons/tags",
                 SRC / "src/main/resources/data/createbigcannons/tags"]:
        if not base.exists():
            continue
        for tf in base.rglob("*.json"):
            try:
                data = json.loads(tf.read_text(encoding="utf-8"))
                rel = tf.relative_to(base)
                write_json(REPO / "data/createbigcannons/tags" / rel, data)
                tag_count += 1
            except Exception:
                pass

    # 7. Build Creative Tab (all blocks with item models + all pure items, curated order)
    priority = [
        "cannon_mount", "fixed_cannon_mount", "yaw_controller", "cannon_carriage",
        "cannon_loader", "ram_head", "worm_head", "cannon_drill", "cannon_builder",
        "cast_iron_sliding_breech", "cast_iron_quickfiring_breech", "cast_iron_cannon_chamber", "cast_iron_cannon_barrel", "cast_iron_cannon_end",
        "bronze_sliding_breech", "bronze_quickfiring_breech", "bronze_cannon_chamber", "bronze_cannon_barrel", "bronze_cannon_end",
        "steel_sliding_breech", "steel_quickfiring_breech", "steel_screw_breech", "steel_cannon_chamber", "steel_cannon_barrel",
        "nethersteel_screw_breech", "nethersteel_cannon_chamber", "nethersteel_cannon_barrel",
        "wrought_iron_cannon_chamber", "wrought_iron_cannon_end", "log_cannon_chamber", "log_cannon_end",
        "cast_iron_autocannon_breech", "cast_iron_autocannon_recoil_spring", "cast_iron_autocannon_barrel",
        "bronze_autocannon_breech", "bronze_autocannon_recoil_spring", "bronze_autocannon_barrel",
        "steel_autocannon_breech", "steel_autocannon_recoil_spring", "steel_autocannon_barrel",
        "autocannon_ammo_container", "creative_autocannon_ammo_container",
        "powder_charge", "big_cartridge", "solid_shot", "ap_shot", "he_shell", "ap_shell", "shrapnel_shell", "smoke_shell", "fluid_shell", "mortar_stone", "bag_of_grapeshot", "drop_mortar_shell",
        "ap_autocannon_round", "flak_autocannon_round", "machine_gun_round", "filled_autocannon_cartridge",
        "impact_fuze", "timed_fuze", "proximity_fuze", "delayed_impact_fuze",
        "ram_rod", "worm", "cannon_welder", "cannon_crafting_wand", "gas_mask", "traffic_cone",
    ]
    tab_items = []
    seen = set()
    for name in priority + [b for b in blocks_done if b in item_models] + items_done:
        if name in all_known and (name in item_models) and name not in seen:
            tab_items.append(f"createbigcannons:{name}")
            seen.add(name)
    write_json(REPO / "data/createbigcannons/horizon/creative_tab/createbigcannons.json", {
        "title": "itemGroup.createbigcannons.base",
        "icon": "createbigcannons:cast_iron_cannon_barrel",
        "items": tab_items,
    })

    print(f"CBC imported: blocks={len(blocks_done)}, pure_items={len(items_done)}, lang={len(lang_merged)}, loot={lt_count}, recipes={rec_count}, tags={tag_count}, tab={len(tab_items)}")

if __name__ == "__main__":
    main()
