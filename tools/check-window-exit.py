"""Verify the Rev. 2045 exports and the stock ExitGame call chain."""

from pathlib import Path
import re
import runpy
import struct


ROOT = Path(__file__).resolve().parent.parent
PE = runpy.run_path(str(ROOT / 'tools/pe_disasm.py'))['PE']
source = (ROOT / 'mods/window/main.cpp').read_text(encoding='utf-8')
engine = PE(ROOT.parent / 'bin/Engine.dll')
script = PE(ROOT.parent / 'bin/Script.dll')


def read(module, address, size):
    offset = module.off(address)
    return module.d[offset:offset + size]


header, = struct.unpack_from('<I', engine.d, 0x3c)
stamp, = struct.unpack_from('<I', engine.d, header + 8)
size, = struct.unpack_from('<I', engine.d, header + 24 + 56)
assert f'TimeDateStamp != {stamp:#x}' in source
assert f'SizeOfImage != {size:#x}' in source

for stem, address, export in (
        ('instance', 0x4c64e0, '?GetInstance@eCApplication@@SAAEAV1@XZ'),
        ('window', 0x739610, '?GetWindowHandle@eCMessageHandler@@UEAAPEAUHWND__@@XZ'),
        ('terminate', 0x739600, '?Terminate@eCMessageHandler@@QEAAX_N@Z')):
    guard = re.search(rf'\b{stem}Code\[\] = \{{([^}}]+)\}}', source)[1]
    expected = bytes(int(word, 0) for word in guard.split(','))
    assert engine.exports[address] == export and f'"{export}"' in source
    assert read(engine, address, len(expected)) == expected

assert script.exports[0x236570] == '?ExitGame@World@@QEAAXXZ'
assert read(script, 0x236570, 26).hex() == '4883ec28ff15b63b0600488bc8b2014883c42848ff2586430600'
assert script.iat[0x29a130] == 'Engine.dll!?GetInstance@eCApplication@@SAAEAV1@XZ'
assert script.iat[0x29a910] == 'Engine.dll!?Terminate@eCMessageHandler@@QEAAX_N@Z'
assert read(engine, 0x7ca00, 22).hex() == '488b49184d8bc84c8bc2ba1000000048ff25528f7800'
assert engine.iat[0x805968] == 'USER32.dll!DefWindowProcA'
assert read(engine, 0x4bf3c3, 6).hex() == '807b1300752c'
assert read(engine, 0x4c0537, 8).hex() == '807b13008bf874d6'
print('Window close: verified Engine build and three exports, stock ExitGame and default WM_CLOSE')
