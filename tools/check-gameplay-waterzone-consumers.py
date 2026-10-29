"""Read-only Rev.2045 WaterZone consumers: navigation registration, DetectWaterContact sub-zone tests and
OnContact, wade movement, melee water hits, emitter respawn, script water effects and editor-only
sub-zone construction; bounded scans, not full CFG."""
import argparse
import bisect
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

RUN_SCRIPT = 'Engine.dll!??ReCScriptProxyScript@@QEBA_JPEAVeCEntity@@0_J@Z'
VALID = 'Engine.dll!?IsValid@eCScriptProxy@@QEBA_NXZ'
SPAWN = 0x999d00
CURRENT_WORLD = 0x99a530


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
    game, script, script_game = modules['Game.dll'], modules['Script.dll'], modules['scripts/Script_Game.dll']
    sites = []

    def raw(pe, rva, count):
        offset = pe.off(rva)
        assert offset is not None, hex(rva)
        return pe.d[offset:offset + count]

    def check(rva, code, meaning, pe=game):
        assert raw(pe, rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(rva), meaning)
        sites.append(dict(module=next(n for n, p in modules.items() if p is pe), rva=hex(rva),
                          bytes=code, meaning=meaning))

    def imported(rva, symbol, pe=game, prefix='ff15'):
        check(rva, prefix, symbol, pe)
        at = rva + len(bytes.fromhex(prefix))
        target = at + 4 + struct.unpack('<i', raw(pe, at, 4))[0]
        assert pe.iat[target] == symbol, (hex(rva), pe.iat[target])

    def call(rva, target, meaning):
        check(rva, 'e8', meaning)
        assert rva + 5 + struct.unpack('<i', raw(game, rva + 1, 4))[0] == target, (hex(rva), meaning)

    def string(pe, rva, text, meaning):
        check(rva, raw(pe, rva, 3).hex(), meaning, pe)
        target = rva + 7 + struct.unpack('<i', raw(pe, rva + 3, 4))[0]
        assert raw(pe, target, len(text) + 1) == text.encode() + b'\0', (hex(rva), text)

    def callers(pe, names):
        """Every direct call/jmp (overlapping scan) to an export whose name matches."""
        targets = {a: n for a, n in pe.exports.items() if re.search(names, n)}
        exports = sorted(pe.exports)
        out = []
        for name, vsize, va, size, offset in pe.secs:
            if not name.startswith(b'.text'):
                continue
            text = pe.d[offset:offset + size]
            for m in re.finditer(rb'(?=[\xe8\xe9](.{4}))', text, re.S):
                rva = va + m.start()
                target = rva + 5 + struct.unpack('<i', m[1])[0]
                if target in targets:
                    caller = pe.exports[exports[bisect.bisect_right(exports, rva) - 1]]
                    out.append(dict(rva=hex(rva), callee=targets[target], nearest_export=caller))
        return out

    # Registration: entity events 3/4 of its own entity (with geometry) register/deregister the
    # set in gCNavigationAdmin's water zone list; GetBoundary is a fixed unit box.
    check(0x9451d0, '8b4a0883e903', 'OnListenEntityEvent: event 3 ...')
    call(0x945238, 0x8fc8d0, '... registers with gCNavigationAdmin::RegisterWaterZonePS')
    call(0x9451fb, 0x8fc840, 'event 4 deregisters (DeregisterWaterZonePS)')
    check(0x945250, 'b001c3', 'IsEntityListener true')
    check(0x945277, 'c74424200000803f', 'GetBoundary merges (1,1,1) ...')
    check(0x94529d, 'c7442420000080bf', '... and (-1,-1,-1): fixed unit box, not the sub-zones')
    for rva, base in [(0x945330, 'OnIntersect'), (0x945340, 'OnUntouch'), (0x945350, 'OnTouch')]:
        imported(rva, f'Engine.dll!?{base}@eCEntityPropertySet@@MEAAXPEAVeCEntity@@AEAVeCContactIterator@@@Z',
                 prefix='48ff25')

    # DetectWaterContact 0x8fce90: every registered zone (admin +0x40/+0x48), every sub-zone
    # (+0x20/+0x28, stride 0x58): MinX <= x <= MaxX and MinZ <= z <= MaxZ, 2D squared distance
    # from RadiusOffset <= SquareRadius, -DepthRange < depth < 0, point in the covering polygon.
    check(0x8fcecc, '44397948', 'loop over registered zones (count +0x48)')
    check(0x8fcee5, '498b4540', 'zone pointers (+0x40)')
    check(0x8fcef6, '8b4728', 'sub-zone count (SubZones +0x28)')
    check(0x8fcf28, '488b7720', 'sub-zone array (SubZones +0x20)')
    check(0x8fcf31, 'f30f10442e400f2fc1', 'x >= MinX (+0x40)')
    check(0x8fcf40, '0f2f4c2e44', 'x <= MaxX (+0x44)')
    check(0x8fcf51, 'f30f10442e480f2fc1', 'z >= MinZ (+0x48)')
    check(0x8fcf60, '0f2f4c2e4c', 'z <= MaxZ (+0x4c)')
    check(0x8fcf74, '4c8d4534', 'offset from RadiusOffset (+0x34)')
    check(0x8fcf99, '0f2f442e300f96c0', '2D squared distance <= SquareRadius (+0x30)')
    check(0x8fcfb9, '486bf058', 'sub-zone stride 0x58')
    call(0x8fcfc0, 0x946a30, 'GetUnderWaterDepth')
    check(0x8fcfc9, '410f2ff8762e', 'depth must be < 0 (below the surface)')
    check(0x8fcfcf, 'f30f104f40', '-depth < DepthRange (zone +0x40)')
    call(0x8fcff4, 0x946ad0, 'Test3DPointInCoveringZone')
    check(0x8fd08b, 'f3450f1186cc010000', 'hit: navigation +0x1cc = depth')
    check(0x8fd0ae, '498d8eb8010000', 'hit: navigation +0x1b8 = zone entity (LastWaterContact)')
    check(0x8fd0cb, '488d7748', 'OnContact (+0x48) ...')
    imported(0x8fd0d2, VALID)
    imported(0x8fd10b, RUN_SCRIPT)
    # GetUnderWaterDepth: dot(pos - RadiusOffset, FaceNormal) if FaceNormal.y > 0.95, else with Up.
    check(0x946a36, 'f30f10410c4c8d4134', 'GetUnderWaterDepth tests FaceNormal.y (+0xc)')
    assert struct.unpack('<f', raw(game, 0xf63228, 4))[0] == struct.unpack('<f', struct.pack('<f', 0.95))[0]
    sites.append(dict(module='Game.dll', rva='0xf63228', bytes=raw(game, 0xf63228, 4).hex(),
                      meaning='normal threshold 0.95'))

    # Consumers of the contact zone (navigation +0x1b8) by type 91.
    check(0x8e5a11, '488d8bb8010000', 'CheckChangedMovementStates: navigation contact zone ...')
    check(0x8e5a26, 'ba5b000000', '... HasPropertySet(91)')
    check(0x8e5a39, 'ba5b000000', '... GetPropertySet(91)')
    check(0x8e5a4c, '44386830752bba0b000000', 'UseWadeMovement (+0x30) == 1 -> movement mode 11 (wade)')
    call(0x8e5a78, 0x8f3ba0, 'SetMovementMode')
    check(0x7d50c7, '488d8bb8010000', 'HitWater: contact zone ...')
    check(0x7d50d9, 'ba5b000000', '... GetPropertySet(91)')
    check(0x7d5285, '4c8d4f38', 'EffectMaterial (+0x38) ...')
    call(0x7d529d, 0x7d63a0, '... passed to gCCombatMoveMelee::StartHitEffect')

    # CreateEmitter: only when Emitter does not resolve and EmitterTemplate does; spawns it into
    # the current world and stores the new entity in Emitter.
    check(0x94557d, '488d4b60', 'CreateEmitter: EmitterTemplate (+0x60)')
    imported(0x945581, 'Engine.dll!?GetEntity@eCTemplateEntityProxy@@QEBAPEBVeCTemplateEntity@@XZ')
    call(0x945590, CURRENT_WORLD, 'gCWorld::GetCurrentWorld')
    call(0x945606, SPAWN, 'gCWorld::Spawn')
    imported(0x945611, 'Engine.dll!?SetEntity@eCEntityProxy@@QEAAXPEAVeCEntity@@@Z')

    # Script.dll: Entity::GetWaterEffect builds "eff_env_" + EffectMaterial + "_" + a + "_" + b + "_01".
    check(0x208dc7, 'ba5b000000', 'GetWaterEffect: GetPropertySet(91)', script)
    check(0x208ddb, '4c8d4038', 'EffectMaterial (+0x38)', script)
    string(script, 0x208ddf, 'eff_env_', 'effect prefix')
    for rva, text in [(0x208df4, '_'), (0x208e1a, '_'), (0x208e40, '_'), (0x208e55, '01')]:
        string(script, rva, text, f'effect name part "{text}"')
    string(script_game, 0x1451aa, 'small', 'OnEnterWater_Player size')
    string(script_game, 0x1451b7, 'enter', 'OnEnterWater_Player action')
    imported(0x1451d8, 'Script.dll!?GetWaterEffect@Entity@@QEBA?AVbCString@@AEBV2@0@Z', script_game)
    string(script_game, 0xf163f, 'ZS_RagDollDead', 'OnTouchLava kills the contacting entity')

    lookups = {n: h['lookups'](p, 91, 128, 256) for n, p in modules.items()}
    counts = {n: len(v) for n, v in lookups.items()}
    assert counts == {'Game.dll': 2, 'Engine.dll': 0, 'Script.dll': 4, 'scripts/Script_Game.dll': 0}, counts
    lookup_exports = {n: sorted({s['nearest_export'] for s in v}) for n, v in lookups.items() if v}

    detect = callers(game, r'^\?DetectWaterContact@gCNavigationAdmin')
    assert [c['rva'] for c in detect] == ['0x7bc4ad', '0x8e39ba', '0x8fc06a'], detect
    fill = callers(game, r'^\?(FillProperties@gCWaterSubZone|CreateNewWaterSubZone@gCWaterZone)')
    assert [(c['rva'], c['callee'].split('@')[0]) for c in fill] == [('0x945668', '?FillProperties')], fill
    zone_tests = callers(game, r'^\?(Test3DPoint\w+|GetUnderWaterDepth|GetCenter\w+)@gCWaterZone_PS')
    assert zone_tests == [], zone_tests
    exports = (root / 'notes/exports/Game.txt').read_text(encoding='utf-8-sig')
    assert '?GetDependencies@gCWaterZone_PS' not in exports and '?OnPostRead@gCWaterZone_PS' not in exports

    tables, _ = routine['registrations'](script_game, domain['GETTER'])
    scripts = {n: tables['Script'].get(n) for n in ('OnTouchLava', 'OnEnterWater_Player',
                                                    'OnLeaveWater_Player', 'OnWater_Player')}
    assert all(scripts.values()), scripts

    report = dict(
        module_sha256=hashes, sites=sites, type91_lookups=counts, lookup_exports=lookup_exports,
        detect_water_contact_callers=detect, fill_properties_callers=fill,
        registered_scripts=scripts,
        summary='WaterZone consumers: registered with gCNavigationAdmin on entity events 3/4; '
                'DetectWaterContact tests MinX..MaxZ, RadiusOffset/SquareRadius, -DepthRange < depth < 0 '
                'and the covering polygon, stores depth/contact zone and runs OnContact; contact zone '
                'drives wade mode (UseWadeMovement == 1) and melee water hits (EffectMaterial); '
                'scripts build eff_env_<EffectMaterial>_<action>_<size>_01; CreateEmitter respawns '
                'Emitter from EmitterTemplate; sub-zone caches are derived only by editor-side '
                'FillProperties (CreateNewWaterSubZone, no callers)')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
