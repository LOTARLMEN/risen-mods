"""Read-only Rev.2045 Projectile2 script domain for OpenSpec 2.2g step 3a (rule R4).

Per role (ShootScript, OnIntersectScript, OnHitScript) the allowed names are the stock names that the
Script_Game ScriptInit Script table registers (tools/check-gameplay-routine-consumers.py
`registrations`), compared with risen-formats `projectile::ALLOWED_*_SCRIPTS`; `--print-rust` prints
the generated constants instead. Stock names come from check-gameplay-projectile-consumers.py
STOCK_SCRIPTS; `--stock <projectile_value_domain report>` proves they equal the mounted corpus.
Evidence only, not an edit authorization.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy

ROLES = {'ShootScript': 'ALLOWED_SHOOT_SCRIPTS', 'OnIntersectScript': 'ALLOWED_INTERSECT_SCRIPTS',
         'OnHitScript': 'ALLOWED_HIT_SCRIPTS'}


def rust_allowed(root):
    text = (root / 'rust/risen-formats/src/property_sets/projectile.rs').read_text()
    result = {}
    for role, const in ROLES.items():
        m = re.search(rf'pub const {const}: \[&str; (\d+)\] =\s*\[(.*?)\];', text, re.S)
        names = re.findall(r'"([^"]*)"', m[2])
        assert int(m[1]) == len(names), const
        result[role] = names
    return result


def rust_block(allowed):
    blocks = []
    for role, const in ROLES.items():
        rows = ''.join(f'    "{n}",\n' for n in allowed[role])
        blocks.append(f'pub const {const}: [&str; {len(allowed[role])}] = [\n{rows}];')
    return '\n'.join(blocks)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path)
    parser.add_argument('--stock', type=Path, help='projectile_value_domain JSON report')
    parser.add_argument('--print-rust', action='store_true')
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    routine = runpy.run_path(str(root / 'tools/check-gameplay-routine-consumers.py'))
    domain = runpy.run_path(str(root / 'tools/check-gameplay-map-domain.py'))
    stock = runpy.run_path(str(root / 'tools/check-gameplay-projectile-consumers.py'))['STOCK_SCRIPTS']
    script = pe_type(str(args.game / 'bin/scripts/Script_Game.dll'))
    assert hashlib.sha256(script.d).hexdigest() == domain['SCRIPT_GAME_SHA']

    tables, calls = routine['registrations'](script, domain['GETTER'])
    registered = tables['Script']
    assert len(registered) == 1238 and sum(map(len, tables.values())) == calls, (len(registered), calls)
    # QueryScript compares exactly after trimming: no case or whitespace variant may collide.
    folded = {}
    for name in registered:
        assert name == name.strip(), name
        folded.setdefault(name.lower(), []).append(name)
    allowed = {role: sorted(n for n in stock[role] if n in registered) for role in ROLES}
    refused = {role: sorted(n for n in stock[role] if n not in registered) for role in ROLES}
    for role, names in allowed.items():
        assert all(len(folded[n.lower()]) == 1 for n in names), (role, names)
    # Unregistered stock names are only the legacy Fireball event template's three scripts.
    assert refused == {'ShootScript': ['Fireball_Shoot'], 'OnIntersectScript': ['Fireball_OnIntersect'],
                       'OnHitScript': ['Fireball_OnHit']}, refused
    if args.print_rust:
        print(rust_block(allowed))
        return
    assert args.out, '--out is required without --print-rust'
    assert rust_allowed(root) == allowed, 'projectile::ALLOWED_*_SCRIPTS differ from Script_Game'
    corpus = None
    if args.stock:
        corpus = json.loads(args.stock.read_text(encoding='utf-8'))['stock_scripts']
        assert {r: sorted(corpus[r]) for r in ROLES} == {r: sorted(stock[r]) for r in ROLES}, \
            'STOCK_SCRIPTS differ from the mounted corpus'

    report = dict(module_sha256={'scripts/Script_Game.dll': domain['SCRIPT_GAME_SHA']},
                  script_table=len(registered), allowed=allowed, refused_stock=refused,
                  stock_matches_corpus=corpus is not None,
                  summary='Projectile2 domain: allowed ' +
                          ', '.join(f'{r} {len(allowed[r])}' for r in ROLES) +
                          f' of {len(registered)} registered Script names match '
                          'projectile::ALLOWED_*_SCRIPTS; 3 unregistered stock names refused' +
                          ('; stock names equal the mounted corpus' if corpus else ''))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
