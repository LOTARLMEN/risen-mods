"""Read-only Rev.2045 ScriptRoutine consumers and script registration; bounded static scans, not an edit authorization."""
import argparse
import bisect
import collections
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


# Constant type 36 in EDX (no later EDX load), then imported eCEntity::GetPropertySet or a
# call/tail jump through entity vtable+0x198.
def lookup_pattern(gap):
    return re.compile(rb'\xba\x24\x00\x00\x00(?:(?!\xba).){0,' + str(gap).encode() +
                      rb'}?(\xff\x15(.{4})|\x41?\xff[\x90-\x97\xa0-\xa7]\x98\x01\x00\x00)', re.S)


def text_sections(pe):
    return [(va, pe.d[ro:ro + rs]) for name, _, va, rs, ro in pe.secs if name.startswith(b'.text')]


def functions(pe):
    rva, size = pe.dirs[3]
    offset = pe.off(rva)
    return sorted(struct.unpack_from('<II', pe.d, offset + i) for i in range(0, size, 12))


def export_at(pe, rva):
    keys = sorted(pe.exports)
    index = bisect.bisect_right(keys, rva) - 1
    assert index >= 0, hex(rva)
    return pe.exports[keys[index]]


def lookups(pe):
    def scan(gap):
        result = {}
        for va, data in text_sections(pe):
            for m in lookup_pattern(gap).finditer(data):
                if m[2] is not None:
                    target = va + m.start(1) + 6 + struct.unpack('<i', m[2])[0]
                    if '!?GetPropertySet@eCEntity@@' not in pe.iat.get(target, ''):
                        continue
                result[va + m.start()] = export_at(pe, va + m.start())
        return result
    found = scan(16)
    assert found.keys() == scan(128).keys(), 'wider scan found additional sites: review required'
    return {hex(rva): symbol for rva, symbol in sorted(found.items())}


def imported_calls(pe, fragment):
    imports = {rva: symbol for rva, symbol in pe.iat.items() if fragment in symbol}
    result = collections.defaultdict(list)
    for va, data in text_sections(pe):
        for m in re.finditer(rb'\xff[\x15\x25]', data):
            rva = va + m.start()
            target = rva + 6 + struct.unpack_from('<i', data, m.start() + 2)[0]
            if target in imports:
                kind = 'call' if data[m.start() + 1] == 0x15 else 'jmp'
                result[imports[target].split('!')[1]].append(f'{kind} {rva:#x}')
    return result


# ScriptInit descriptor (gCScriptAdmin::LoadScriptDLL): four {data, count, cap} arrays; the
# count offset names the table. Each static initializer builds {name, source path, fn} and
# appends it after `call getter; [mov rcx,rax;] mov rbx,rax; mov edx,[rax+count]`.
TABLES = {0x08: 'AIState', 0x18: 'AIFunction', 0x28: 'AICallback', 0x38: 'Script'}
SCRIPT_SIGNATURE = '@@YA_JPEAVgCScriptProcessingUnit@@PEAX1_J@Z'


def registrations(pe, getter):
    fns = functions(pe)
    starts = [b for b, _ in fns]
    va, text = text_sections(pe)[0]
    tables = collections.defaultdict(dict)
    for m in re.finditer(rb'(?=\xe8(.{4})(?:\x48\x8b\xc8)?\x48\x8b\xd8\x8b\x50(.))', text, re.S):
        rva = va + m.start()
        if rva + 5 + struct.unpack('<i', m[1])[0] != getter:
            continue
        begin = starts[bisect.bisect_right(starts, rva) - 1]
        names, targets = [], []
        for n in re.finditer(rb'\x48\x8d([\x15\x05])(.{4})', text[begin - va:rva - va], re.S):
            target = begin + n.start() + 7 + struct.unpack('<i', n[2])[0]
            if n[1] == b'\x15':
                text_at = pe.d[pe.off(target):pe.off(target) + 128].split(b'\0')[0].decode('latin1')
                if not text_at.lower().startswith('c:'):
                    names.append(text_at)
            else:
                targets.append(target)
        assert len(names) == 1 and targets, hex(begin)
        table = TABLES[m[2][0]]
        assert names[0] not in tables[table], names[0]
        tables[table][names[0]] = pe.exports.get(targets[-1], hex(targets[-1]))
    calls = sum(1 for m in re.finditer(rb'(?=\xe8(.{4}))', text, re.S)
                if va + m.start() + 5 + struct.unpack('<i', m[1])[0] == getter)
    return tables, calls


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    expected = {'Game.dll': catalogue['module_sha256']['Game.dll'],
                'Engine.dll': catalogue['module_sha256']['Engine.dll'],
                'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
                'scripts/Script_Game.dll': 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'}
    modules = {name: pe_type(str(args.game / 'bin' / name)) for name in expected}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == expected[name], name
    sites = []

    def site(module):
        pe = modules[module]

        def raw(rva, count):
            return pe.d[pe.off(rva):pe.off(rva) + count]

        def check(rva, code, meaning):
            assert raw(rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (module, hex(rva), meaning)
            sites.append(dict(module=module, rva=hex(rva), bytes=code, meaning=meaning))

        def imported(rva, symbol, meaning):
            check(rva, 'ff15', meaning)
            assert pe.iat[rva + 6 + struct.unpack('<i', raw(rva + 2, 4))[0]] == symbol, (hex(rva), meaning)

        def call(rva, target, meaning):
            check(rva, 'e8', meaning)
            assert rva + 5 + struct.unpack('<i', raw(rva + 1, 4))[0] == target, (hex(rva), meaning)

        def string(rva, text):
            assert pe.string_at(rva) == f'"{text}"', (hex(rva), text)

        return check, imported, call, string

    check, imported, call, string = site('Game.dll')
    game_reset, detect = 0x966670, 0x96bdc0

    # Routine = eCScriptProxyScript at +0x20; the class default is "ContinueRoutine".
    string(0xe58148, 'ContinueRoutine')
    check(0x9665b9, '488d15881b4f00', 'PostInitializeProperties: "ContinueRoutine"')
    check(0x9665cb, '488d4b20', 'PostInitializeProperties: Routine proxy at +0x20')
    imported(0x9665d4, 'Engine.dll!?SetScript@eCScriptProxy@@QEAAXAEBVbCString@@@Z', 'default Routine by name')
    check(0x9665e5, '488d8b90000000', 'PostInitializeProperties: ActionString +0x90 = "None"')
    check(0x9665fc, 'c683f000000000', 'PostInitializeProperties: RoutineChanged +0xF0 = false')
    check(0x4f7b63, '488d4f20', 'SetRoutine stores the proxy at +0x20')
    imported(0x4f7b6a, 'Engine.dll!??4eCScriptProxyScript@@QEAAAEAV0@AEBV0@@Z', 'SetRoutine copies the script proxy')

    # Load (project and savegame) resets runtime state and keeps Routine as read.
    call(0x9659c9, game_reset, 'OnPostRead -> GameReset')
    call(0x965999, game_reset, 'OnSaveGameEntityPostRead -> GameReset')
    check(0x96676f, '4488b6f0000000', 'GameReset: RoutineChanged +0xF0 = false')
    call(0x966789, 0x96cbf0, 'GameReset: gCScriptProcessingUnit::GameReset')
    check(0x96678f, '8d563048', 'GameReset: SPU task rebuilt from CurrentTask +0x30')

    # AIContinueRoutine -> DetectDailyRoutineTask: Routine copied, called only when registered.
    check(0x96aa80, 'e93b130000', 'AIContinueRoutine tail-jumps to DetectDailyRoutineTask')
    assert 0x96aa80 + 5 + struct.unpack('<i', bytes.fromhex('3b130000'))[0] == detect
    check(0x96be02, 'ba24000000', 'DetectDailyRoutineTask: owner ScriptRoutine lookup')
    check(0x96be0d, '41ff9098010000', 'DetectDailyRoutineTask: GetPropertySet through vtable+0x198')
    check(0x96be20, '488d5020', 'DetectDailyRoutineTask: Routine proxy +0x20')
    imported(0x96be29, 'Engine.dll!??0eCScriptProxyScript@@QEAA@AEBV0@@Z', 'Routine copied')
    imported(0x96be34, 'Engine.dll!?IsScriptValid@eCScriptProxy@@QEBA_NXZ', 'registered script required')
    check(0x96be3a, '3c01755c', 'unregistered Routine: return without calling anything')
    imported(0x96be75, 'Engine.dll!??ReCScriptProxyScript@@QEBA_JPEAVeCEntity@@0_J@Z',
             'registered Routine is called with the owner entity')

    # Dialog SetRoutine switches the gCNavigation_PS daily routine, not ScriptRoutine.Routine.
    call(0x898660, 0x935b40, 'gCInfoCommandSetRoutine: current navigation routine')
    imported(0x89866b, 'SharedBase.dll!??9bCString@@QEBA_NAEBV0@@Z', 'only a different routine name')
    check(0x8986d2, 'c687f000000001', 'RoutineChanged = true')
    call(0x8986e9, 0x935bf0, 'gCNavigation_PS::SetRoutine(name)')
    call(0x898787, 0x96aa50, 'then AIContinueRoutine')

    # LoadScriptDLL: ScriptInit descriptor, Script table (+0x30/+0x38) -> RegisterScript.
    string(0xe51d48, 'ScriptInit')
    check(0x962cf4, '488d154df04e00', 'LoadScriptDLL: "ScriptInit"')
    imported(0x962d01, 'SharedBase.dll!g_GetProcAddress', 'ScriptInit lookup')
    imported(0x962d82, 'Engine.dll!?RegisterScriptAIState@eCScriptFunctionMap@@QEAAPEAUeSScriptBase@@AEBVbCString@@@Z',
             'descriptor array 0 -> AI states')
    imported(0x962ea3, 'Engine.dll!?RegisterScriptAIFunction@eCScriptFunctionMap@@QEAAPEAUeSScriptBase@@AEBVbCString@@@Z',
             'descriptor array 1 -> AI functions')
    imported(0x962fc4, 'Engine.dll!?RegisterScriptAICallback@eCScriptFunctionMap@@QEAAPEAUeSScriptBase@@AEBVbCString@@@Z',
             'descriptor array 2 -> AI callbacks')
    imported(0x963107, 'Engine.dll!?RegisterScript@eCScriptFunctionMap@@QEAAPEAUeSScriptBase@@AEBVbCString@@@Z',
             'descriptor array 3 -> scripts')
    check(0x9631f7, '453b6638', 'script loop bound = descriptor +0x38')

    # Engine: eCScriptProxyScript::QueryScript trims the name and looks it up in the script table
    # (function map +0x60, GetScript) with bCString::operator==; IsScriptValid needs a function.
    check, imported, call, string = site('Engine.dll')
    imported(0x6b58e6, 'SharedBase.dll!?TrimLeft@bCString@@QEAAXXZ', 'QueryScript trims left')
    imported(0x6b58f1, 'SharedBase.dll!?TrimRight@bCString@@QEAAXXZ', 'QueryScript trims right')
    check(0x6b5927, '488d0db24b5d00', 'QueryScript: function map +0x60 (script table)')
    imported(0x6b5978, 'SharedBase.dll!??8bCString@@QEBA_NAEBV0@@Z', 'QueryScript name compare')
    check(0x6b5770, '488b41084885c0740a488378180074', 'IsScriptValid: entry and function present')
    engine = modules['Engine.dll']
    get_script = engine.d[engine.off(0x6b47b0):engine.off(0x6b47b0) + 4]
    assert get_script == bytes.fromhex('4883c160'), 'GetScript uses map +0x60'

    tables, getter_calls = registrations(modules['scripts/Script_Game.dll'], 0xa46d0)
    counts = {name: len(tables[name]) for name in TABLES.values()}
    assert counts == {'AIState': 246, 'AIFunction': 304, 'AICallback': 79, 'Script': 1238}, counts
    assert sum(counts.values()) == getter_calls, (counts, getter_calls)
    names = collections.Counter(n for t in tables.values() for n in t)
    assert max(names.values()) == 1, 'a name is registered in two tables'
    scripts = tables['Script']
    assert all(s.endswith(SCRIPT_SIGNATURE) for s in scripts.values())
    assert all(n.strip() == n and n for n in scripts)
    corpus = ['ContinueRoutine', 'Rtn_BoneHeap', 'Rtn_CombatTest', 'Rtn_Dead', 'Rtn_LieDead', 'Rtn_Light',
              'Rtn_Player', 'Rtn_Sara', 'Rtn_SitDead', 'Rtn_Test', 'Rtn_Titan', 'Rtn_TitanPlate_01', 'Rtn_Titan_01']
    unregistered = [n for n in corpus if n not in scripts]
    assert unregistered == ['Rtn_Titan'], unregistered
    case_collisions = collections.Counter(n.lower() for n in scripts)
    assert max(case_collisions.values()) == 1
    rtn = sorted(n for n in scripts if n.startswith('Rtn_'))

    found = {name: lookups(pe) for name, pe in modules.items() if name != 'Engine.dll'}
    lookup_counts = {name: len(s) for name, s in found.items()}
    assert lookup_counts == {'Game.dll': 56, 'Script.dll': 105, 'scripts/Script_Game.dll': 0}, lookup_counts
    script_calls = imported_calls(modules['Script.dll'], '@gCScriptRoutine_PS@@')
    script_game_calls = imported_calls(modules['scripts/Script_Game.dll'], '@gCScriptRoutine_PS@@')
    assert not script_game_calls, 'Script_Game imports gCScriptRoutine_PS directly'
    assert (len(script_calls), sum(map(len, script_calls.values()))) == (35, 50), script_calls
    assert 'GetRoutine' not in ''.join(script_calls), 'Routine read through an import'
    # Script.dll writes Routine only through PSRoutine::SetRoutine (one call site).
    set_routine = script_calls['?SetRoutine@gCScriptRoutine_PS@@QEAAXAEBVeCScriptProxyScript@@@Z']
    assert set_routine == ['call 0x2338f1'], set_routine

    report = dict(
        module_sha256=expected, sites=sites,
        routine=dict(offset='0x20', default='ContinueRoutine',
                     reset_on_load='GameReset keeps Routine, zeroes runtime fields',
                     call='DetectDailyRoutineTask: IsScriptValid -> call(owner), else nothing'),
        registration=dict(counts=counts, getter_calls=getter_calls, rtn_scripts=rtn,
                          corpus_values=corpus, unregistered_corpus_values=unregistered,
                          lookup='trimmed, bCString::operator==, Script table only'),
        lookups=lookup_counts, lookup_sites=found,
        script_dll_imports={k: len(v) for k, v in sorted(script_calls.items())},
        script_dll_set_routine_calls=set_routine,
        summary=f'ScriptRoutine consumers: {len(sites)} sites, Script table {counts["Script"]} names '
                f'({len(rtn)} Rtn_*), unregistered corpus values {unregistered}, lookups {lookup_counts}')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
