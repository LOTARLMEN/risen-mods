"""Verify the AutoLoot registration reads against the installed Rev. 2045 engine."""
from pathlib import Path
import re
import runpy
import struct

root = Path(__file__).resolve().parents[1]
pe = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
bin_dir = root.parent / 'bin'
source = (root / 'mods/autoloot/game.cpp').read_text(encoding='utf-8')
engine = pe(bin_dir / 'Engine.dll')
header, = struct.unpack_from('<I', engine.d, 0x3c)
assert struct.unpack_from('<I', engine.d, header + 8)[0] == 0x63ca945d
assert struct.unpack_from('<I', engine.d, header + 24 + 56)[0] == 0xd3a000
for address, field in ((0x69f360, 'getReg'), (0x69f0a3, 'getId')):
    pattern = re.search(rf'\b{field}\[\] = \{{([^}}]+)\}}', source)[1]
    code = bytes(int(x, 0) for x in pattern.split(','))
    start = engine.off(address)
    assert engine.d[start:start + len(code)] == code, field
assert engine.exports[0x69f090].startswith('?GetID@eCDynamicEntity@@')
assert engine.exports[0x69f360].startswith('?GetEntityID@eCDynamicEntity@@')
for module in ('Engine', 'Game', 'Script'):
    exports = set(pe(bin_dir / (module + '.dll')).exports.values())
    for symbol in re.findall(r'Resolve\(\w+, "' + module + r'", (?!g\.)\w+, "([^"]+)"', source):
        assert symbol in exports, symbol
print('AutoLoot: Rev. 2045 registration, ID, scene and session exports OK')
