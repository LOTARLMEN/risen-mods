"""Read-only Rev.2045 WaterZone value domains for OpenSpec 2.2h step 3a (rules R3-R5).

R4: every stock OnContact name must be registered exactly in the Script_Game ScriptInit Script table
(tools/check-gameplay-routine-consumers.py `registrations`) without a case-fold twin, and equal
risen-formats `water_zone::ALLOWED_CONTACT_SCRIPTS`. R3/R5: `ALLOWED_MATERIALS` and the names of
`EMITTER_TEMPLATES` are the stock values; `--stock <water_zone_value_domain report>` proves that
against the mounted corpus (and that every R5 GUID resolves to its named template).
Evidence only, not an edit authorization.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy

STOCK_CONTACT_SCRIPTS = ['OnTouchLava']
STOCK_MATERIALS = ['fog', 'lava', 'water']
STOCK_TEMPLATES = ['VFX_EMT_Col_Player_Fog_01', 'VFX_EMT_Water_Col_01']


def rust_constants(root):
    text = (root / 'rust/risen-formats/src/property_sets/water_zone.rs').read_text()

    def names(const):
        m = re.search(rf'pub const {const}: \[.*?; (\d+)\] =\s*\[(.*?)\];\n', text, re.S)
        found = re.findall(r'"([^"]*)"', m[2])
        assert int(m[1]) == len(found), const
        return found
    return dict(contact=names('ALLOWED_CONTACT_SCRIPTS'), materials=names('ALLOWED_MATERIALS'),
                templates=names('EMITTER_TEMPLATES'))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--stock', type=Path, help='water_zone_value_domain JSON report')
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    routine = runpy.run_path(str(root / 'tools/check-gameplay-routine-consumers.py'))
    domain = runpy.run_path(str(root / 'tools/check-gameplay-map-domain.py'))
    script = pe_type(str(args.game / 'bin/scripts/Script_Game.dll'))
    assert hashlib.sha256(script.d).hexdigest() == domain['SCRIPT_GAME_SHA']

    tables, calls = routine['registrations'](script, domain['GETTER'])
    registered = tables['Script']
    assert len(registered) == 1238 and sum(map(len, tables.values())) == calls, (len(registered), calls)
    folded = {}
    for name in registered:
        assert name == name.strip(), name
        folded.setdefault(name.lower(), []).append(name)
    allowed = sorted(n for n in STOCK_CONTACT_SCRIPTS if n in registered)
    assert allowed == STOCK_CONTACT_SCRIPTS, 'a stock OnContact script is not registered'
    assert all(len(folded[n.lower()]) == 1 for n in allowed), allowed
    rust = rust_constants(root)
    assert rust == dict(contact=allowed, materials=STOCK_MATERIALS, templates=STOCK_TEMPLATES), rust
    corpus = None
    if args.stock:
        corpus = json.loads(args.stock.read_text(encoding='utf-8'))
        assert sorted(corpus['stock_contact_scripts']) == STOCK_CONTACT_SCRIPTS
        assert sorted(corpus['stock_materials']) == STOCK_MATERIALS
        assert sorted(corpus['emitter_templates']) == STOCK_TEMPLATES
        assert all(v.split(' ')[0] == k for k, v in corpus['emitter_templates'].items())
        assert corpus['outside_domain'] == {}, corpus['outside_domain']

    report = dict(module_sha256={'scripts/Script_Game.dll': domain['SCRIPT_GAME_SHA']},
                  script_table=len(registered), allowed_contact_scripts=allowed,
                  materials=STOCK_MATERIALS, emitter_templates=STOCK_TEMPLATES,
                  stock_matches_corpus=corpus is not None,
                  summary=f'WaterZone domain: OnContact {allowed} registered exactly among '
                          f'{len(registered)} Script names; materials {STOCK_MATERIALS} and '
                          f'emitter templates {STOCK_TEMPLATES} match water_zone constants' +
                          ('; all equal the mounted corpus, no stock value outside' if corpus else ''))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
