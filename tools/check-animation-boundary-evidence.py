"""Validate repeated native/mounted Animation, BodyPart and tree billboard diagnostics."""
import argparse
import hashlib
import json
from pathlib import Path
import re


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--evidence',type=Path,required=True)
    directory=p.parse_args().evidence
    decoded={};reports={}
    for name in ('native','survey'):
        data=(directory/f'{name}.json').read_bytes()
        assert data==(directory/f'{name}-repeat.json').read_bytes(),name
        decoded[name]=json.loads(data.decode('utf-8-sig'))
        reports[name]=dict(bytes=len(data),sha256=hashlib.sha256(data).hexdigest())
    native,survey=decoded['native'],decoded['survey']
    assert len(native['sites'])==36 and len(native['functions'])==11 and len(native['vtables'])==3
    assert native['vtables']['eCBodyPart_PS']['target']=='0x6b03f0'
    assert len(native['cases'])==8 and native['cases']==survey['cases']
    assert survey['files']==3092 and survey['owners']=={
        'eCAnimation_PS/layer':2829,'eCAnimation_PS/template':493,
        'eCBodyPart_PS/layer':2,'eCBodyPart_PS/template':153,'eCSpeedTreeBBMesh_PS/layer':1}
    assert survey['accepted_frames']=={'eCAnimation_PS':3322,'eCBodyPart_PS':155,'eCSpeedTreeBBMesh_PS':1}
    assert survey['typed_noops']=={'eCAnimation_PS':13226,'eCBodyPart_PS':309,'eCSpeedTreeBBMesh_PS':2}
    assert survey['diagnostics']=={
        'BodyPart/base_invalid_not_helper':155,'eCAnimation_PS/partial_header':3322,
        'eCSpeedTreeBBMesh_PS/partial_header':1}
    assert survey['actor_files']==survey['actor_cache_entries']==111
    assert survey['cache_comparison']=={'different_preserved':32,'same_bits':79}
    assert survey['actor_header_errors']=={} and survey['billboard_counts']==[249,2]
    assert len(bytes.fromhex(survey['bb_raw']))==4023
    assert len(survey['schemas'])==5 and sum(survey['schemas'].values())==3478
    assert survey['resource_binding_errors']=={
        'eCAnimation_PS/Ani_Hero_Armor_Don_Henchman_Low._xmac':1,
        'eCAnimation_PS/Ani_Pig_Monster_Boar._xmac':1,
        'eCBodyPart_PS/Ani_Hero_Head_Hero_01._xmac':5}
    assert survey['stored_comparison']=={
        'eCAnimation_PS/different_preserved':2806,'eCAnimation_PS/same_bits':22,
        'eCSpeedTreeBBMesh_PS/different_preserved':1}
    tests=(directory/'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;',tests)==[
        ('152','0','1'),('10','0','0'),('8','0','0'),('154','0','0')]
    for name in ('actor_historical_frames_keep_resource_diagnostics_partial_and_bytes_exact',
                 'malformed_actor_fields_frames_and_payloads_do_not_load_headers',
                 'billboard_complete_arrays_preserve_opaque_records_and_refuse_bad_frames',
                 'bodypart_helper_is_not_an_independent_property_set_boundary',
                 'actor_inline_and_cache_framing_is_strict_without_interpreting_opaque_padding',
                 'expanded_pose_arithmetic_keeps_native_order_and_refuses_overflow',
                 'actor_and_billboard_inspection_does_not_enable_structural_peer_edits'):
        assert f'{name} ... ok' in tests,name
    clippy=(directory/'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings',clippy)==['27']
    assert '(example "animation_boundary_survey") generated' not in clippy
    result=dict(reports=reports,native_sites=36,full_native_function_ranges=11,
                bit_identical_arithmetic_probes=8,files=3092,authored_frames=3478,typed_noops=13537,
                actor_resources=111,unrepaired_cache_differences=32,missing_inline_observations=7,
                partial_actor_and_bb_diagnostics=3323,bodypart_base_invalid=155,
                unrepaired_actor_and_bb_layer_differences=2807,
                tests=dict(passed=324,ignored=1,including_geometry=8),clippy_library_warnings=27,
                scope='Strict partial actor/BB resource diagnostics and explicit pose expansion only. '
                      'BodyPart helper remains distinct from its inherited virtual callback. Cache/file '
                      'differences, missing files and stored boxes are preserved without repair or '
                      'native loaded-state inference. No structural profile expansion or runtime result.')
    (directory/'verification.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(result,indent=2))


if __name__=='__main__':main()
