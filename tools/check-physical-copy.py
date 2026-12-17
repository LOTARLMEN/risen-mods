"""Check Rev.2045 physical descriptors, notification side effects and factory initialization."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root, binary = Path(__file__).resolve().parents[1], args.game.resolve() / 'bin'
    manifest = json.loads((root / 'tools/data/physical-copy-rev2045.json').read_text(encoding='utf-8'))
    hashes = {'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
              'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    assert manifest['module_sha256'] == hashes
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    modules = {name: PE(str(binary / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    sites, slots = list(manifest['sites']), {}

    def raw(at, size, module='Engine.dll'):
        pe = modules[module]
        offset = pe.off(at)
        assert offset is not None, (module, hex(at))
        return pe.d[offset:offset+size]

    def check(at, code, meaning, module='Engine.dll'):
        assert raw(at, len(bytes.fromhex(code)), module) == bytes.fromhex(code), (module, hex(at), meaning)
        sites.append(dict(module=module, rva=at, bytes=code, meaning=meaning))

    def branch(at, target, meaning):
        check(at, 'e8', meaning)
        assert at + 5 + struct.unpack('<i', raw(at+1, 4))[0] == target
        sites[-1]['target'] = target

    def imported(at, symbol, meaning, jump=False):
        check(at, 'ff25' if jump else 'ff15', meaning)
        target = at + 6 + struct.unpack('<i', raw(at+2, 4))[0]
        assert modules['Engine.dll'].iat[target] == 'SharedBase.dll!' + symbol
        sites[-1]['import'] = 'SharedBase.dll!' + symbol

    def lea(at, target, meaning):
        check(at, '488d05', meaning)
        assert at + 7 + struct.unpack('<i', raw(at+3, 4))[0] == target
        sites[-1]['target'] = target

    def slot(vtable, at, target):
        assert struct.unpack('<Q', raw(vtable+at, 8))[0] - modules['Engine.dll'].base == target
        slots[(vtable, at)] = dict(vtable=vtable, slot=at, target=target)

    for site in manifest['sites']:
        assert raw(site['rva'], len(bytes.fromhex(site['bytes'])), site['module']) == bytes.fromhex(site['bytes'])
    for span in manifest['footprints']:
        assert hashlib.sha256(raw(span['rva'], span['size'], span['module'])).hexdigest() == span['sha256']
    collider = runpy.run_path(str(root / 'tools/check-physics-collider.py'))['CLASSES']
    body = runpy.run_path(str(root / 'tools/check-physics-rigidbody.py'))['FIELDS']
    field_lists = {**{cls: c['fields'] for cls, c in collider.items()},
                   'eCRigidBody_PS': body, 'eCRigidBodyBase_PS': {'PhysicsEnabled': 0x20}}
    setters = {}
    for cls, info in manifest['classes'].items():
        assert {f['name']: f['offset'] for f in info['fields']} == field_lists[cls]
        assert modules['Engine.dll'].exports[info['vtable']] == f'??_7{cls}@@6B@'
        for f in info['fields']:
            expected_flags = (2 if cls == 'eCCollisionShape_PS' and f['name'] in ('Group', 'Range') else
                              1 if cls == 'eCCollisionShape' and f['name'] in ('ShapeType', 'IsLazyGenerated', 'FileVersion') else 0)
            assert f['flags'] == expected_flags
            for at, target in [(0x18, f['owner_getter']), (0x20, f['bind']), (0x58, f['copy'])]:
                slot(f['vtable'], at, target)
            assert modules['Engine.dll'].exports[f['owner_getter']] == f'?GetThisType@{cls}@@SAAEAVbCPropertyObjectTypeBase@@XZ'
            for offset, label in [(0x41, 'getter'), (0x4f, 'setter')]:
                branch(f['copy']+offset, f[label], f'{cls}.{f["name"]} descriptor {label}')
            span = next(s for s in manifest['footprints'] if s['module'] == 'Engine.dll' and s['rva'] == f['setter'])
            data = raw(span['rva'], span['size'])
            assert data.count(bytes.fromhex('ff93b0000000')) == 1
            assert data.count(bytes.fromhex('488b83b8000000')) == 1
            assert data.count(bytes.fromhex('4533c0')) == 2
            assert data.index(bytes.fromhex('ff93b0000000')) < data.index(bytes.fromhex('488b83b8000000'))
            setters[f['setter']] = dict(rva=f['setter'], notify_flag=False, enter_slot=0xb0, exit_slot=0xb8)
            expected_width = {0xa5ea0: 1, 0xa6610: 4, 0xb7710: 12, 0x1ca5b0: 2}.get(f['bind'], 4)
            assert f['width'] == expected_width
            assert f['value_offset'] == f['offset'] + (0 if f['bind'] in (0xa5ea0, 0xa6610, 0xb7710, 0x1ca5b0) else 8)
        for at, target in info['slots'].items():
            slot(info['vtable'], int(at, 16), target)

    for at, code, meaning in [
        (0x657d40, 'c20000', 'Collider base registers no additional fields'),
        (0x6b0220, 'c20000', 'EntityPropertySet registers no additional fields'),
        (0x1e7c61, '488d0560ac7d00', 'Shared collider bool helper installs member descriptor'),
        (0x1e7c68, '897338', 'Shared collider bool helper stores caller member offset'),
        (0x652513, '4180f801', 'Collider notification exits for flag true'),
        (0x65251d, 'f6411810', 'Collider notification exits on direct template attachment'),
        (0x652527, '4883791000', 'Collider notification exits when unattached'),
        (0x658993, '4180f801', 'Body notification exits for flag true'),
        (0x65899d, 'f6411810', 'Body notification exits on direct template attachment'),
        (0x6589a7, '4883791000', 'Body notification exits when unattached'),
        (0x6589ed, '0f2f4728', 'Attached negative mass compares below zero before clamp'),
        (0x658a23, '895f28', 'Attached negative mass is clamped to zero'),
        (0x658a89, 'ff90f8030000', 'BodyFlag notification removes existing native flags'),
        (0x658a97, 'ff90f0030000', 'BodyFlag notification adds selected native flags'),
        (0x652710, '48397058', 'Group notification requires native physics-object pointer'),
        (0x65277e, '48397058', 'Range notification takes creation branch without a physics object'),
        (0x652799, '837f3802', 'Range2 tests owner processing state before creation'),
        (0x6527bb, '397738', 'Range0 may request creation'),
    ]:
        check(at, code, meaning)
    for at, target, meaning in [
        (0x652743, 0x5f1ec0, 'Group setter submits collision-group update'),
        (0x6527cd, 0x6aadb0, 'Range setter may create native physics object'),
        (0x65264b, 0x4d8bf0, 'DisableCollision can change skeleton collision'),
        (0x652677, 0x654750, 'DisableCollision clears touching-shape state'),
        (0x658a3f, 0x5f36e0, 'TotalMass notification submits mass update'),
    ]:
        branch(at, target, meaning)
    factories = []
    for cls, factory, factory_ref, ctor_call, ctor in [
        ('eCCollisionShape_PS', 0x656a80, 0x78136, 0x656aa6, 0x652430),
        ('eCCollisionShape', 0x5ee1b0, 0x77edf, 0x5ee1d8, 0x5eabe0),
        ('eCRigidBody_PS', 0x65bb20, 0x78296, 0x65bb48, 0x6583f0),
    ]:
        lea(factory_ref, factory, f'{cls} registered CreateObject factory')
        branch(ctor_call, ctor, f'{cls} factory invokes ordinary constructor')
        bind_call = {'eCCollisionShape_PS': 0x656ab8, 'eCCollisionShape': 0x5ee1ea, 'eCRigidBody_PS': 0x65bb5a}[cls]
        check(bind_call, 'ff9098000000', f'{cls} factory invokes BindPOType')
        factories.append(dict(class_name=cls, factory=factory, constructor=ctor,
                              bind_slot=0x98, create_slot=0x58, post_slot=0xa0))
    for at, symbol, meaning in [
        (0x2a8af2, '?BindPOType@bCObjectBase@@UEAA?AW4bEResult@@XZ', 'Inherited BindPOType'),
        (0x2a8ab6, '?NotifyPropertyValueChangedEnterEx@bCObjectBase@@UEAA_NPEBD_N@Z', 'Inherited enter notification wrapper'),
        (0x2a8abc, '?NotifyPropertyValueChangedExitEx@bCObjectBase@@UEAA_NPEBD_N@Z', 'Inherited exit notification wrapper'),
        (0x2a8b52, '?OnNotifyPropertyValueChangedExitEx@bCObjectBase@@MEAA_NPEBD_N@Z', 'Nested shape exit callback is a base stub'),
    ]:
        imported(at, symbol, meaning, True)
    for at, code, meaning in [
        (0x21340, '48894340', 'Type constructor stores factory at descriptor+0x40'),
        (0xa7dff, '0fb6442458884624', 'Explicit property constructor stores the provided flags'),
        (0xa7ec5, '884724', 'Simple property constructor defaults flags to zero'),
        (0x7d224, 'ff5020', 'BindPOType binds every descriptor before lifecycle callbacks'),
        (0x7d22f, 'ff5058', 'BindPOType calls Create after descriptor initialization'),
        (0x7d235, '488b90a0000000', 'BindPOType then selects PostInitializeProperties'),
        (0x7d2a7, '4c8b88c0000000', 'Enter wrapper forwards to class callback without flag suppression'),
        (0x7d2e7, '4c8b88c8000000', 'Exit wrapper forwards to class callback without flag suppression'),
    ]:
        check(at, code, meaning, 'SharedBase.dll')

    # Only observed explicit stores form the raw-body default projection; all other bytes stay unknown.
    stores = [(0x658437, 0x98, 4, 0), (0x65845c, 0x9c, 8, 0), (0x658463, 0xa4, 8, 0),
              (0x65846a, 0xac, 8, 0), (0x65828f, 0xc0, 8, 0), (0x658296, 0xc8, 4, 0),
              (0x65829c, 0xcc, 8, 0x3f800000), (0x6582a7, 0xb4, 8, 0), (0x6582ae, 0xbc, 4, 0),
              (0x6582b4, 0xdc, 8, 0), (0x6582bb, 0xe4, 4, 0), (0x6582c1, 0xe8, 4, 0x3f800000),
              (0x6582cb, 0xd4, 8, 0)]
    known = {offset+i: byte for _, offset, width, value in stores for i, byte in enumerate(value.to_bytes(width, 'little'))}
    raw_body = (struct.pack('<H', 65) + bytes(known[o] for o in (0x98, 0x9a, 0x9b)) +
                bytes(known[o] for o in range(0x9c, 0xb4)) +
                bytes(known[o] for o in range(0xd0, 0xec)) +
                bytes(known[o] for o in range(0xb4, 0xd0)) + bytes([known[0x99]]))
    assert len(raw_body) == 86
    cases = runpy.run_path(str(root / 'tools/probe-physical-copy.py'))['probe'](binary, manifest['classes'])
    for name in hashes:
        assert hashlib.sha256((binary / name).read_bytes()).hexdigest() == hashes[name]
    # Several fields share the same generated copy function. Count each byte site once.
    unique = {}
    for site in sites:
        key = site['module'], site['rva']
        if key in unique:
            assert unique[key]['bytes'] == site['bytes']
            unique[key]['meanings'].append(site['meaning'])
        else:
            unique[key] = {**site, 'meanings': [site['meaning']]}
    sites = list(unique.values())
    sources = ['tools/check-physical-copy.py', 'tools/probe-physical-copy.py',
               'tools/data/physical-copy-rev2045.json']
    result = dict(module_sha256=hashes, tool_sha256={p: hashlib.sha256((root/p).read_bytes()).hexdigest() for p in sources},
                  classes=manifest['classes'], sites=sites,
                  vtables=list(slots.values()), footprints=manifest['footprints'], setters=list(setters.values()),
                  factories=factories, cases=cases, body_raw_default_projection=dict(
                      bytes=raw_body.hex(), stores=[dict(rva=a, offset=o, width=w, value=v) for a,o,w,v in stores]),
                  scope='Static concrete descriptor/factory/notification review plus isolated SharedBase '
                  'binding/notification and synthetic physical descriptor traces. No Engine execution, '
                  'real class allocation/setter/physics callback, resource loading/cooking, complete '
                  'indirect CFG or structural/save authorization. Raw-body projection follows reviewed '
                  'constructor/postinit stores, not a native allocation/readback or serialized owner repair.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print('Physical copy:', len(sites), 'sites;', len(slots), 'slots;', len(manifest['footprints']),
          'spans;', len(cases), 'isolated cases; 37 fields; 86-byte raw-body projection')


if __name__ == '__main__':
    main()
