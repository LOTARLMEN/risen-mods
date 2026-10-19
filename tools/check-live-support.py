"""Verify native floor invalidation assumptions independently of the hook's runtime guards."""
import pathlib
import re
import runpy
import struct

root = pathlib.Path(__file__).resolve().parent.parent
PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
# Reuse the alias-aware export reader; its existing checks run too.
prior = runpy.run_path(str(root / 'tools/check-live-spawn.py'))
modules = prior['modules']
names = prior['names']
code = prior['code']
call_import = prior['call_import']
source = (root / 'mods/live-bridge/support.cpp').read_text(encoding='utf-8')
exports = re.findall(r'SUPPORT_API\(\w+,(\w+),"([^"]+)"\)', source)
for module, name in exports:
    assert name in names[module], (module, name)
for module, stamp, image_size in [('game',0x63c9aff6,0x1417000),('engine',0x63ca945d,0xd3a000),
                                  ('script',0x63c9b014,0x4d1000),('base',0x63c569b6,0x25a000)]:
    pe = modules[module]
    header = struct.unpack_from('<I',pe.d,0x3c)[0]
    assert struct.unpack_from('<I',pe.d,header+8)[0] == stamp
    assert struct.unpack_from('<I',pe.d,header+80)[0] == image_size
game, script = modules['game'], modules['script']
call_import(game,0x8eda7e,'?GetEntityFlags@eCEntity@@QEAAAEAUeSEntityFlags@@XZ')
call_import(game,0x8db4a5,'??4bCMatrix@@QEAAAEAV0@AEBV0@@Z')
call_import(game,0x8e589f,'?IsEqual@bCMatrix@@QEBA_NAEBV1@@Z')
assert code(game,0x8db49e,7) == bytes.fromhex('48 8d 8b 10 02 00 00')
assert code(game,0x8e5898,7) == bytes.fromhex('48 8d 8f 10 02 00 00')
assert code(game,0x8e55a3,7) == bytes.fromhex('f6 87 74 01 00 00 02')
assert code(game,0x8e55c1,14) == bytes.fromhex('e8 8a f2 ff ff 41 3a c5 0f 85 68 0a 00 00')
assert code(game,0x8f4e66,7) == bytes.fromhex('80 89 74 01 00 00 02')
assert code(game,0x8f4e70,5) == bytes.fromhex('80 fa 01 75 44')
assert code(script,0x21a94d,4) == bytes.fromhex('48 8d 48 30')
assert code(script,0x1e736e,5) == bytes.fromhex('ba 15 00 00 00')
assert code(game,0x8e03a0,8) == bytes.fromhex('48 8d 81 30 01 00 00 c3')
assert code(game,0x8f4ed0,7) == bytes.fromhex('8b 81 78 01 00 00 c3')
assert code(game,0x8f3d76,6) == bytes.fromhex('89 bb 78 01 00 00')
assert code(game,0x8e5517,13) == bytes.fromhex('ba 04 00 00 00 48 8b cf e8 7c e6 00 00')
print(f'{len(exports)} support exports, 4 PE identities, native support snapshot/idle early return/deferred invalidation verified')
