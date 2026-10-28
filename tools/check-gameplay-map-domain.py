"""Read-only Rev.2045 MapInfo/Map value domain for OpenSpec 2.2f step 3a.

CanUse: every CanUse* name of the Script_Game Script table (tools/check-gameplay-routine-consumers.py
`registrations`), compared with risen-formats `map::ALLOWED_CAN_USE`; `--print-rust` prints the
generated constant instead. Localisation: pins how eCLocString keys resolve (loc.ini prefixes ->
CFXTableMap; a key without ':' is searched in every table after ToLower) for `loc::LocCatalogue`.
Evidence only, not an edit authorization; bitmap names are not resolved.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

SCRIPT_GAME_SHA = 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'
FFC_SHA = '1d3ddd2420b271f560237816fa33687ae0288d845e1d15c0e2bdb4a85e1a98d5'
GETTER = 0xa46d0  # Script_Game ScriptInit descriptor getter
CONST = re.compile(r'pub const ALLOWED_CAN_USE: \[&str; (\d+)\] = \[(.*?)\];', re.S)


def rust_allowed(root):
    text = (root / 'rust/risen-formats/src/property_sets/map.rs').read_text()
    m = CONST.search(text)
    names = re.findall(r'"([^"]*)"', m[2])
    assert int(m[1]) == len(names), 'ALLOWED_CAN_USE length'
    return names


def rust_block(names):
    rows = ''.join(f'    "{n}",\n' for n in names)
    return f'pub const ALLOWED_CAN_USE: [&str; {len(names)}] = [\n{rows}];'


def loc_tables(text):
    """(prefix, bin) per loc.ini section, mirroring LocCatalogue::parse_config."""
    sections = []
    for line in text.lstrip('﻿').splitlines():
        line = line.strip()
        if not line or line[0] in ';#':
            continue
        if line.startswith('[') and line.endswith(']'):
            sections.append({})
            continue
        key, value = line.split('=', 1)
        assert key.strip().lower() in ('prefix', 'csv', 'bin'), key
        sections[-1][key.strip().lower()] = value.strip()
    return [(s['prefix'], s['bin']) for s in sections]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path)
    parser.add_argument('--print-rust', action='store_true')
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    consumers = runpy.run_path(str(root / 'tools/check-gameplay-routine-consumers.py'))
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    script = pe_type(str(args.game / 'bin/scripts/Script_Game.dll'))
    assert hashlib.sha256(script.d).hexdigest() == SCRIPT_GAME_SHA

    tables, calls = consumers['registrations'](script, GETTER)
    scripts = tables['Script']
    assert len(scripts) == 1238 and sum(map(len, tables.values())) == calls, (len(scripts), calls)
    can_use = sorted(n for n in scripts if n.lower().startswith('canuse'))
    # QueryScript compares exactly after trimming: no case or whitespace variants may collide.
    assert all(n == n.strip() and n.startswith('CanUse_Map_') for n in can_use), can_use
    assert len(can_use) == 6, can_use
    if args.print_rust:
        print(rust_block(can_use))
        return
    assert args.out, '--out is required without --print-rust'
    assert rust_allowed(root) == can_use, 'map::ALLOWED_CAN_USE differs from Script_Game'

    engine = pe_type(str(args.game / 'bin/Engine.dll'))
    ffc = pe_type(str(args.game / 'bin/FFC.dll'))
    assert hashlib.sha256(engine.d).hexdigest() == catalogue['module_sha256']['Engine.dll']
    assert hashlib.sha256(ffc.d).hexdigest() == FFC_SHA
    sites = []

    def check(pe, name, rva, code, meaning):
        o = pe.off(rva)
        assert pe.d[o:o + len(bytes.fromhex(code))] == bytes.fromhex(code), (name, hex(rva), meaning)
        sites.append(dict(module=name, rva=hex(rva), bytes=code, meaning=meaning))

    def imported(pe, name, rva, prefix, symbol):
        check(pe, name, rva, prefix, symbol)
        at = rva + len(bytes.fromhex(prefix))
        target = at + 4 + struct.unpack('<i', pe.d[pe.off(at):pe.off(at) + 4])[0]
        assert pe.iat[target] == symbol, (name, hex(rva), pe.iat[target])

    def relative(pe, name, rva, target, meaning):
        check(pe, name, rva, 'e8', meaning)
        o = pe.off(rva + 1)
        assert rva + 5 + struct.unpack('<i', pe.d[o:o + 4])[0] == target, (name, hex(rva), meaning)

    imported(engine, 'Engine.dll', 0x8e054, '48ff25', 'FFC.dll!?IsKeyValid@CFXLocString@@QEBA_NXZ')
    check(engine, 'Engine.dll', 0x8e050, '4883c108', 'eCLocString::ExistsID: this+8 CFXLocString')
    # ProcessPrefixes reads bin/csv/prefix entries and registers each prefix path, then imports.
    for rva, text in ((0x878e1c, 'bin'), (0x878dfc, 'csv'), (0x959604, 'prefix')):
        assert engine.string_at(rva) == f'"{text}"', (hex(rva), engine.string_at(rva))
    imported(engine, 'Engine.dll', 0x73857b, 'ff15',
             'FFC.dll!?RegisterPrefixPath@CFXTableMap@@QEAA_NAEBVbCUnicodeString@@AEBVbCString@@1@Z')
    imported(engine, 'Engine.dll', 0x738679, 'ff15', 'FFC.dll!?Import@CFXTableMap@@QEAA_NPEBUSRead@CFXTable@@@Z')
    # IsKeyValid -> CFXLocTable singleton -> CFXTableMap::HasKey(key).
    relative(ffc, 'FFC.dll', 0x39599, 0x39ba0, 'CFXLocTable::GetInstance')
    check(ffc, 'FFC.dll', 0x395aa, 'e9', 'tail jump to CFXTableMap::HasKey')
    # HasKey: empty key false; FindTable(prefix before ':'); else every table's FindRowIndex.
    imported(ffc, 'FFC.dll', 0x41121, 'ff15', 'SharedBase.dll!?IsEmpty@bCUnicodeString@@QEBA_NXZ')
    relative(ffc, 'FFC.dll', 0x4115f, 0x40760, 'HasKey -> FindTable')
    relative(ffc, 'FFC.dll', 0x411b8, 0x3daa0, 'HasKey loop over all tables -> FindRowIndex')
    check(ffc, 'FFC.dll', 0x4077d, 'ba3a000000', "FindTable splits the key at ':'")
    relative(ffc, 'FFC.dll', 0x40813, 0x408f0, 'FindTable -> FindTableByPrefix (no colon: empty prefix)')
    imported(ffc, 'FFC.dll', 0x40912, 'ff15', 'SharedBase.dll!?ToLower@bCUnicodeString@@QEAAXXZ')
    imported(ffc, 'FFC.dll', 0x3dabd, 'ff15', 'SharedBase.dll!?ToLower@bCUnicodeString@@QEAAXXZ')

    entries = loc_tables((args.game / 'data/ini/loc.ini').read_text(encoding='utf-8'))
    prefixes = [p.lower() for p, _ in entries]
    assert len(entries) == 17 and len(set(prefixes)) == 17 and '' not in prefixes, entries
    assert all(b.lower().startswith('#g3:/data/compiled/strings/') and b.lower().endswith('.tab')
               for _, b in entries), entries

    report = dict(module_sha256={'Engine.dll': catalogue['module_sha256']['Engine.dll'],
                                 'FFC.dll': FFC_SHA, 'scripts/Script_Game.dll': SCRIPT_GAME_SHA},
                  script_table=len(scripts), allowed_can_use=can_use,
                  other_script_names_refused=len(scripts) - len(can_use),
                  loc_tables=[b.rsplit('/', 1)[1] for _, b in entries], sites=sites,
                  summary=f'Map domain: {len(can_use)} CanUse_Map_* scripts match map::ALLOWED_CAN_USE; '
                          f'{len(entries)} loc.ini tables, loc keys resolve across all tables after '
                          f'ToLower ({len(sites)} pinned sites).')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
