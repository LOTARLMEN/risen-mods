"""Read-only Rev.2045 Projectile2 consumers: flight path selection, shot/hit/intersect scripts, sweep,
pivots, spinning, runtime DistanceToImpact, script wrappers and stock script registration; bounded
scans, not full CFG."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct

# Stock script proxy values (step 1 survey) checked against the Script_Game ScriptInit table.
STOCK_SCRIPTS = {
    'ShootScript': ['Fireball_Shoot', 'OnShoot_Base'],
    'OnIntersectScript': ['Fireball_OnIntersect', 'OnIntersect_Arrow', 'OnIntersect_Base',
                          'OnIntersect_Magic'],
    'OnHitScript': ['Arrow_OnHit', 'Fireball_OnHit', 'OnGnomeProjectileHit', 'OnHitFireball_S0',
                    'OnHitFireball_S1', 'OnHitFireball_S2', 'OnHitFrost_S0', 'OnHitFrost_S1',
                    'OnHitFrost_S2', 'OnHitTitanLaserBeam', 'OnHitTitanProjectile',
                    'OnHitTitanProjectileStone', 'OnHit_Missile'],
}
RUN_SCRIPT = 'Engine.dll!??ReCScriptProxyScript@@QEBA_JPEAVeCEntity@@0_J@Z'
VALID = 'Engine.dll!?IsScriptValid@eCScriptProxy@@QEBA_NXZ'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    h = runpy.run_path(str(root / 'tools/check-gameplay-damage-door-consumers.py'))
    routine = runpy.run_path(str(root / 'tools/check-gameplay-routine-consumers.py'))
    domain = runpy.run_path(str(root / 'tools/check-gameplay-map-domain.py'))
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {n: catalogue['module_sha256'][n] for n in ('Game.dll', 'Engine.dll')}
    hashes.update({'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
                   'scripts/Script_Game.dll': domain['SCRIPT_GAME_SHA']})
    modules = {n: PE(str(args.game / 'bin' / n)) for n in hashes}
    for n, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[n], n
    game = modules['Game.dll']
    sites = []

    def raw(rva, count):
        offset = game.off(rva)
        assert offset is not None, hex(rva)
        return game.d[offset:offset + count]

    def check(rva, code, meaning):
        assert raw(rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(rva), meaning)
        sites.append(dict(rva=hex(rva), bytes=code, meaning=meaning))

    def imported(rva, symbol):
        check(rva, 'ff15', symbol)
        target = rva + 6 + struct.unpack('<i', raw(rva + 2, 4))[0]
        assert game.iat[target] == symbol, (hex(rva), game.iat[target])

    def call(rva, target, meaning):
        check(rva, 'e8', meaning)
        assert rva + 5 + struct.unpack('<i', raw(rva + 1, 4))[0] == target, (hex(rva), meaning)

    # Shoot 0x954170: FlightPathType value (+0x38 in the container at +0x30) selects Ballistic
    # (+0x40) or Seeking (+0x58); any other value returns without shooting.
    check(0x95418d, '8b4938', 'Shoot reads FlightPathType value (+0x38)')
    check(0x954190, '85c9740e83f9010f85a70100008d4157eb05b840000000',
          'type 0 -> +0x40 Ballistic, 1 -> +0x58 Seeking, other -> no shot')
    check(0x9541d5, 'f30f105620', 'velocity = forward * StartVelocity (+0x20)')
    check(0x954224, 'f30f105624', 'start position moved along forward by PivotOffset (+0x24)')
    check(0x9542ac, '488d8e80000000', 'ShootScript (+0x80) proxy')
    imported(0x9542bc, RUN_SCRIPT)
    check(0x9542c2, '488b46784885c0743d8378f8007e37', 'ShootEffect (+0x78) started only when nonempty')
    check(0x954310, '0f57c00f2f4624488b5c2470', 'negative PivotOffset ...')
    call(0x954329, 0x9535a0, '... re-traces the pivot gap with CheckFlightPath')

    # ProcessSubStep: EnableSweepTest (+0x70) picks the sweep or the ray check.
    check(0x95393f, '807b70004c8bc7488bd6488bcb7407e87df9ffffeb05e846fcffff',
          'EnableSweepTest true -> CheckFlightPathSweep, false -> CheckFlightPath')
    check(0x953423, 'f30f105374', 'sweep radius SweepTestRadius (+0x74)')
    # DistanceToImpact (+0xb0, registered "Not for editing") is runtime state.
    check(0x9535e2, 'f30f108fb0000000488d542440f30f5cc8488d4c2458f30f118fb0000000',
          'CheckFlightPath decrements DistanceToImpact by the step length')
    check(0x953747, 'c781b000000000000000', 'FindPointOfImpact resets DistanceToImpact to 0')

    # Ray filter 0x953b90: OnIntersectScript (+0x90) decides; absent/unregistered -> hit accepted.
    check(0x95364a, '4c8d053f050000', 'CheckFlightPath installs filter 0x953b90')
    assert 0x953651 + 0x53f == 0x953b90
    check(0x953c24, '488d8e90000000', 'filter tests OnIntersectScript (+0x90)')
    imported(0x953c30, VALID)
    check(0x953c36, '3c01754b', 'invalid script -> accept')
    check(0x953c85, 'b001', 'accept result')
    # CallHitScript: OnHitScript (+0xa0) runs only if valid; otherwise the projectile stops at
    # the impact point and deactivates.
    check(0x953044, '488d8ba0000000', 'CallHitScript tests OnHitScript (+0xa0)')
    imported(0x95304b, VALID)
    check(0x95305b, '3c017532', 'invalid hit script -> stop at impact and deactivate')
    check(0x95306e, '488d8ba0000000', 'valid hit script is tail-called')
    check(0x95308a, '48ff25', 'tail call')
    assert game.iat[0x953091 + struct.unpack('<i', raw(0x95308d, 4))[0]] == RUN_SCRIPT
    call(0x9536fb, 0x952eb0, 'CheckFlightPath hit -> CallHitScript')
    check(0x954028, 'f30f105728', 'AttachToBone offsets by PivotStuckOffset (+0x28)')
    check(0x953a42, '80bbb400000000', 'OnProcess: EnableSpining (+0xb4) false -> LookAt velocity')
    check(0x953ad4, '80bbb400000001', 'OnProcess: EnableSpining true ...')
    check(0x953af7, '488d8bb8000000', '... rotates by SpiningSpeed (+0xb8) * frame time')

    # Defaults and runtime-only state.
    check(0x954374, 'c743200000a041c743740000f041c683b400000000',
          'PostInitializeProperties: StartVelocity 20, SweepTestRadius 30, EnableSpining false')
    check(0x9529b4, '488d4b0833d2ff15e0831600',
          'Seeking PostInitializeProperties clears TargetEntity (authored target discarded)')
    check(0x952a0c, 'ff1506841600488bd84885c00f844c010000', 'Seeking move tolerates a missing target')
    check(0x952be0, 'c20000', 'GetDependencies reports nothing (effect/scripts not dependencies)')

    lookups = {n: h['lookups'](p, 70, 128, 256) for n, p in modules.items()}
    counts = {n: len(v) for n, v in lookups.items()}
    assert counts == {'Game.dll': 0, 'Engine.dll': 0, 'Script.dll': 60, 'scripts/Script_Game.dll': 0}, counts
    script_lookups = sorted({s['nearest_export'] for s in lookups['Script.dll']})
    assert all('PSProjectile' in s for s in script_lookups), script_lookups
    unchecked = sum(s['post_test_offset'] is None for s in lookups['Script.dll'])

    calls = {n: h['imported_calls'](p, ['PSProjectile', 'gCProjectile2_PS', 'gCFlightPath'])
             for n, p in modules.items() if n != 'Game.dll'}
    assert not calls['Engine.dll']['imports']
    script_game = calls['scripts/Script_Game.dll']
    functions = sorted(f.split('@@')[0].lstrip('?') for f in script_game['calls'])
    setters = sorted({s.split('!')[-1].split('@PSProjectile')[0].replace('??4Property', '')
                      for g in script_game['calls'].values() for s in g if '??4Property' in s})
    assert setters == ['BallisticGravity', 'BallisticVelocityLoss', 'DistanceToImpact',
                       'StartVelocity'], setters

    tables, total = routine['registrations'](modules['scripts/Script_Game.dll'], domain['GETTER'])
    registered = tables['Script']
    assert len(registered) == 1238 and sum(map(len, tables.values())) == total
    scripts = {field: {name: name in registered for name in names}
               for field, names in STOCK_SCRIPTS.items()}

    report = dict(module_sha256=hashes, sites=sites,
                  lookups=dict(counts=counts, script_wrappers=script_lookups, unchecked=unchecked),
                  script_dll=dict(imports=len(calls['Script.dll']['imports']),
                                  wrappers=len(calls['Script.dll']['calls'])),
                  script_game=dict(imports=len(script_game['imports']), functions=functions,
                                   runtime_setters=setters),
                  stock_scripts=scripts,
                  summary=f'Projectile2 consumers: {len(sites)} sites; lookups Script.dll 60, other 0; '
                          f'Script_Game {len(functions)} functions, setters {", ".join(setters)}; '
                          f'unregistered stock scripts '
                          f'{sum(not v for s in scripts.values() for v in s.values())}')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
