"""Compare stock authored and synthesized Rev.2045 live scene snapshots."""

import argparse
from collections import Counter
import configparser
import hashlib
import json
from pathlib import Path


def read_json(path):
    return json.loads(path.read_text(encoding='utf-8-sig'))


def state(snapshot, world, property_type):
    assert snapshot['ok'] and snapshot['world'] == world, snapshot
    assert snapshot['property'] == property_type, snapshot['property']
    active = {k: v for k, v in snapshot.items() if k not in ('ok', 'world', 'property')}
    assert len(active['shape']) == 21 and all(len(row) == 21 for row in active['shape'])
    assert len(active['actor']) == 20 and all(len(row) == 20 for row in active['actor'])
    return active


def changed(before, after):
    return sum(a != b for row1, row2 in zip(before, after) for a, b in zip(row1, row2))


def ini_counts(config, suffix, matrix, encoding):
    # This stock file's section order matches the native names at indices starting from 1.
    sections = [section for section in config.sections() if section.endswith(suffix)]
    assert len(sections) == len(matrix) - 1
    counts = Counter()
    for i, section in enumerate(sections, 1):
        for j, member in enumerate(sections, 1):
            value = config[section][member]
            assert matrix[i][j] == encoding[value], (section, member, value)
            counts[value] += 1
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--plane', type=Path, required=True)
    parser.add_argument('--physics', type=Path, required=True)
    parser.add_argument('--config', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    authored_start = state(read_json(args.plane/'startup.json'), 'G3_Startup', 'absent')
    synthesized_start = state(read_json(args.physics/'startup.json'), 'G3_Startup', 'absent')
    authored = state(read_json(args.plane/'active.json'), 'Testlevel_Plane', 'engine')
    synthesized = state(read_json(args.physics/'active.json'), 'Testlevel_Physics', 'game')
    assert authored_start == synthesized_start == synthesized

    assert authored['enabled'] is True and authored['enabled'] == synthesized['enabled']
    assert authored['gravity_bits'] == synthesized['gravity_bits'] == ['00000000', 'c11cf5c2', '00000000']
    assert authored['timing'] == synthesized['timing'] == ['3c888889', 6, 1, '3c888889']
    parameters = {k: [v, authored['parameters'][k]] for k, v in synthesized['parameters'].items()
                  if v != authored['parameters'][k]}
    assert parameters == {'2': ['40100000', '3cb851ec'], '3': ['3ffae147', '3ca0902e']}
    changed_shapes = changed(synthesized['shape'], authored['shape'])
    changed_actors = changed(synthesized['actor'], authored['actor'])
    assert (changed_shapes, changed_actors) == (214, 140)

    raw_config = args.config.read_bytes()
    config_hash = hashlib.sha256(raw_config).hexdigest()
    assert config_hash == '824a1260877f1a4c356d12b61ded01e5899fbb003a01d14c7b4baf073074f0c3'
    config = configparser.ConfigParser()
    config.read_string('\n'.join(line for line in raw_config.decode('latin-1').splitlines()
                                 if not line.lstrip().startswith('//')))
    shapes = ini_counts(config, '_ShapeGroup', authored['shape'], {'on': '1', 'off': '0'})
    actors = ini_counts(config, '_CollisionGroup', authored['actor'],
                        {'full': 14, 'disabled': 0, 'coll_no_notify': 0})
    result = dict(startup_matches_synthesized=True, config_sha256=config_hash,
                  gravity_bits=authored['gravity_bits'], timing=authored['timing'],
                  changed_sdk_parameter_bits=parameters,
                  changed_shape_pairs=changed_shapes, changed_notification_pairs=changed_actors,
                  named_shape_values=shapes, named_notification_values=actors)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2, sort_keys=True)+'\n', encoding='utf-8')
    print(f'{changed_shapes} shape pairs, {changed_actors} notification flags and {len(parameters)} SDK parameters differ')


if __name__ == '__main__':
    main()
