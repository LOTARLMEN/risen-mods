"""Build the declarative enum snapshot from a reference and a fresh typed-values census.
No game files are written. Cargo consumes the checked-in JSON and needs neither input source.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re

# These five declarations explicitly denote terminal counts, not selectable game values.
SENTINELS = {
    'gEComment_Count', 'gECrime_Count', 'gEItemCategory_Count',
    'gEReason_Count', 'gESpecies_Count',
}
# Audited independently in shared/rigid_body.h / physics.rs: gravity, six axes, kinematic.
FLAG_MASKS = {'eERigidbody_Flag': 0xff}
# Named "no skill" is a real selectable value, not a terminal count / forced-width marker.
SELECTABLE_SPECIALS = {('gESkill', 'gESkill_None'): 0xffffffff}


def generate(reference_path, census_path):
    raw = reference_path.read_bytes()
    source = raw.decode('utf-8-sig')
    source = re.sub(r'//[^\n]*|/\*.*?\*/', '', source, flags=re.S)
    blocks = list(re.finditer(r'public\s+enum\s+(\w+)(?:\s*:\s*\w+)?\s*\{([^{}]*)\}', source, re.S))
    if len(blocks) != len(re.findall(r'\bpublic\s+enum\b', source)):
        raise ValueError('unsupported enum declaration syntax')
    reference = {}
    for block in blocks:
        name, body = block.groups()
        if name in reference:
            raise ValueError(f'duplicate enum {name}')
        members = []
        for entry in body.split(','):
            if not entry.strip():
                continue
            item = re.fullmatch(r'\s*(\w+)\s*=\s*(0x[0-9A-Fa-f]+|[+-]?\d+)\s*[uUlL]*\s*', entry)
            if not item:
                raise ValueError(f'unsupported enum member: {name}: {entry}')
            label, literal = item.groups()
            value = int(literal, 0)
            if not -(1 << 31) <= value < (1 << 32):
                raise ValueError(f'out-of-range u32 enum value: {name}: {literal}')
            if any(m['name'] == label for m in members):
                raise ValueError(f'duplicate member {label}')
            members.append(dict(name=label, value=value & 0xffffffff, selectable=label not in SENTINELS))
        if not members:
            raise ValueError(f'empty enum {name}')
        reference[name] = members

    census = json.loads(census_path.read_text(encoding='utf-8-sig'))
    if census.get('files', 0) == 0 or not census.get('enum_values'):
        raise ValueError('need a nonempty typed-values census')
    schemas, unresolved = [], []
    for name, counts in sorted(census['enum_values'].items()):
        observed = []
        for value, count in sorted(counts.items(), key=lambda item: int(item[0])):
            value = int(value)
            if not 0 <= value < (1 << 32) or type(count) is not int or count <= 0:
                raise ValueError(f'invalid observed enum value/count: {name}')
            observed.append(dict(value=value, count=count))
        if name not in reference:
            unresolved.append(dict(name=name, observed=observed))
            continue
        for member in reference[name]:
            special = SELECTABLE_SPECIALS.get((name, member['name']))
            if special is not None and member['value'] != special:
                raise ValueError(f"changed selectable special value: {name}: {member['name']}")
            possible_sentinel = member['name'].lower().endswith(('_count', '_max', '_num', '_force_dword', '_forcedword')) or member['value'] == 0xffffffff
            if possible_sentinel and member['name'] not in SENTINELS and special is None:
                raise ValueError(f"review new sentinel policy: {name}: {member['name']}")
        schemas.append(dict(name=name, mask=FLAG_MASKS.get(name), members=reference[name], observed=observed))
    snapshot = dict(
        version=1,
        provenance=dict(reference='RisenEditor Code/Risen FileSystem/REnums.cs',
                        reference_sha256=hashlib.sha256(raw).hexdigest(),
                        game='Steam Risen x64 Rev.2045', corpus_files=census['files']),
        schemas=schemas, unresolved=unresolved,
    )
    return json.dumps(snapshot, ensure_ascii=True, indent=2) + '\n'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=Path, required=True)
    parser.add_argument('--census', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    result = generate(args.reference, args.census)
    if args.check:
        if args.out.read_text(encoding='utf-8') != result:
            raise SystemExit('enum snapshot differs; review the census/reference before regenerating')
    else:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(result, encoding='utf-8', newline='\n')
    snapshot = json.loads(result)
    print(f"{len(snapshot['schemas'])} schemas, {len(snapshot['unresolved'])} unresolved; snapshot {'matches' if args.check else 'written'}")


if __name__ == '__main__':
    main()
