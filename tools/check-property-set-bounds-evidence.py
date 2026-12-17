"""Verify repeated offline bounds predicate/completeness evidence for Rev.2045."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    reports = {}
    decoded = {}
    for name in ['catalogue', 'native', 'survey']:
        data = (args.evidence / f'{name}.json').read_bytes()
        assert data == (args.evidence / f'{name}-repeat.json').read_bytes(), f'{name}: repeat differs'
        reports[name] = dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
        decoded[name] = json.loads(data.decode('utf-8-sig'))
    root = Path(__file__).resolve().parents[1]
    assert (root / 'rust/risen-formats/data/property-set-boundaries-rev2045.json').read_bytes() == (args.evidence / 'catalogue.json').read_bytes()
    catalogue = decoded['catalogue']
    assert len(catalogue['classes']) == 88
    assert catalogue['counts'] == dict(unreviewed_boundary_implementation=35, base_invalid_box=34,
        zero_point_box=5, constant_box=3, not_entity_property_set=10, no_exported_vtable=1)
    predicates = Counter(r.get('visual', {}).get('classification', 'absent') for r in catalogue['classes'])
    assert predicates == dict(false=63, true=11, absent=11, runtime_dependent=2, not_editor_billboard=1)
    for row in catalogue['classes']:
        if row['classification'] == 'not_entity_property_set':
            assert '.?AVeCEntityPropertySet@@' not in row['rtti_bases']
        elif 'vtable' in row:
            assert '.?AVeCEntityPropertySet@@' in row['rtti_bases']
    native = decoded['native']
    assert len(native['sites']) == 51
    assert {'Engine.dll', 'Game.dll', 'SharedBase.dll'} == set(native['module_sha256'])
    survey = decoded['survey']
    assert (survey['files'], survey['layers'], survey['non_root_entities']) == (3092, 412, 50406)
    assert survey['aggregate'] == dict(bit_exact_union=50233, not_superset_of_union=2, strict_superset_of_union=171)
    assert sum(survey['native_boundary_classes'].values()) == 188762
    assert len(survey['native_boundary_classes']) == 70
    assert {k: v for k, v in survey['native_boundary_classes'].items() if k.startswith('unknown_class/')} == {'unknown_class/gCFocus_PS': 35}
    assert not any(k.startswith('not_entity_property_set/') for k in survey['native_boundary_classes'])
    assert survey['visual_owners'] == dict(false=14209, true=38411, unknown_runtime_or_schema=452)
    assert survey['conditional_bounds_owners'] == {'circle/false': 39, 'circle/true': 15298,
        'collider/false': 196, 'collider/true': 20032}
    assert survey['circle_geometry'] == dict(exact_local_callback=15337)
    assert survey['mesh_lod_names'] == dict(multi_lod_suffix=1819, single_resource_name=25757)
    changed = survey['changed_visual_predicates']
    assert sum(changed.values()) == 9894
    assert sum(v for k, v in changed.items() if 'eCCollisionShape_PS' in k or 'gCCollisionCircle_PS' in k) == 35
    tests = (args.evidence / 'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('151', '0', '1'), ('10', '0', '0'), ('112', '0', '0')]
    for name in ['native_visual_predicates_control_collider_contributions_and_unknowns_stay_approximate',
        'circle_bounds_include_origin_flatten_height_and_obey_native_visual_suppression',
        'reviewed_constant_boxes_are_independent_of_property_payload_and_keep_bytes',
        'a_valid_primary_lod_header_does_not_prove_the_complete_native_mesh_extent',
        'incomplete_native_lod_dependencies_refuse_visual_plans_without_changing_sources',
        'effect_origin_survives_visual_save_restore_without_authorizing_last_source_removal',
        'collider_metadata_rejects_duplicate_modes_and_accepts_explicit_static_shapes']:
        assert f'{name} ... ok' in tests, name
    clippy = (args.evidence / 'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "property_set_bounds_audit") generated' not in clippy
    result = dict(reports=reports, tests=dict(passed=273, failed=0, ignored=1),
        clippy_library_warnings=27, native_sites=51, serialized_classes=70, serialized_sets=188762,
        checked_circle_geometries=15337, visual_predicate_differences=9894,
        conditional_bound_predicate_differences=35, incomplete_lod_owners=1819,
        scope='Offline native predicate/constant/circle checkpoint only. LOD chains, owner-context '
              'and remaining custom handlers keep task 3.1a open; empty/zero-point-only results '
              'and navigation structural edits remain refused. No installed-game/runtime claim.')
    (args.evidence / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
