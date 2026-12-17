"""Combine reviewed native registrations with exact observed navigation schema frames."""
import argparse
import json
from pathlib import Path


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--native', type=Path, required=True)
    p.add_argument('--survey', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    p.add_argument('--check', action='store_true')
    args = p.parse_args()
    native = json.loads(args.native.read_text(encoding='utf-8-sig'))
    survey = json.loads(args.survey.read_text(encoding='utf-8-sig'))
    assert survey['files'] == 3092 and len(survey['classes']) == 14
    classes = {}
    for cls, row in sorted(native['classes'].items()):
        observed = survey['classes'][cls]
        assert observed['schema_frames']
        schemas = []
        for frame in sorted(observed['schema_frames']):
            class_version, wire_version, layout = frame.split('/', 2)
            props = []
            for field in layout.split(',') if layout else []:
                text, pv = field.rsplit(':v', 1)
                assert pv == '30'
                name, ty = text.split(':', 1)
                props.append([name, ty])
            schemas.append(dict(class_version=int(class_version), wire_version=int(wire_version), fields=props))
        current = max(schemas, key=lambda s: (s['class_version'], len(s['fields'])))
        assert current['class_version'] == row['class_version'], cls
        assert current['wire_version'] == row['current_wire_version'], cls
        assert [n for n, _ in current['fields']] == row['native_registration_order'], cls
        raw_len = 10 if cls in {'gCCollisionCircle_PS','gCNavPath_PS','gCNavZone_PS','gCNegZone_PS','gCPrefPath_PS'} else 2
        classes[cls] = dict(type_id=row['type_id'], raw_len=raw_len, schemas=schemas)
    result = dict(version=1, module_sha256=native['module_sha256'], classes=classes,
        scope='Read-only observed schema frames verified against native registrations. '
              'No edit profile, geometry repair, enum domain or runtime compatibility is inferred.')
    data = json.dumps(result, indent=2)+'\n'
    if args.check:
        assert args.out.read_text(encoding='utf-8') == data, 'navigation schema catalogue differs'
    else:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(data, encoding='utf-8')
    print('Navigation schemas:', sum(len(c['schemas']) for c in classes.values()), 'across', len(classes), 'classes')


if __name__ == '__main__':
    main()
