"""Compare PortalRoom mesh-input diagnostics with isolated Rev.2045 arithmetic."""
import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import runpy
import struct


def native_layout(game):
    PE = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    modules = {
        'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
        'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088',
    }
    pe_files = {module: PE(str(game / 'bin' / module)) for module in modules}
    for module, pe in pe_files.items():
        assert hashlib.sha256(pe.d).hexdigest() == modules[module], module

    spans = []
    for module, label, rva, size, digest in (
        ('Engine.dll', 'Room world vertices and planes', 0x679d57, 0x16b,
         '4ef50c60e3d9b73942f58e3a3fadb952b87cf7f636cf9f21f11e715c8264a4d6'),
        ('SharedBase.dll', 'Vector matrix operator', 0x9b0f0, 0x42,
         'c1c4791159076639e3a3c613dadedc4053ae913d0a9fb1a1ae53afde3704e554'),
        ('SharedBase.dll', 'Vector transform', 0x9a9c0, 0x26f,
         'aa45c1d074e062e5251b135f5316d6cdff046b3741507265fb7c66ce9219d953'),
        ('SharedBase.dll', 'Plane from three points', 0x2ee60, 0x1da,
         '3f9702683826f26d8676ecc3ef0cc8b0156c4803a887b1f2dae87d7f0f3b0527'),
        ('SharedBase.dll', 'Plane normalization', 0x2f120, 0x7b,
         '342b5c6033410fee95a376d9929cdfec09acf64f52fd6fa47ea60d8a86c49483'),
        ('SharedBase.dll', 'Scalar square root', 0xb94b8, 0xab,
         'ad09bdc1671113357af6f80d78783603d6cf463b87c5eac8f9a96b8c06c4527b'),
    ):
        pe = pe_files[module]
        offset = pe.off(rva)
        assert hashlib.sha256(pe.d[offset:offset + size]).hexdigest() == digest, label
        spans.append(dict(module=module, label=label, rva=hex(rva), size=size, sha256=digest))

    sites = []
    engine = pe_files['Engine.dll']
    for rva, expected, label in (
        (0x679d70, '488d5660', 'Use owner world matrix'),
        (0x679e0e, '48630e488d760c', 'Use first index for constructor argument three'),
        (0x679e3d, '48634ef8488d14', 'Use second index for constructor argument two'),
        (0x679e62, '486346fc488d0c', 'Use third index for constructor argument one'),
        (0x679e84, 'c7437c03000000', 'Keep three vertices in each pending polygon'),
    ):
        offset = engine.off(rva)
        want = bytes.fromhex(expected)
        assert engine.d[offset:offset + len(want)] == want, label
        sites.append(dict(rva=hex(rva), bytes=expected, label=label))
    imports = {}
    for rva, name in (
        (0x679d77, '??XbCVector@@QEAAAEAV0@AEBVbCMatrix@@@Z'),
        (0x679e8b, '??0bCPlane@@QEAA@AEBVbCVector@@00@Z'),
        (0x679e97, '??4bCPlane@@QEAAAEAV0@AEBV0@@Z'),
        (0x679ea0, '?Normalize@bCPlane@@QEAAXXZ'),
    ):
        offset = engine.off(rva)
        assert engine.d[offset:offset + 2] == b'\xff\x15'
        target = rva + 6 + struct.unpack_from('<i', engine.d, offset + 2)[0]
        assert engine.iat[target] == 'SharedBase.dll!' + name
        imports[hex(rva)] = name
    shared = pe_files['SharedBase.dll']
    assert struct.unpack_from('<I', shared.d, shared.off(0xd52f0))[0] == 0x3727c5ac
    return dict(module_sha256=modules, code_spans=spans, engine_sites=sites, imports=imports,
                projection_threshold_bits=0x3727c5ac)


def compare(game, inputs):
    kernel = c.WinDLL('kernel32', use_last_error=True)
    kernel.GetModuleHandleW.argtypes, kernel.GetModuleHandleW.restype = [c.c_wchar_p], c.c_void_p
    assert not kernel.GetModuleHandleW('Engine.dll')
    system_version = c.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
    shared = c.WinDLL(str(game / 'bin/SharedBase.dll'), winmode=0x1100)
    transform = getattr(shared, '??XbCVector@@QEAAAEAV0@AEBVbCMatrix@@@Z')
    construct = getattr(shared, '??0bCPlane@@QEAA@AEBVbCVector@@00@Z')
    normalize = getattr(shared, '?Normalize@bCPlane@@QEAAXXZ')
    transform.argtypes, transform.restype = [c.c_void_p] * 2, c.c_void_p
    construct.argtypes, construct.restype = [c.c_void_p] * 4, c.c_void_p
    normalize.argtypes, normalize.restype = [c.c_void_p], None
    point = c.c_uint32 * 3
    plane = c.c_uint32 * 4
    results = {}
    for name, row in inputs.items():
        matrix = (c.c_uint32 * 16)(*row['matrix_bits'])
        world = []
        for index, (source, expected) in enumerate(zip(row['positions_bits'], row['world_positions_bits'], strict=True)):
            position = point(*source)
            transform(position, matrix)
            assert list(position) == expected, (name, index, 'position', list(position), expected)
            world.append(position)
        for index, ((a, b, c_index), expected) in enumerate(zip(row['triangles'], row['planes_bits'], strict=True)):
            result = plane()
            construct(result, world[c_index], world[b], world[a])
            normalize(result)
            assert list(result) == expected, (name, index, 'plane', list(result), expected)
        results[name] = dict(positions=len(world), planes=len(row['planes_bits']))
    assert not kernel.GetModuleHandleW('Engine.dll')
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    game = args.game.resolve()
    report = native_layout(game)
    survey = json.loads(args.survey.read_bytes())
    inputs = survey['room_inputs']
    assert len(inputs) == 9
    report['rooms'] = compare(game, inputs)
    report['scope'] = 'Static Engine dispatch and isolated SharedBase world positions and planes.'
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    print('PortalRoom input matches:', len(inputs), 'rooms;',
          sum(row['positions'] for row in report['rooms'].values()), 'positions;',
          sum(row['planes'] for row in report['rooms'].values()), 'planes.')


if __name__ == '__main__':
    main()
