"""Read-only Rev.2045 provenance for compatibility, activation and savegame layouts."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

# Reviewed while tracing the saved-map equality call; this image uses byte comparison.
SHARED_BASE_SHA256 = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'

FUNCTIONS = {
    '?ReadSaveGame@gCDynamicLayer@@': 0x8cfb10,
    '?ReadSaveGame@gCSector@@': 0x990c10,
    '?ReadSaveGame@gCWorld@@': 0x995b80,
    '?GetSaveGameRelevance@gCSectorPersistence_PS@@': 0x99a8c0,
    '?UpdateSectors@gCSectorPersistence_PS@@': 0x99aa20,
    '?Activate@gCWorld@@': 0x994760,
    '?DoAfterWorldActivate@gCWorld@@': 0x994090,
    '?Invalidate@gCWorld@@': 0x999390,
    '?OnRead@gCSector@@': 0x991450,
    '?OnEnable@gCSector@@': 0x991d50,
    '?Enable@gCSector@@': 0x991dd0,
    '?UpdateSector@gCSectorPersistence_PS@@': 0x99abd0,
    '?CollectSectors@gCSectorPersistence_PS@@': 0x99a5d0,
    '?OnWrite@gCSectorPersistence_PS@@': 0x99a710,
    '?ReadSaveGameHeader@gCSaveGameManager@@': 0x99b320,
    '?WriteSaveGame@gCSaveGameManager@@': 0x99b4c0,
    '?Read@gCSaveGame@@': 0x99ac50,
    '?Write@gCSaveGame@@': 0x99ae20,
    '?WriteSaveGame@gCWorld@@': 0x9960b0,
    '?WriteSaveGame@gCDynamicLayer@@': 0x8cfc20,
    '?OnRead@gCSectorPersistence_PS@@': 0x99a7d0,
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    expected = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())['module_sha256']
    pe_type = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    pe = pe_type(str(args.game / 'bin/Game.dll'))
    digest = hashlib.sha256(pe.d).hexdigest()
    assert digest == expected['Game.dll'], 'Game.dll differs from the reviewed Rev.2045 image'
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
    for rva, target in [
        (0x994d14, 0x991dd0),  # Activate: Enable(EnabledOnStartup)
        (0x994d93, 0x997fe0),  # then CreateWorldMCP
        (0x994dd4, 0x99aa20),  # then gated UpdateSectors
        (0x9940c1, 0x99aa20),  # DoAfterWorldActivate, same gate
        (0x995feb, 0x99aa20),  # ReadSaveGame, same gate
        (0x991e67, 0x99abd0),  # Enable delegates to UpdateSector
        (0x99abec, 0x991d50),  # UpdateSector only switches, does not rewrite entries
        (0x99aab9, 0x991d50),  # UpdateSectors applies the current entry
        (0x99a736, 0x99a5d0),  # OnWrite rebuilds entries from current sector states
        (0x999cdf, 0x999390),  # fresh world constructor calls Invalidate
        (0x99b549, 0x99ae20),  # manager writes metadata
        (0x99b577, 0x9960b0),  # then the world
        (0x99b48c, 0x99ac50),  # manager reads metadata after seeking to TOC+0x10
        (0x99b6fd, 0x99b320),  # OpenSaveGame validates/decompresses header
    ]:
        at = pe.off(rva)
        assert pe.d[at] == 0xe8, hex(rva)
        assert rva + 5 + struct.unpack_from('<i', pe.d, at + 1)[0] == target
        evidence['calls'].append({'rva': hex(rva), 'target': hex(target)})
    evidence['activation_bytes'] = []
    for rva, expected_bytes in [
        (0x994d0d, '0fb65730'),          # startup property is +0x30
        (0x991482, '488d5633'),          # SEC OnRead reads enabled at +0x33
        (0x991d5a, '885133'),            # OnEnable writes +0x33
        (0x994dc8, '80be90000000017508'),  # Activate skips list unless world+0x90 == 1
        (0x9940b5, '80bb90000000017508'),  # DoAfterWorldActivate, same condition
        (0x9993d0, '888590000000'),      # Invalidate clears the flag (AL=0 above)
        (0x995b94, 'c6819000000001'),    # ReadSaveGame sets it
        (0x996040, '4088bb90000000'),    # ReadSaveGame clears it again (DIL=0)
        (0x49a0c0, '488d4130c3'),        # GetEnabledOnStartup (shared getter body)
        (0x99a66c, '0fb64633'),          # CollectSectors reads current enabled
    ]:
        at = pe.off(rva)
        value = bytes.fromhex(expected_bytes)
        assert pe.d[at:at + len(value)] == value, (hex(rva), pe.d[at:at + len(value)].hex())
        evidence['activation_bytes'].append({'rva': hex(rva), 'bytes': value.hex()})
    at = pe.off(0x99a8c0)
    assert pe.d[at:at + 6] == bytes.fromhex('b802000000c3')
    evidence['world_read_calls_update_sectors'] = True
    evidence['persistence_savegame_relevance'] = 2
    engine = pe_type(str(args.game / 'bin/Engine.dll'))
    engine_digest = hashlib.sha256(engine.d).hexdigest()
    assert engine_digest == expected['Engine.dll'], 'Engine.dll differs from reviewed Rev.2045 image'
    evidence['engine_sha256'] = engine_digest
    evidence['context_functions'] = []
    for symbol, rva in [('?ReadSaveGame@eCEntityDynamicContext@@', 0x69bde0),
                        ('?WriteSaveGame@eCEntityDynamicContext@@UEAA?AW4bEResult@@', 0x69c330),
                        ('?WriteSaveGame@eCEntityDynamicContext@@UEAA_N', 0x69c530),
                        ('?IsNativeSaveGameEntity@eCDynamicEntity@@', 0x69f080),
                        ('?GetID@eCDynamicEntity@@', 0x69f090),
                        ('?GetCreatorID@eCDynamicEntity@@', 0x6a0a80),
                        ('?SetID@eCDynamicEntity@@', 0x69f210),
                        ('?ReadSaveGame@eCDynamicEntity@@', 0x6a0ae0),
                        ('?WriteSaveGame@eCDynamicEntity@@', 0x6a0550)]:
        assert engine.exports[rva].startswith(symbol), (symbol, hex(rva))
        evidence['context_functions'].append({'symbol':symbol, 'rva':hex(rva)})
    evidence['reader_bytes'] = []
    for module, binary, rva, value in [
        ('Game.dll', pe, 0x99b372, '813e5249534e'),
        ('Game.dll', pe, 0x99b37e, '817e0453473031'),
        ('Game.dll', pe, 0x99b38e, '83e002'),       # compression flag
        ('Game.dll', pe, 0x99b541, 'c74424301c000000'), # metadata starts at 28
        ('Game.dll', pe, 0x995bae, '41b810000000'), # 16-byte world header
        ('Game.dll', pe, 0x8cfc9a, '2bf5'),       # block offset relative to world origin
        ('Engine.dll', engine, 0x69be08, '41b808000000'), # 8-byte context header read
        ('Engine.dll', engine, 0x69c458, '41b808000000'), # 8-byte context header write
        ('Engine.dll', engine, 0x69c3b2, '412bce'), # payload size after header
        ('Engine.dll', engine, 0x69bef8, '41b841000000'), # 65-byte record header read
        ('Engine.dll', engine, 0x69c661, '41b841000000'), # 65-byte record header write
        ('Engine.dll', engine, 0x69bf5a, '807d0300'), # native flag at record +60
        ('Engine.dll', engine, 0x69c0e4, '8b55044533c04903d4'), # next = payload start + size at +61
        ('Engine.dll', engine, 0x69c7fe, '2bcb894dec'), # size = end - payload start
        ('Engine.dll', engine, 0x69c751, '0fb686e0010000488b4d8f24018845eb'), # IsNative flag -> +60
        ('Engine.dll', engine, 0x69f080, '0fb681e00100002401c3'), # native flag getter
        ('Engine.dll', engine, 0x69c825, '488b9ed8010000'), # creator proxy used for third ID
    ]:
        at = binary.off(rva)
        value = bytes.fromhex(value)
        assert binary.d[at:at+len(value)] == value, (module,hex(rva),binary.d[at:at+len(value)].hex())
        evidence['reader_bytes'].append({'module':module, 'rva':hex(rva), 'bytes':value.hex()})
    shared = pe_type(str(args.game / 'bin/SharedBase.dll'))
    shared_digest = hashlib.sha256(shared.d).hexdigest()
    assert shared_digest == SHARED_BASE_SHA256, 'SharedBase.dll differs from reviewed image'
    assert shared.exports[0xaf100].startswith('??8bCString@@QEBA_NAEBV0@@')
    at = shared.off(0xaf13e)
    assert shared.d[at] == 0xe8
    assert 0xaf13e + 5 + struct.unpack_from('<i',shared.d,at+1)[0] == 0x3ced0
    for rva, value in [(0x3cee2,'3a0411'),(0x3cf23,'483b0411')]:
        at = shared.off(rva)
        value = bytes.fromhex(value)
        assert shared.d[at:at+len(value)] == value, hex(rva)
    evidence['saved_key_comparison'] = {'module_sha256':shared_digest,'equality_export':'0xaf100',
        'byte_comparison_helper':'0x3ced0','call':'0xaf13e','case_sensitive':True}
    shared_exports = (root / 'notes/exports/SharedBase.txt').read_text(encoding='utf-8-sig')
    assert re.search(r'^000210f0\t\?\?8bCPropertyID@@', shared_exports, re.M)
    at = shared.off(0x210f0)
    equality = bytes.fromhex('8b023901751b8b420439410475138b4208394108750b8b420c39410c7503b001c332c0c3')
    assert shared.d[at:at+len(equality)] == equality
    evidence['property_id_comparison'] = {'equality_export':'0x210f0','guid_bytes_compared':16,'extra_compared':False}
    evidence['entity_record_calls'] = []
    for rva, target in [(0x69bffd, 0x6a0ae0), (0x69c1e1, 0x6a48a0),
                        (0x69c282, 0x6a0ae0), (0x69c2b2, 0x69d3e0), (0x69c7e7, 0x6a0550)]:
        at = engine.off(rva)
        assert engine.d[at] == 0xe8
        assert rva+5+struct.unpack_from('<i', engine.d, at+1)[0] == target
        evidence['entity_record_calls'].append({'rva':hex(rva),'target':hex(target)})
    for slot, target in [(0x148,0x69f090), (0x278,0x69f210)]:
        assert struct.unpack_from('<Q',engine.d,engine.off(0x9cfcb0+slot))[0] == 0x180000000+target
    evidence['entity_record_layout'] = {'header_bytes':65,'self_id':0,'parent_id':20,
        'creator_id':40,'native_flag':60,'payload_size':61,'payload_size_excludes_header':True,
        'dynamic_entity_get_id_slot':'0x148','dynamic_entity_set_id_slot':'0x278'}
    evidence['payload_bytes'] = []
    images = {'Engine.dll':engine, 'Game.dll':pe, 'SharedBase.dll':shared}
    for module, rva, value in [
        ('Engine.dll', 0x6a0567, 'bad6000000'),       # writer version 214
        ('Engine.dll', 0x6a0587, 'f687e001000002'),   # geometry flag
        ('Engine.dll', 0x6a06dc, '4c8b06488bce41ff5008'), # saved set version getter
        ('Engine.dll', 0x6a06f2, '488b06488bceff90e8000000'), # saved type getter
        ('Engine.dll', 0x6a0709, '83fb02'),         # object encoding by relevance=2
        ('Engine.dll', 0x6a082b, '412bd6'),         # object length excludes its u32
        ('Engine.dll', 0x6a0981, '412bd6'),         # native length excludes its u32
        ('Engine.dll', 0x6a0b2d, 'b8d6000000'),     # exact reader version 214
        ('Engine.dll', 0x6a0d98, '0fb6540f0180faff740d'), # type-indexed map, missing=ff
        ('Engine.dll', 0x6a0dd7, '83f802'),         # CURRENT class relevance, not saved version
        ('Engine.dll', 0x6a0f34, '83f801'),
        ('SharedBase.dll', 0x2d33f, '41b840000000'), # matrix 64 bytes
        ('SharedBase.dll', 0x1c52f, '41b818000000'), # box 24 bytes
        ('SharedBase.dll', 0x1b78f, '41b810000000'), # sphere 16 bytes
        ('SharedBase.dll', 0x39b85, 'be01000000'),   # accessor version 1
        ('SharedBase.dll', 0xa3f38, '41b802000000'), # read u16 accessor version
        ('SharedBase.dll', 0xa3f4c, '41b801000000'), # read byte presence
        ('SharedBase.dll', 0xa3f58, '807c243801'),   # present == 1
        ('SharedBase.dll', 0xa77c7, 'bd01000000'),   # type descriptor version 1
        ('SharedBase.dll', 0xa77ee, '40886c2430'),   # type descriptor flag 1, then class name
    ]:
        image = images[module]
        at = image.off(rva)
        value = bytes.fromhex(value)
        assert image.d[at:at+len(value)] == value, (module,hex(rva))
        evidence['payload_bytes'].append({'module':module,'rva':hex(rva),'bytes':value.hex()})
    for rva, symbol in [(0x39b70,'?Write@bCAccessorPropertyObject@@'),
                        (0xa3f20,'?Read@bCAccessorPropertyObject@@'),
                        (0xa77b0,'?WriteObject@bCPropertyObjectTypeBase@@'),
                        (0xa7510,'?ReadObject@bCPropertyObjectTypeBase@@')]:
        assert shared.exports[rva].startswith(symbol)
    profiles = json.loads((root/'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())
    assert profiles['module_sha256'] == expected
    assert profiles['version'] == 1
    assert len(profiles['profiles']) == len({p['type_id'] for p in profiles['profiles']}) == 19
    evidence['saved_set_profiles'] = []
    for profile in profiles['profiles']:
        image = images[profile['module']]
        vtable = profile['vtable_rva']
        assert image.exports[vtable].startswith('??_7'+profile['class_name']+'@@6B')
        for field, slot, value in [('type_getter_rva',0xe8,profile['type_id']),
                                   ('relevance_getter_rva',0x170,2 if profile['encoding']=='Object' else 1)]:
            target = profile[field]
            assert struct.unpack_from('<Q',image.d,image.off(vtable+slot))[0] == image.base+target
            at = image.off(target)
            assert image.d[at:at+6] == b'\xb8'+struct.pack('<I',value)+b'\xc3'
        evidence['saved_set_profiles'].append(profile)
    # Native load order replayed by EditPlan::savegame_impact_with_load_order.
    evidence['load_order'] = []
    for rva, symbol in [(0x995e79, '?GetEntity@eCSceneAdmin@@'),   # removed IDs first
                        (0x995ea8, '?Kill@eCEntity@@'),
                        (0x995ec4, '?KillEntities@eCEntityAdmin@@'),  # flushed before layers
                        (0x995767, '?Contains@bCString@@')]:         # SysDyn reorder test
        at = pe.off(rva)
        assert pe.d[at:at + 2] == b'\xff\x15', hex(rva)
        imported = pe.iat[rva + 6 + struct.unpack_from('<i', pe.d, at + 2)[0]]
        assert imported.split('!', 1)[1].startswith(symbol), (hex(rva), imported)
        evidence['load_order'].append({'module': 'Game.dll', 'rva': hex(rva), 'import': imported})
    for image, module, rva, target in [
        (pe, 'Game.dll', 0x8cfb30, 0x8d0110),  # layer read skips IsSysTempLayer
        (pe, 'Game.dll', 0x9959e8, 0x996ed0),  # OnRead imports sectors in reordered list order
        (pe, 'Game.dll', 0x996fec, 0x9967f0),  # ImportSector appends via InsertSector
        (pe, 'Game.dll', 0x9914e4, 0x991a10),  # SEC OnRead imports layers in file order
        (engine, 'Engine.dll', 0x69c0d1, 0x6a5dd0),  # missing creator kills the new entity
    ]:
        at = image.off(rva)
        assert image.d[at] == 0xe8, hex(rva)
        assert rva + 5 + struct.unpack_from('<i', image.d, at + 1)[0] == target, hex(rva)
        evidence['load_order'].append({'module': module, 'rva': hex(rva), 'target': hex(target)})
    for image, module, rva, value in [
        (pe, 'Game.dll', 0x995f3d, '807f3100'),        # sector +0x31 gate
        (pe, 'Game.dll', 0x4a5e90, '488d4131c3'),      # GetSaveGameRelevant = +0x31
        (pe, 'Game.dll', 0x995f6a, 'ff9090010000'),    # layer vtable +0x190
        (pe, 'Game.dll', 0x8cfbe1, 'ff9020010000'),    # context vtable +0x120
        (engine, 'Engine.dll', 0x69c05e, '4533ff'),    # parent miss leaves null
        (engine, 'Engine.dll', 0x69c2a3, '4d85ff'),    # attach only with a parent
    ]:
        at = image.off(rva)
        value = bytes.fromhex(value)
        assert image.d[at:at + len(value)] == value, (module, hex(rva))
        evidence['load_order'].append({'module': module, 'rva': hex(rva), 'bytes': value.hex()})
    assert struct.unpack_from('<Q', pe.d, pe.off(0xf30488 + 0x190))[0] == pe.base + 0x8cfb10
    at = pe.off(0x99575a)
    text = 0x99575a + 7 + struct.unpack_from('<i', pe.d, at + 3)[0]
    assert pe.d[pe.off(text):pe.off(text) + 7] == b'SysDyn\0'
    assert b'SysDynTemp\0' in pe.d
    args.out.write_text(json.dumps(evidence, indent=2) + '\n', encoding='utf-8')
    print(f"{len(FUNCTIONS)} native exports / {len(evidence['calls'])} calls / "
          f"{len(evidence['activation_bytes'])} activation sites / "
          f"{len(evidence['context_functions'])} context/entity exports / {len(evidence['reader_bytes'])} reader sites / "
          f"{len(evidence['entity_record_calls'])} record calls / {len(evidence['saved_set_profiles'])} saved-set profiles / "
          f"{len(evidence['payload_bytes'])} payload sites / {len(evidence['load_order'])} load-order sites / GUID equality / exact saved-key equality / 3 module SHA256 verified")


if __name__ == '__main__':
    main()
