"""Read-only Rev.2045 provenance for the offline compatibility policy."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

FUNCTIONS = {
    '?ReadSaveGame@gCDynamicLayer@@': 0x8cfb10,
    '?ReadSaveGame@gCSector@@': 0x990c10,
    '?ReadSaveGame@gCWorld@@': 0x995b80,
    '?GetSaveGameRelevance@gCSectorPersistence_PS@@': 0x99a8c0,
    '?UpdateSectors@gCSectorPersistence_PS@@': 0x99aa20,
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    expected = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())['module_sha256']['Game.dll']
    pe_type = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    pe = pe_type(str(args.game / 'bin/Game.dll'))
    digest = hashlib.sha256(pe.d).hexdigest()
    assert digest == expected, 'Game.dll differs from the reviewed Rev.2045 image'
    exports = (root / 'notes/exports/Game.txt').read_text(encoding='utf-8-sig')
    evidence = {'module_sha256': digest, 'functions': [], 'calls': []}
    for symbol, rva in FUNCTIONS.items():
        found = re.findall(r'^([0-9a-fA-F]+)\t' + re.escape(symbol) + r'[^\t]*\t', exports, re.M)
        assert found and all(int(value, 16) == rva for value in found), (symbol, found)
        assert pe.exports[rva].startswith(symbol), symbol
        evidence['functions'].append({'symbol': symbol, 'rva': hex(rva)})
    for rva, symbol in [
        (0x8cfb5d, '?GetFileName@eCProcessibleElement@@'),
        (0x8cfb6c, '??$g_GetHashValue@VbCString@@@@'),
        (0x8cfb97, '??8bCString@@'),
    ]:
        at = pe.off(rva)
        assert pe.d[at:at + 2] == b'\xff\x15', hex(rva)
        target = rva + 6 + struct.unpack_from('<i', pe.d, at + 2)[0]
        imported = pe.iat[target]
        assert imported.split('!', 1)[1].startswith(symbol), (hex(rva), imported)
        evidence['calls'].append({'rva': hex(rva), 'import': imported})
    at = pe.off(0x995feb)
    assert pe.d[at] == 0xe8
    assert 0x995feb + 5 + struct.unpack_from('<i', pe.d, at + 1)[0] == 0x99aa20
    at = pe.off(0x99a8c0)
    assert pe.d[at:at + 6] == bytes.fromhex('b802000000c3')
    evidence['world_read_calls_update_sectors'] = True
    evidence['persistence_savegame_relevance'] = 2
    args.out.write_text(json.dumps(evidence, indent=2) + '\n', encoding='utf-8')
    print('5 native exports / 3 IAT calls / UpdateSectors call / relevance=2 / exact SHA256 verified')


if __name__ == '__main__':
    main()
