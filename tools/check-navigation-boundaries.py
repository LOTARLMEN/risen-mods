"""Native Rev.2045 authored navigation callback dispatch and isolated SharedBase arithmetic."""
import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import runpy
import struct


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {'Game.dll': catalogue['module_sha256']['Game.dll'],
              'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    binary = args.game.resolve()/'bin'
    modules = {name: PE(str(binary/name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    game = modules['Game.dll']
    sites, vtables = [], {}

    def check(module, at, code, meaning):
        pe = modules[module]; expected = bytes.fromhex(code)
        assert pe.d[pe.off(at):pe.off(at)+len(expected)] == expected, (module, hex(at), meaning)
        sites.append(dict(module=module, rva=hex(at), bytes=code, meaning=meaning))

    def imported(at, symbol, meaning):
        check('Game.dll', at, 'ff15', meaning)
        target = at+6+struct.unpack_from('<i', game.d, game.off(at+2))[0]
        assert game.iat[target] == 'SharedBase.dll!'+symbol, (hex(at), game.iat[target])
        sites[-1]['import'] = game.iat[target]

    callbacks = [('gCNavOffset_PS', 0x936240, 0x936258), ('gCNavZone_PS', 0x93b260, 0x93b278),
                 ('gCNegZone_PS', 0x941450, 0x941468), ('gCNavPath_PS', 0x937550, 0x937568),
                 ('gCPrefPath_PS', 0x9437c0, 0x9437d8)]
    for cls, target, clear in callbacks:
        vt = next(r for r, n in game.exports.items() if n == f'??_7{cls}@@6B@')
        assert struct.unpack_from('<Q', game.d, game.off(vt+0x240))[0]-game.base == target
        vtables[cls] = dict(rva=hex(vt), slot='0x240', target=hex(target))
        imported(clear, '?Clear@bCBox@@QEAAXXZ', f'{cls} starts at origin, including empty arrays')
    for at, code, meaning in [
        (0x93627f, '395f387e27', 'NavOffset reads OffsetPose count at +0x38'),
        (0x936296, '486bd01c48035730ff1574721800', 'NavOffset merges first three motion floats, stride28; no orientation/circle/radius branch'),
        (0x937580, '4c8b47404863c3f3410f101430488d0c40488b4728488d1488488d4c2420', 'NavPath pairs Point +0x28 with Radius +0x40 by point index'),
        (0x9437f0, '4c8b47404863c3f3410f101430488d0c40488b4728488d1488488d4c2420', 'PrefPath pairs Point +0x28 with PointRadius +0x40'),
        (0x93b290, '4863c3488bce488d1440488b4728488d1490', 'NavZone merges Point xyz with stride12, without Radius/tolerance expansion'),
        (0x941480, '4863c3488bce488d1440488b4728488d1490', 'NegZone merges Point xyz with stride12'),
        (0x499ce0, '488d4120c3', 'Point array accessor +0x20, pointer +0x28/count +0x30'),
        (0x499d50, '488d4138c3', 'Path radius array accessor +0x38, pointer +0x40'),
        (0x4ab150, '488d4128c3', 'NavOffset OffsetPose accessor +0x28, pointer +0x30'),
        (0x9362f0, '4883ec28488bca488d542440ff156e6e1800b0014883c428c3', 'NavOffset OnRead consumes raw u16 version only'),
    ]:
        check('Game.dll', at, code, meaning)
    for at, name, meaning in [
        (0x936277, '?Merge@bCBox@@QEAAXAEBVbCVector@@@Z', 'NavOffset explicitly merges origin after Clear'),
        (0x93629e, '?Merge@bCBox@@QEAAXAEBVbCVector@@@Z', 'NavOffset merges motion position only'),
        (0x93b2a2, '?Merge@bCBox@@QEAAXAEBVbCVector@@@Z', 'NavZone point merge'),
        (0x941492, '?Merge@bCBox@@QEAAXAEBVbCVector@@@Z', 'NegZone point merge'),
        (0x93759e, '?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', 'NavPath builds full3D center/radius box; UnlimitedHeight does not alter callback'),
        (0x9375ac, '?Merge@bCBox@@QEAAXAEBV1@@Z', 'NavPath merges radius boxes with origin'),
        (0x94380e, '?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', 'PrefPath uses PointRadius, not scalar Radius'),
        (0x94381c, '?Merge@bCBox@@QEAAXAEBV1@@Z', 'PrefPath merges radius boxes'),
    ]:
        imported(at, name, meaning)
    for at, code, meaning in [
        (0x2f3e0, 'f30f10020f2f410c7605f30f11410c', 'Point merge max comparison only replaces on strict increase'),
        (0x2f40f, 'f30f100af30f10010f2fc17604f30f1109', 'Point merge min comparison keeps prior equal endpoint'),
        (0x2f450, 'f30f100af30f10010f2fc17604f30f1109', 'Box merge min comparison keeps prior equal endpoint'),
        (0x2f489, 'f30f10420c0f2f410c7605f30f11410c', 'Box merge max comparison keeps prior equal endpoint'),
    ]:
        check('SharedBase.dll', at, code, meaning)

    system_version = c.WinDLL(str(Path(os.environ['WINDIR'])/'System32/version.dll'))
    shared = c.WinDLL(str(binary/'SharedBase.dll'), winmode=0x1100)
    def function(name, args):
        f = getattr(shared, name); f.restype = None; f.argtypes = args; return f
    clear = function('?Clear@bCBox@@QEAAXXZ', [c.c_void_p])
    merge_point = function('?Merge@bCBox@@QEAAXAEBVbCVector@@@Z', [c.c_void_p, c.c_void_p])
    merge_box = function('?Merge@bCBox@@QEAAXAEBV1@@Z', [c.c_void_p, c.c_void_p])
    set_box = function('?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', [c.c_void_p, c.c_void_p, c.c_float])
    cases = []
    # Inputs only are shared with the Rust survey. Its expected/result bits are never
    # used to compute these independently executed native arithmetic results.
    for source in json.loads(args.survey.read_text(encoding='utf-8-sig'))['cases']:
        cls, points, radii = source['class'], source['points'], source['radii']
        assert cls in vtables
        b = (c.c_float*6)(); clear(b)
        is_path = cls in ('gCNavPath_PS', 'gCPrefPath_PS')
        if is_path:
            assert len(points) == len(radii)
        if cls == 'gCNavOffset_PS':
            merge_point(b, (c.c_float*3)(0.,0.,0.))
        for at, point in enumerate(points):
            p = (c.c_float*3)(*point)
            if is_path:
                part = (c.c_float*6)(); set_box(part, p, radii[at]); merge_box(b, part)
            else:
                merge_point(b, p)
        bits = [struct.unpack('<I', struct.pack('<f', v))[0] for v in b]
        cases.append(dict(class_=cls, points=points, radii=radii, box_bits=bits))
        cases[-1]['class'] = cases[-1].pop('class_')
    result = dict(module_sha256=hashes, sites=sites, vtables=vtables, cases=cases,
                  scope='Native callback dispatch/array/merge evidence and isolated SharedBase arithmetic '
                        'on explicit probe inputs. No native Game callback or XNAV loading is executed. '
                        'Authored bounds are not graph legality, runtime traversal, cache equivalence '
                        'or authorization for navigation edits.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print('Navigation boundaries:', len(sites), 'native sites;', len(cases), 'arithmetic probes')


if __name__ == '__main__':
    main()
