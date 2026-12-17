"""Pin Rev.2045 template loading, registration and boundary dispatch."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


ENGINE_HASH = '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76'
SHARED_HASH = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'

ENGINE_SPANS = (
    ('Load', 0x6abc20, 0x6ac19c, '6a019af03f0b398fe9514c033b97b0ac03980f33b4ce7bafa6174620ba9e2d86'),
    ('ReadTemplateEntityDependency', 0x6ac320, 0x6ac4c7, 'efe42f667cb1c21078f3a34a0ef3a81853e51939b9db292769faf494f03172dd'),
    ('ReadContent', 0x6acc20, 0x6ad1c2, '27405620aa4fb31da543f133eda75d5b91db538447eece9ea8e1f03d9c257112'),
    ('ReadHeader', 0x6ad1d0, 0x6ad6c0, '00f7dfc02864b181fc80168c0c086e14c00e6ef00c71f61667600df28e4476c6'),
    ('ReadAll', 0x6ad6d0, 0x6ada38, '2e58b94ce95352e6251bc0522b415ef95551d1355e3a33a8fd2465831384a47b'),
    ('FlattenChildTree', 0x6ada40, 0x6ada9f, '59c5b584c95aaa05692d2ac1db7a9d174446395fdfa55deda0f1658d16ff5575'),
    ('OnRead', 0x6adab0, 0x6add0d, '342b80331ed9d130e5f1e879156ff118b854e20eb360712d27b7e65b09a3cb18'),
    ('ReadSkipData', 0x6add20, 0x6adeb3, '2d0eb5a75b7b03648da986a0a587ee6987e959d45f0ba8508a6cdfd79149a048'),
    ('GetRefTemplate', 0x6adfc0, 0x6ae013, 'b987d24b3bb11b0fb44eace97ed009bf98089486164fcf982187db48b9067fa4'),
    ('GetEntity', 0x697b80, 0x697c04, '5d991a4d9eb2989641ea228276277ac609dfcbdec6de4d0b137b390ee8144a04'),
    ('RegisterEntity', 0x697ed0, 0x698077, 'a97a98b6b0e3469a43c16a89d572b35349f31ed0f852c1d6e0f97a67c0f8e020'),
    ('PatchEntity', 0x6af050, 0x6af52c, '5e3f861a8d0133df58fd79afd761028522188db84d5da0f90055981b45686f34'),
    ('AttachChild', 0x69d3e0, 0x69d48d, 'da25d7707cbfedf9574ffa0b8b3f516199818e031428a0d332bbbc13d5adad2f'),
    ('CreateFromTemplate', 0x6a48a0, 0x6a4a4b, 'bfebb44aa92833213c94c991d959cd300a37da8c5167c173057490c355c5faa3'),
    ('CreateFromTemplateByID', 0x6a5840, 0x6a588b, '3a4a09c3b0f107b98e7ad2e5d1f94f828d2494afe8485d4c06f52379860d59a6'),
    ('OnPatchWithTemplate', 0x6a56b0, 0x6a575b, 'aa8e64a643e91a75ca1af7eebf6ffdb6992549c2f0905901254709a626d4fb32'),
    ('SetPropertySets', 0x6a53a0, 0x6a569c, '30fd0181bf6c8ad80117c8ac09c7719abfb5e7fedc1cb91be0d350fa26e58743'),
    ('CalculateLocalNode', 0x6af560, 0x6af611, '48e30a8c81f91ddde7a250026c26bd4ba292b5f71cd6256dbafcfd0ad7093117'),
    ('DynamicOnUpdateBoundary', 0x69e070, 0x69e18d, '2423bd4ef2b85c1b813aefa9174a9d170bd8c311d967958918c36bc51c8c2c68'),
)


def read_bytes(pe, rva, length):
    offset = pe.off(rva)
    return pe.d[offset:offset + length]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    PE = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    engine = PE(str(args.game / 'bin/Engine.dll'))
    shared = PE(str(args.game / 'bin/SharedBase.dll'))
    assert hashlib.sha256(engine.d).hexdigest() == ENGINE_HASH, 'Wrong Engine.dll'
    assert hashlib.sha256(shared.d).hexdigest() == SHARED_HASH, 'Wrong SharedBase.dll'

    sites, vtables, footprints, types = [], [], [], []
    for pe, module, spans in (
        (engine, 'Engine.dll', ENGINE_SPANS),
        (shared, 'SharedBase.dll', (
            ('ReadPropertyID', 0xa6250, 0xa6294, '2d92489c3ef152f6f727ac30ebd72c26ce9b2fbcf3a2f986ee0abdf7a55e8b2d'),
        )),
    ):
        for name, begin, end, digest in spans:
            assert hashlib.sha256(read_bytes(pe, begin, end - begin)).hexdigest() == digest, name
            footprints.append(dict(module=module, name=name, rva=hex(begin), size=end - begin, sha256=digest))

    def check(at, code, meaning, *, pe=engine, module='Engine.dll'):
        expected = bytes.fromhex(code)
        actual = read_bytes(pe, at, len(expected))
        assert actual == expected, (module, hex(at), meaning, actual.hex())
        site = dict(module=module, rva=hex(at), bytes=code, meaning=meaning)
        sites.append(site)
        return site

    def direct(at, target, meaning, opcode='e8'):
        site = check(at, opcode, meaning)
        assert at + 5 + struct.unpack('<i', read_bytes(engine, at + 1, 4))[0] == target, site
        site['target'] = hex(target)

    def imported(at, name, meaning):
        site = check(at, 'ff15', meaning)
        target = at + 6 + struct.unpack('<i', read_bytes(engine, at + 2, 4))[0]
        assert engine.iat[target] == name, site
        site['import'] = name

    for class_name, slots in (
        ('eCTemplateEntity', {0x110: 0x6ae720, 0x188: 0x6a53a0, 0x1c0: 0x6a2330,
                              0x228: 0x6ae020, 0x230: 0x6ad1d0, 0x238: 0x6acc20,
                              0x240: 0x6add20, 0x248: 0x6ad6d0}),
        ('eCDynamicEntity', {0x130: 0x69e350, 0x140: 0x69fce0, 0x168: 0x69f370, 0x1b0: 0x69f930,
                             0x1b8: 0x6a56b0, 0x1c0: 0x69e070, 0x2c0: 0x69e980, 0x2e0: 0x69e1a0}),
        ('eCEntityPropertySet', {0x190: 0x6b0760, 0x240: 0x6b03f0}),
        ('eCCollisionShape_PS', {0x190: 0x6b0760, 0x240: 0x652b00}),
        ('eCRigidBody_PS', {0x190: 0x6b0760, 0x240: 0x658820}),
    ):
        table = next(rva for rva, name in engine.exports.items() if name == f'??_7{class_name}@@6B@')
        for slot, target in slots.items():
            assert struct.unpack('<Q', read_bytes(engine, table + slot, 8))[0] - engine.base == target
            vtables.append(dict(class_name=class_name, table=hex(table), slot=hex(slot), target=hex(target)))

    for at, class_name in ((0xc04350, 'eCTemplateEntity'), (0xc41ff8, 'eCNode'),
                           (0xc01450, 'eCEntity'), (0xc01470, 'eCDynamicEntity')):
        assert engine.cstr(engine.off(at + 16)) == f'.?AV{class_name}@@'
        types.append(dict(rva=hex(at), class_name=class_name))

    for at, code, meaning in (
        (0x6abd0d, '83781801', 'Require a nonempty cached name match'),
        (0x6abd17, '4c8b30', 'Select the first registered name match'),
        (0x6abd1f, '4180ff01', 'Request ReadAll on a cached name only when mode is 1'),
        (0x6abec3, '837d9701', 'Select header-only dispatch for a one-record file'),
        (0x6abed8, '41ff9230020000', 'One record calls ReadHeader'),
        (0x6abee1, '41ff9240020000', 'Multiple records call ReadSkipData'),
        (0x6ac063, 'ff9048020000', 'ReadAll requested after root name registration'),
        (0x6ac368, '41b808000000', 'Hierarchy reads a pair of 32-bit indices'),
        (0x6ac37e, '83faff75083bc20f841b010000', 'Hierarchy tests for a pair of minus ones'),
        (0x6ac390, '0f82b2000000', 'Parent index must be below array length'),
        (0x6ac44a, '7241', 'Child index must be below array length'),
        (0x6ad222, '7548', 'Reload header consumes ID without registration'),
        (0x6ad263, '488987a0000000', 'Initial header stores registration result'),
        (0x6ad3da, '807dbb017545', 'Reference flag must be exactly 1 to read its ID'),
        (0x6ad415, '48894760', 'Store authored reference ID pointer on template'),
        (0x6ad524, 'ff9028020000', 'Initial template header dispatches the serialized entity name to SetName'),
        (0x69853b, '488d4d58', 'Register a template in the template name map'),
        (0x6996fe, '4883c158', 'Find named templates through the scene name map'),
        (0x6ad666, '806758fd', 'ReadHeader restores prior content-loaded bit'),
        (0x6ad676, '44087f58', 'Restore prior bit from saved flags'),
        (0x6ad6e0, 'f6415802', 'ReadAll returns early when content-loaded bit is set'),
        (0x6ad6f9, '488b4910', 'ReadAll checks tree parent, not ref_template'),
        (0x6ad705, 'ff9048020000', 'Child delegates ReadAll to parent'),
        (0x6ad7e2, '418d7603', 'Missing virtual path sets result 3'),
        (0x6ad81d, '817d7747454e4f', 'ReadAll first magic comparison'),
        (0x6ad824, 'be01000000740d', 'Result 1 initialized before either-magic test'),
        (0x6ad82b, '817d7f4d455450', 'Second magic tested only when first differs'),
        (0x6ad832, '0f8535010000', 'Skip content when both magic words differ'),
        (0x6ad8d2, '488938', 'Reload list begins with root'),
        (0x6ada6d, '488b5b20', 'Recursive flatten visits first child after the parent'),
        (0x6ada8b, '488b5b18', 'Recursive flatten follows siblings'),
        (0x6ad90f, '440fb6ce', 'Pass mode 1 to preserve the registered ID on reload'),
        (0x6ad922, 'ff9030020000', 'ReadAll calls ReadHeader for each existing node'),
        (0x6ad937, 'ff9038020000', 'ReadAll calls ReadContent after each ReadHeader'),
        (0x6ad93d, '66ffc7', 'Advance to next node without checking content result'),
        (0x6ae720, '488b0148ffa048020000', 'Template OnReadContent tail-dispatches ReadAll'),
        (0x6add49, 'ff9030020000', 'ReadSkipData reads a header before skipping payloads'),
        (0x6adbc4, '817dc8dec0adde', 'OnRead skip path still checks set marker'),
        (0x6acc4b, '41804d5802', 'ReadContent sets the content-loaded bit'),
        (0x6acc55, '0f8532050000', 'Reference skips local set removal, read and install'),
        (0x6acfd0, '817df7dec0adde', 'ReadContent checks set marker'),
        (0x6ad101, 'ff9088010000', 'ReadContent installs the direct template set list'),
        (0x697bb0, '488b5e20', 'GetEntity probes one shared ID map'),
        (0x697bf0, '488b4318', 'GetEntity returns the first matching entry pointer'),
        (0x697fd7, '488338007436', 'RegisterEntity branches to new binding only when slot is unoccupied'),
        (0x69801e, '4088700a', 'RegisterEntity saves the class code in the entry'),
        (0x6adfd7, '41b802000000', 'GetRefTemplate supplies template type code 2'),
        (0x6adff0, '4c8d0d59635500', 'GetRefTemplate cast destination is eCTemplateEntity'),
        (0x6adff9, '4c8d05f83f5900', 'GetRefTemplate cast source is eCNode'),
        (0x6a5858, '41b802000000', 'ID creation supplies the same type code'),
        (0x6a5866, '4885c07415', 'ID creation checks only for a nonnull pointer before dispatch'),
        (0x6af0a1, 'ff9010010000', 'PatchEntity requests template content before testing its local list'),
        (0x6af0fe, '4c3bf00f84fd030000', 'Empty alias rejects immediate self-target'),
        (0x6af129, '8bf0', 'Save delegated result before alias private copy'),
        (0x6af150, '8bc6', 'Return delegated result after alias private copy'),
        (0x6af4b0, '7413', 'Missing late target takes local creator assignment'),
        (0x6af4c3, 'eb0f', 'Late recursion bypasses creator assignment regardless of result'),
        (0x6af4da, 'ff90c0010000', 'Update owner box after late overlay or creator assignment'),
        (0x6af4ed, 'ff9030010000', 'Propagate owner box only with a parent'),
        (0x6af4f3, 'b801000000', 'Ordinary patch exit returns 1'),
        (0x6af504, 'b803000000', 'Early refused patch returns 3'),
        (0x6a48cd, 'ff90b8010000', 'CreateFromTemplate patches with modes 1/0'),
        (0x6a48d3, '488b5b20', 'Enumerate original template children without testing patch result'),
        (0x6a49c7, 'ff9040010000', 'Allocate child through owner virtual'),
        (0x6a49d3, '7472', 'Child allocation failure takes false exit'),
        (0x6a49db, 'ff5058', 'Child Create precedes attachment'),
        (0x6a4a00, '41ffc7', 'Advance past child without testing recursive result'),
        (0x6a54db, '4c8d0daef0ffff', 'Native property list sort uses ComparePropertySets'),
        (0x6a5539, '48894330', 'Install type index map before owner attachment'),
        (0x6a55c0, '48895f10', 'Write owner pointer after setting template attachment bit'),
        (0x6a55c6, '80e1ef', 'Clear template attachment bit on other owners'),
        (0x6a5624, 'ff9090020000', 'Dispatch peer callback after each attachment'),
        (0x6af5a6, 'ffce', 'Template bounds visits native list in reverse'),
        (0x6af5ca, '41b001ff9040020000', 'Template GetBoundary gets mode 1'),
        (0x69e0a9, 'ffce', 'Dynamic bounds visits native list in reverse'),
        (0x69e0cd, '4533c0ff9040020000', 'Dynamic GetBoundary gets mode 0'),
        (0x69e0ff, 'f30f101591353500', 'Invalid dynamic aggregate loads the fallback radius'),
        (0x9f1698, '0000803f', 'Fallback radius is 1.0'),
        (0x69e107, '488d9770010000', 'Fallback center is local translation'),
        (0x6a2330, 'c20000', 'Template inherits the empty entity update callback'),
    ):
        check(at, code, meaning)

    for at, target, meaning in (
        (0x6abda5, 0x724290, 'Load requests the original supplied path from the archive manager'),
        (0x6abefe, 0x6ac320, 'Load reads hierarchy after the initial record loop'),
        (0x6ac49c, 0x69d3e0, 'Attach the indexed child to its parent'),
        (0x6ad233, 0x697e30, 'Initial read unregisters previous ID before decoding'),
        (0x6ad25e, 0x697ed0, 'Initial header registers the decoded ID'),
        (0x6ae062, 0x6984f0, 'SetName registers the name for this template entity'),
        (0x69853f, 0x21a780, 'Registry probes the template name map before insertion'),
        (0x69970a, 0x21a780, 'Template name lookup probes the scene name map'),
        (0x6ad8e7, 0x6ada40, 'ReadAll flattens the already attached hierarchy'),
        (0x6ada86, 0x6ada40, 'Flatten recursively appends descendants'),
        (0x6adfe0, 0x697b80, 'GetRefTemplate uses the shared ID lookup'),
        (0x6ae000, 0x7d69a0, 'GetRefTemplate performs RTTI cast after lookup'),
        (0x697ffe, 0x697ed0, 'RegisterEntity retries an occupied ID with a generated ID'),
        (0x6a5861, 0x697b80, 'ID creation uses the shared ID lookup'),
        (0x6af0d0, 0x697b80, 'Early patch alias uses the shared ID lookup'),
        (0x6af0f0, 0x7d69a0, 'Early patch alias casts the lookup result'),
        (0x6af114, 0x6af050, 'Early patch delegates with the first mode unchanged and second mode clear'),
        (0x6af488, 0x697b80, 'Late patch alias uses the shared ID lookup'),
        (0x6af4a8, 0x7d69a0, 'Late patch alias casts the lookup result'),
        (0x6af4be, 0x6af050, 'Late patch recurses with both modes clear'),
        (0x6a571e, 0x6af050, 'OnPatchWithTemplate calls PatchEntity when forced or dates differ'),
        (0x6a49e4, 0x69d3e0, 'Attach the child before recursive property transfer'),
        (0x6a49fb, 0x6a48a0, 'Populate the already attached child recursively'),
    ):
        direct(at, target, meaning)
    direct(0x697c10, 0x697b80, 'Const ID lookup delegates to the same implementation', opcode='e9')
    direct(0x6a587b, 0x6a48a0, 'ID creation forwards the nonnull lookup without a local RTTI check', opcode='e9')

    for at, name, meaning in (
        (0x6abc95, 'FFC.dll!?SplitVirtualPath@CFXVirtualFileSystem@@QEBA_NAEBVbCString@@PEAV2@111@Z',
         'Split supplied path before forming the name cache key'),
        (0x697b9b, 'SharedBase.dll!??$g_GetHashValue@VbCPropertyID@@@@YAKAEBVbCPropertyID@@@Z',
         'Hash the ID with no class discriminator'),
        (0x697bc6, 'SharedBase.dll!??8bCPropertyID@@QEBA_NAEBV0@@Z', 'Compare PropertyID in shared bucket'),
        (0x697fed, 'SharedBase.dll!?CreateRandom@bCPropertyID@@QEAA_NXZ', 'Generate ID after an occupied match'),
        (0x6ad41f, 'SharedBase.dll!??5@YAAEAVbCIStream@@AEAV0@AEAVbCPropertyID@@@Z', 'Read the ref_template ID'),
        (0x6ad495, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAVbCString@@@Z', 'Read the entity name before position and rotation'),
        (0x6af5db, 'SharedBase.dll!?Merge@bCBox@@QEAAXAEBV1@@Z', 'Merge retained template callback scratch'),
        (0x69e0e0, 'SharedBase.dll!?Merge@bCBox@@QEAAXAEBV1@@Z', 'Merge retained dynamic callback scratch'),
        (0x69e113, 'SharedBase.dll!?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', 'Set dynamic fallback around translation'),
    ):
        imported(at, name, meaning)

    for at, code, meaning in (
        (0x210f0, '8b023901751b8b420439410475138b4208394108750b8b420c39410c7503b001c332c0c3',
         'PropertyID equality compares four GUID words'),
        (0xa61c0, '8b01c1e803034110c3', 'PropertyID hash adds the word at offset 0x10'),
        (0xa625d, '41b810000000', 'Read 16 GUID bytes'),
        (0xa626f, '488d531041b804000000', 'Read four additional bytes at offset 0x10'),
        (0xa627f, 'c7431000000000', 'Clear the four additional bytes after the read'),
    ):
        check(at, code, meaning, pe=shared, module='SharedBase.dll')

    result = dict(module_sha256={'Engine.dll': ENGINE_HASH, 'SharedBase.dll': SHARED_HASH},
                  sites=sites, footprints=footprints, vtables=vtables, rtti=types,
                  scope='Static template load, registry, patch, attachment and bounds dispatch. '
                        'No native execution or constructed geometry result.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print('Template loading:', len(sites), 'sites;', len(vtables), 'vtable slots;',
          len(footprints), 'code spans;', len(types), 'RTTI descriptors')


if __name__ == '__main__':
    main()
