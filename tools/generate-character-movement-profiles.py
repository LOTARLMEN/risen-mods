"""Freeze complete current/fresh movement tuples from the reviewed owner survey.

This is an offline donor allowlist, not independent per-field numeric domains.
"""
import argparse
import json
from pathlib import Path
import re
import struct


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    source = (root / 'rust/risen-formats/src/property_sets/character_movement.rs').read_text()
    fields = re.findall(r'"([^"]+)"', source.split('const CURRENT: &[&str] = &[', 1)[1].split('];', 1)[0])
    assert len(fields) == 58 and len(set(fields)) == 58
    survey = json.loads(args.survey.read_text())
    profiles = []
    for family in survey['current_fresh_families']:
        for speed_key, observation in family['speeds'].items():
            values = {}
            for name, raw in family['preserved_fields'].items():
                parts = re.findall(r'\b[0-9a-f]{2}\b', raw)
                assert raw == '[' + ', '.join(parts) + ']'
                values[name] = ''.join(parts)
            for name, value in re.findall(r'(\w+)=Float\(([^)]+)\)', speed_key):
                assert name in ('ForwardSpeedMax', 'StrafeSpeedMax', 'BackwardSpeedMax')
                values[name] = struct.pack('<f', float(value)).hex()
            assert set(values) == set(fields)
            profiles.append(dict(values=[values[name] for name in fields],
                                 owners=observation['owners'], sample=observation['sample']))
    profiles.sort(key=lambda p: p['values'])
    assert len(profiles) == 22 and len({tuple(p['values']) for p in profiles}) == 22
    assert sum(p['owners'] for p in profiles) == survey['current_fresh_owners'] == 2565
    out = dict(version=1, class_version=79,
               provenance='Effective mounted Rev.2045 current/fresh owner survey; notes/gameplay-character-movement-review.md. Exact full scalar tuples only, not marginal numeric domains or runtime proof.',
               fields=fields, profiles=profiles)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(out, indent=2) + '\n')
    print(f'{len(profiles)} complete profiles / {len(fields)} fields')


if __name__ == '__main__':
    main()
