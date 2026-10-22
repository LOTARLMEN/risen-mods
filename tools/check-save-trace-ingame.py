"""Compare one load of an in-game save_trace.log with a compatibility_check --savegame-load-dump.

Usage: python -I tools/check-save-trace-ingame.py TRACE_LOG LOAD_NUMBER MODEL_JSON

Layer by layer and record by record: visit order, GetFileName vs saved key, context presence,
flag/header GUIDs and whether self/parent/creator were findable before each native lookup.
Prints a JSON summary; exit code 1 when any observation contradicts the model.
"""
import json
import re
import sys
from collections import Counter

LAYER = re.compile(r'^layer load=(\d+) #(\d+) (begin|end) file="([^"]*)"(.*)$')
RECORD = re.compile(r'^record load=(\d+) layer=(\d+) #(\d+) flag=(\d) size=\d+ '
                    r'self=(\{[^}]+\})/\d+ self_before=(-?\d) parent=(\{[^}]+\})/\d+ parent_before=(-?\d) '
                    r'creator=(\{[^}]+\})/\d+ creator_before=(-?\d)$')
AFTER = re.compile(r'^after load=(\d+) layer=(\d+) #(\d+) self=(\{[^}]+\})/\d+ visible=(\d)$')
NULL = "{00000000-0000-0000-0000-000000000000}"
# Sources the model expects in the runtime entity map at lookup time.
IN_MAP = {"Project", "SavedEarlier"}


def fields(text):
    return dict(kv.split("=", 1) for kv in text.split())


def parse(path, load):
    layers, records, after = {}, {}, {}
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.rstrip("\n")
        if m := LAYER.match(line):
            if int(m[1]) == load:
                entry = layers.setdefault(int(m[2]), {"file": m[4]})
                entry.update(fields(m[5]))
        elif m := RECORD.match(line):
            if int(m[1]) == load:
                key = (int(m[2]), int(m[3]))
                assert key not in records, key
                records[key] = {"flag": int(m[4]), "self": m[5], "self_before": int(m[6]),
                                "parent": m[7], "parent_before": int(m[8]),
                                "creator": m[9], "creator_before": int(m[10])}
        elif m := AFTER.match(line):
            if int(m[1]) == load:
                after[(int(m[2]), int(m[3]))] = {"self": m[4], "visible": int(m[5])}
    return layers, records, after


def main():
    trace, load, model_path = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    model = json.load(open(model_path, encoding="utf-8"))
    layers, records, after = parse(trace, load)
    problems, stats = [], Counter()
    model_layers = model["layers"]
    # Native visits only SaveGameRelevant sectors; the model keeps the others as skipped steps.
    visited = [(step, l) for step, l in enumerate(model_layers) if l["visit"] != "SectorNotSaveGameRelevant"]
    if sorted(layers) != list(range(1, len(layers) + 1)):
        problems.append("trace layer numbers are not 1..N")
    # SysDynTemp is created at runtime (no SEC/lrent in data); native skips it by name.
    runtime_temp = [n for n, tl in sorted(layers.items())
                    if tl.get("systemp") == "1" and not any("SysDynTemp" in l["spelling"] for l in model_layers)]
    for n in runtime_temp:
        stats["runtime-only SysDynTemp layer"] += 1
        if layers[n].get("block") != "0" or layers[n].get("records") != "0":
            problems.append(f"layer #{n} {layers[n]['file']}: runtime SysDynTemp read a block")
    traced = [n for n in sorted(layers) if n not in runtime_temp]
    if len(visited) != len(traced):
        problems.append(f"model visits {len(visited)} layers, trace {len(traced)}")
    candidates = {c["document"]: c for c in model["candidates"]}
    spelling_cases = []
    step_of = {}
    for n, (step, ml) in zip(traced, visited):
        tl = layers[n]
        step_of[n] = step
        visit = ml["visit"]
        kind = visit if isinstance(visit, str) else next(iter(visit))
        stats[f"layer {kind}"] += 1
        if tl.get("context") != "1":
            problems.append(f"layer #{n} {tl['file']}: no entity context")
        if kind == "Uncertain":
            stats["layer uncertain resolved by trace"] += 1
        if kind == "SysTempLayer":
            if tl.get("systemp") != "1":
                problems.append(f"layer #{n} {tl['file']}: model SysDynTemp, trace systemp={tl.get('systemp')}")
            continue
        if tl.get("systemp") != "0":
            problems.append(f"layer #{n} {tl['file']}: trace systemp, model {kind}")
        if kind == "Read":
            block = visit["Read"]["block"]
            if tl["file"] != block:
                problems.append(f"layer #{n}: GetFileName {tl['file']!r} != saved key {block!r}")
            if tl.get("block") != "1":
                problems.append(f"layer #{n} {block}: model reads block, trace block={tl.get('block')}")
            else:
                stats["GetFileName == saved key"] += 1
        elif kind == "NoSavedBlock" and tl.get("block") != "0":
            problems.append(f"layer #{n} {tl['file']}: model has no block, trace block={tl.get('block')}")
        sec = ml["spelling"] + ".lrent"
        names = candidates.get(ml["document"], {}).get("filenames", [])
        if len(set(names)) > 1:
            stats["layers with several native file name candidates"] += 1
        if tl["file"] == sec:
            stats["GetFileName == SEC spelling + .lrent"] += 1
        elif tl["file"] in names:
            stats["GetFileName == other candidate (VFS spelling)"] += 1
            spelling_cases.append({"layer": n, "file": tl["file"], "sec": sec, "candidates": names})
        else:
            problems.append(f"layer #{n}: GetFileName {tl['file']!r} matches neither SEC {sec!r} nor {names}")

    by_block = {(r["layer"], r["record"]): r for r in model["records"]}
    block_of = {n: (model_layers[s]["visit"] or {}).get("Read", {}).get("block")
                for n, s in step_of.items() if isinstance(model_layers[s]["visit"], dict)}
    seen = set()
    for (n, index), tr in sorted(records.items()):
        block = block_of.get(n)
        mr = by_block.get((block, index))
        if mr is None:
            problems.append(f"trace record layer #{n} #{index}: no model record (block {block})")
            continue
        seen.add((block, index))
        where = f"{block} #{index}"
        for key in ("self", "parent", "creator"):
            if tr[key] != mr[key]:
                problems.append(f"{where}: {key} {tr[key]} != model {mr[key]}")
        if tr["flag"] != mr["flag"]:
            problems.append(f"{where}: flag {tr['flag']} != model {mr['flag']}")
        visits = [v for v in mr["visits"] if v["step"] == step_of[n]]
        if len(visits) != 1:
            problems.append(f"{where}: model has {len(visits)} visits at step {step_of[n]}")
            continue
        v = visits[0]
        outcome = v["outcome"] if isinstance(v["outcome"], str) else next(iter(v["outcome"]))
        stats[f"record {outcome}"] += 1
        # self is looked up for flag=1 only; flag=0 checks it as the spawned ID.
        expect_self = outcome == "Applied"
        if tr["self_before"] != int(expect_self):
            problems.append(f"{where}: self_before={tr['self_before']}, model {outcome}")
        for key, source in (("parent", v["parent"]), ("creator", v["creator"])):
            if tr[key] == NULL:
                if tr[f"{key}_before"] not in (0, -1):
                    problems.append(f"{where}: null {key} found")
                stats[f"{key} null"] += 1
                continue
            found = tr[f"{key}_before"]
            # A template creator is resolved through the template lookup, not the entity map.
            expect = source in IN_MAP or source == "Template"
            stats[f"{key} {source} found={found}"] += 1
            if found != int(expect):
                problems.append(f"{where}: {key} {source} but found={found}")
        if outcome == "Spawned":
            seen_after = after.get((n, index))
            if not seen_after or seen_after["visible"] != 1 or seen_after["self"] != tr["self"]:
                problems.append(f"{where}: spawned GUID not findable after its record ({seen_after})")
            else:
                stats["spawned visible after"] += 1
            if v["outcome"]["Spawned"]["attached"] != (tr["parent_before"] == 1):
                problems.append(f"{where}: attached {v['outcome']['Spawned']['attached']} vs parent_before")
    read_model = {(r["layer"], r["record"]) for r in model["records"]
                  if any(v["step"] in step_of.values() for v in r["visits"])}
    for key in sorted(read_model - seen):
        problems.append(f"model record {key} visited but absent from trace")
    stats["unread blocks (model)"] = len(model["unread_blocks"])
    unselected = sum(1 for s in model["sectors"] if s["save_game_relevant"] and not s["selected_by_world"])
    print(json.dumps({"trace": trace, "load": load, "save": model["save"], "trace_layers": len(layers),
                      "trace_records": len(records), "model_records": len(model["records"]),
                      "relevant_unselected_sectors": unselected, "stats": dict(sorted(stats.items())), "vfs_spelling_cases": spelling_cases,
                      "problems": problems[:200], "problem_count": len(problems)}, indent=2))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
