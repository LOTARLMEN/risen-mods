"""Read-only Rev.2045 Skills value domain: native min/max table, clamps and the XP/level relation.

Evaluates the ms_arrSkillInfos static initializer argument registers and compares the result with
risen-formats `skills::NATIVE_RANGES`; pins GetSkillValue/GetSkillMaxValue and Script_Game GetXPNext.
Evidence for OpenSpec 2.2b step 3a; not an edit authorization.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct
import subprocess
import sys

INFOS = 0x127F910  # gCSkills_PS::ms_arrSkillInfos, 34 entries of 0x80 bytes
INIT = 0x478900
ENTRY_CTOR = 0x7355a0  # +0 = edx (min), +4 = r8d (max), +8 = r9d (default)
SCRIPT_GAME_SHA = 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'


def disasm(root, dll, rva, lines):
    out = subprocess.run([sys.executable, '-I', str(root / 'tools/pe_disasm.py'), str(dll), hex(rva), str(lines)],
                         capture_output=True, text=True, check=True).stdout
    return [re.match(r'([0-9a-f]{8})\s+(.*?)\s*(;.*)?$', l).groups()[:2] for l in out.splitlines()[1:]]


def initializer_table(rows):
    """Tiny register evaluator for the constant-argument call sequence of the initializer."""
    regs, table = {}, {}
    alias = {'edx': 'rdx', 'r8d': 'r8', 'r9d': 'r9', 'rdx': 'rdx', 'r8': 'r8', 'r9': 'r9', 'rcx': 'rcx'}
    for rva, text in rows:
        if text == 'ret' or len(table) == 34:
            break
        m = re.match(r'(\w+)\s+(\w+),(.*)$', text)
        call = re.match(r'call\s+([0-9A-F]{16})', text)
        if call and int(call.group(1), 16) - 0x180000000 == ENTRY_CTOR:
            index, rem = divmod(regs['rcx'] - INFOS, 0x80)
            assert rem == 0 and 0 <= index < 34 and index not in table, (rva, hex(regs['rcx']))
            signed = lambda v: struct.unpack('<i', struct.pack('<I', v & 0xffffffff))[0]
            table[index] = (signed(regs['rdx']), signed(regs['r8']), signed(regs['r9']))
            continue
        if not m or m.group(2) not in alias:
            continue
        op, dst, src = m.group(1), alias[m.group(2)], m.group(3).strip()
        if op == 'xor' and alias.get(src) == dst:
            regs[dst] = 0
        elif op == 'mov' and re.fullmatch(r'[0-9A-F]+h?', src):
            regs[dst] = int(src.rstrip('h'), 16)
        elif op == 'mov' and src in alias:
            regs[dst] = regs[alias[src]]
        elif op == 'lea':
            a = re.fullmatch(r'\[(\w+)([+-])([0-9A-F]+)h?\]', src)
            b = re.fullmatch(r'\[([0-9A-F]{16})h?\]', src)
            if a and alias.get(a.group(1)) in regs:
                delta = int(a.group(3), 16)
                regs[dst] = regs[alias[a.group(1)]] + (delta if a.group(2) == '+' else -delta)
            elif b:
                regs[dst] = int(b.group(1), 16) - 0x180000000
            else:
                regs.pop(dst, None)
        else:
            regs.pop(dst, None)
    assert sorted(table) == list(range(34)), sorted(table)
    return [table[i] for i in range(34)]


def rust_ranges(root):
    text = (root / 'rust/risen-formats/src/property_sets/skills.rs').read_text()
    body = re.search(r'NATIVE_RANGES: \[\(i32, i32\); SKILL_COUNT\] = \[(.*?)\];', text, re.S).group(1)
    return [(int(a), int(b)) for a, b in re.findall(r'\((-?\d+), (-?\d+)\)', body)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    game_dll, script_dll = args.game / 'bin/Game.dll', args.game / 'bin/scripts/Script_Game.dll'
    game, script = PE(str(game_dll)), PE(str(script_dll))
    assert hashlib.sha256(game.d).hexdigest() == catalogue['module_sha256']['Game.dll']
    assert hashlib.sha256(script.d).hexdigest() == SCRIPT_GAME_SHA

    def check(pe, rva, code):
        assert pe.d[pe.off(rva):pe.off(rva) + len(bytes.fromhex(code))] == bytes.fromhex(code), hex(rva)

    def f32(pe, rva):
        return struct.unpack('<f', pe.d[pe.off(rva):pe.off(rva) + 4])[0]

    # GetSkillValue: total = base + modifier; when max > 0 clamp to max, then raise to info min.
    check(game, 0x97808c, '8b849fa800000003449f20')
    check(game, 0x978097, '85d27e183bd00f4cc2')
    check(game, 0x9780ab, '8b0c113bc80f4fc1')
    # GetSkillMaxValue: HP -> Stat_HP, MP -> Stat_MP, XP -> f(level), others -> info max (+4).
    check(game, 0x9780fe, 'ba02000000e8')
    assert [f32(game, r) for r in (0xf632a0, 0xf63238, 0xf631e8, 0xf63378)] == [2.0, 1.0, 0.5, 500.0]
    check(game, 0x97813f, '4863c2488d0dcb779000')  # lea rcx, ms_arrSkillInfos+4
    # Script_Game GetXPNext: trunc((LV + 2) * 0.5 * 500 * (LV + 1)); compared with XP on change.
    check(script, 0xb2483, '8d43018d4b02')
    assert [f32(script, r) for r in (0x27f448, 0x27f53c)] == [0.5, 500.0]
    check(script, 0xb22ca, '483bd80f8c')  # cmp rbx(XP), rax(GetXPNext); jl skip level-up
    check(script, 0x4b04, '488d15fd542100')  # proxy name "GetXPNext"

    native = initializer_table(disasm(root, game_dll, INIT, 900))
    ranges = [(lo, hi) for lo, hi, _ in native]
    assert ranges == rust_ranges(root), 'skills::NATIVE_RANGES differs from Game.dll'
    xp_next = {lv: int((lv + 2.0) * 0.5 * 500.0 * (lv + 1.0)) for lv in (0, 1, 2, 10, 40)}
    report = dict(module_sha256={'Game.dll': catalogue['module_sha256']['Game.dll'],
                                 'scripts/Script_Game.dll': SCRIPT_GAME_SHA},
                  infos=hex(INFOS), initializer=hex(INIT),
                  table=[dict(index=i, min=lo, max=hi, default=d) for i, (lo, hi, d) in enumerate(native)],
                  xp_next_samples=xp_next,
                  summary='Skills domain: 34 native (min,max,default) entries match skills::NATIVE_RANGES; '
                          'max<=0 disables both clamps; XP max = GetXPNext = 250*(LV+1)*(LV+2).')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
