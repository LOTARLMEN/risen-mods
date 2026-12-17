"""Check Rev.2045 quest-map marker consumers and the Hlp_Story Label preview."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct


ROOT = Path(__file__).resolve().parents[1]
FAMILY = 'data/common/templates/navigation/ai_helpers/hlp_story.tple#1'
CLASSES = 'gCAIHelper_Label_PS,gCAIHelper_FreePoint_PS,gCMapInfo_PS'
WORLDS = {
    'data/common/projects/world/world.wrl': 163,
    'data/common/projects/testlevel/testlevel.wrl': 6,
}
SPANS = {
    'Game.dll': (
        (0x99f895, '498db658010000', 'Read the quest actor list'),
        (0x99f915, 'ff1575be1100', 'GetEntityName@eCEntityStringProxy'),
        (0x99f928, '488b0e8b540f2085d2742183fa01', 'Select the quest overlay from the actor role'),
        (0x99f9bf, 'ff15d3bd1100', 'SetEntity@eCEntityStringProxy'),
        (0x99fce0, '3951287e254863ca48c1e1054883c10848034820', 'Select indexed marker proxy'),
        (0x99fcf4, 'ff1536ba1100', 'GetEntity@eCEntityStringProxy'),
        (0x8741b7, 'ff1573752400', 'GetEntity@eCEntityStringProxy'),
        (0x8741c9, 'ba24000000488bc8ff15016d24004885c0740d83b8c00000000c',
         'Check the interaction set for a hidden marker'),
        (0x8741e9, 'ba67000000498bceff15e16c2400488d48204885c07504488d4f50',
         'Select the owner MapInfo bitmap or the map fallback'),
        (0x84d1be, 'ba67000000488bcdff150cdd2600488d48204885c07504488d4f50',
         'Quest log selects the owner MapInfo bitmap or the map fallback'),
        (0x99fe43, 'ff15e7b81100', 'GetEntity@eCEntityStringProxy'),
        (0x99fe7d, 'ba67000000488bcfff154db011004885c074060fb67840eb034032ff',
         'Read MapInfo CalcRotation or use false'),
        (0x99fe9c, 'ff15deae1100', 'GetWorldPosition@eCGeometryEntity'),
        (0x99feb1, 'f30f1010f30f5cebf30f106008f30f5ce3f30f5c5358f30f5c4358f30f5ee5f30f5ed0',
         'Normalize the owner X/Z coordinates using the map bounds'),
    ),
    'Engine.dll': (
        (0x6b1e80, 'e90b000000', 'Const proxy forwards to the name resolver'),
        (0x6b1ecb, '488d5708488d4838e8a888b6ff', 'Look up the proxy name in the scene name map'),
        (0x6b1edd, '3958187477488b4010488b184885db', 'Read the first scene match'),
        (0x697b44, '4883c138e8332cb8ff', 'GetEntityByName uses the same scene name map'),
    ),
}


def check_native(game):
    pe_type = runpy.run_path(str(ROOT / 'tools/pe_disasm.py'))['PE']
    catalogue = ROOT / 'rust/risen-formats/data/property-set-types-rev2045.json'
    hashes = json.loads(catalogue.read_bytes())['module_sha256']
    sites = []
    for name, spans in SPANS.items():
        pe = pe_type(str(game / 'bin' / name))
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
        for rva, signature, use in spans:
            offset = pe.off(rva)
            code = bytes.fromhex(signature)
            assert pe.d[offset:offset + len(code)] == code, (name, hex(rva), use)
            if code.startswith(b'\xff\x15'):
                slot = rva + 6 + struct.unpack_from('<i', code, 2)[0]
                assert use in pe.iat[slot], (name, hex(rva), pe.iat[slot])
            sites.append(dict(module=name, rva=hex(rva), bytes=signature, use=use))
    return sites


def check_owners(report):
    assert report['files'] == 3092 and not report['registry_gaps']
    family = report['label_presence']['removal_families'][FAMILY]
    owners = set(family['owners'][CLASSES])
    markers = family['map_markers']
    assert len(owners) == family['unchanged_bounds'] == 170 and owners == set(markers)
    assert len(family['documents']) == 29
    assert sum(family['documents'].values()) == 39 + 169 * 33
    assert not family['other_guid_refs'] and not family['incoming_name_refs']
    assert not family['unknown_namespace_refs'] and not family['template_aliases']
    assert not family['cache_interactions']
    assert sorted(family['cache_free_points'].values()) == sorted(WORLDS.values())
    assert family['selected_worlds'] == {world + '/selectedtrue': n for world, n in WORLDS.items()}
    assert len({(m['guid'], m['metadata']) for m in markers.values()}) == len(markers)
    assert markers[FAMILY]['world_pose'] is None and not markers[FAMILY]['selected_name_matches']
    match_counts = Counter()
    world_counts = Counter()
    ambiguous_names = {}
    names_by_world = {world: set() for world in WORLDS}
    for owner, marker in markers.items():
        assert marker['map_image'] == 'map_overlay_target_default'
        assert marker['tool_tip'] == '' and marker['calc_rotation'] is False
        if owner == FAMILY:
            continue
        assert len(marker['world_pose']) == 16 and marker['name'], owner
        [(world, matches)] = marker['selected_name_matches'].items()
        assert world in WORLDS and owner in matches, (world, matches, owner)
        world_counts[world] += 1
        names_by_world[world].add(marker['name'])
        match_counts[len(matches)] += 1
        if len(matches) > 1:
            ambiguous_names[owner] = dict(name=marker['name'], world=world, matches=matches)
    assert world_counts == WORLDS
    assert match_counts == {1: 164, 5: 5}
    assert {marker['name'] for marker in ambiguous_names.values()} == {'Hlp_Story_RupertParty_04a'}
    quests = report['label_presence']['story_quests']
    assert quests['quests'] == 370 and quests['actors'] == 386
    assert quests['sha256'] == 'a80638e5f3eb4de2f73714b860777db808abd56c958b0761e9c6cefbe2283782'
    actors = [actor for group in quests['story_actors'].values() for actor in group]
    assert len(quests['story_actors']) == 18 and len(actors) == 26
    assert all(actor['role'] == 1 for actor in actors)
    actor_names = {actor['name'] for actor in actors}
    destination_names = set(quests['story_destinations'].values())
    assert len(quests['story_destinations']) == 35
    assert len(actor_names) == 21 and len(destination_names) == 32
    assert (actor_names | destination_names) <= set.union(*names_by_world.values())
    assert 'Hlp_Story_RupertParty_04a' not in (actor_names | destination_names)
    return dict(
        layer_instances=sum(world_counts.values()),
        documents=family['documents'],
        match_counts=match_counts,
        ambiguous_names=ambiguous_names,
        authored_quest_bindings=quests,
        actor_names_by_world={world: len(names & actor_names) for world, names in names_by_world.items()},
        destination_names_by_world={world: len(names & destination_names) for world, names in names_by_world.items()},
        markers=markers,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--owners', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    sites = check_native(args.game)
    mounted = check_owners(json.loads(args.owners.read_bytes()))
    args.out.write_text(json.dumps(dict(sites=sites, mounted=mounted), indent=2) + '\n', encoding='utf-8')
    print(f"Hlp_Story: {len(sites)} native spans, {mounted['layer_instances']} layer instances, "
          f"{len(mounted['documents'])} reversible documents, "
          f"{len(mounted['ambiguous_names'])} owners with multiple selected name matches")


if __name__ == '__main__':
    main()
