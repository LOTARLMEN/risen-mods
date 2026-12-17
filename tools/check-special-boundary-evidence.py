"""Validate repeated Mover/LightStreaks/Vegetation boundary dependency evidence."""
import argparse
import hashlib
import json
from pathlib import Path
import re


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--evidence',type=Path,required=True)
    directory=p.parse_args().evidence;decoded={};reports={}
    for name in ('native','survey'):
        data=(directory/f'{name}.json').read_bytes()
        assert data==(directory/f'{name}-repeat.json').read_bytes(),name
        decoded[name]=json.loads(data.decode('utf-8-sig'))
        reports[name]=dict(bytes=len(data),sha256=hashlib.sha256(data).hexdigest())
    native,survey=decoded['native'],decoded['survey']
    assert len(native['sites'])==30 and len(native['functions'])==10 and len(native['vtables'])==3
    assert native['stock_gameapp_is_editor_running'] is False
    assert len(native['cases'])==6 and native['cases']==survey['cases']
    assert survey['files']==3092 and survey['owners']=={
        'eCLightStreaks_PS/template':1,'eCMover_PS/layer':379,'eCMover_PS/template':51,'eCVegetation_PS/layer':15}
    assert survey['cached']=={'eCLightStreaks_PS':1,'eCVegetation_PS':15} and survey['cache_errors']=={}
    assert survey['stored_comparison']=={'eCVegetation_PS/same_bits':15}
    assert survey['typed_noops']=={'eCLightStreaks_PS':8,'eCMover_PS':430,'eCVegetation_PS':75}
    assert survey['nested_typed_noops']==7054 and survey['mover_profile_count']==430
    assert survey['mover_animation_count']==815 and len(survey['nested'])==4
    assert sum(survey['nested'].values())==815
    assert survey['partial']=={'eCLightStreaks_PS':1,'eCMover_PS':430,'eCVegetation_PS':15}
    assert survey['streak_mesh_comparison']=={'different_preserved':1}
    assert len(survey['schemas'])==3 and sum(survey['schemas'].values())==446
    tests=(directory/'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;',tests)==[
        ('152','0','1'),('10','0','0'),('8','0','0'),('160','0','0')]
    for name in ('complete_streak_and_grid2_caches_are_partial_and_read_back_without_touching_records',
                 'grid1_has_no_serialized_aggregate_and_cannot_borrow_the_last_node_box',
                 'specialized_cache_truncations_array_headers_versions_and_nonfinite_boxes_refuse',
                 'mover_counts_do_not_imply_application_mode_or_add_editor_key_bounds',
                 'streak_mesh_widening_checks_native_overflow_without_replacing_saved_cache',
                 'specialized_boundary_diagnostics_leave_structural_peer_refusals_in_force'):
        assert f'{name} ... ok' in tests,name
    clippy=(directory/'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings',clippy)==['27']
    assert '(example "special_boundary_survey") generated' not in clippy
    result=dict(reports=reports,native_sites=30,full_native_function_ranges=10,
                bit_identical_widening_probes=6,files=3092,sets=446,mover_animations=815,
                exact_typed_noops=7567,partial_diagnostics=446,vegetation_stored_matches=15,
                unrepaired_streak_mesh_difference=1,tests=dict(passed=330,ignored=1,including_geometry=8),
                clippy_library_warnings=27,
                scope='Complete-frame serialized cache diagnostics only. Generic Mover mode and '
                      'mesh/grid rebuilding stay unresolved; the stock GameApp false editor result '
                      'does not define every possible host. Grid1 reconstruction remains incomplete. '
                      'No source repair, structural profile expansion, game writes or runtime result.')
    (directory/'verification.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(result,indent=2))


if __name__=='__main__':main()
