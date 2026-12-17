"""Verify the bounded native absence evidence for read-only legacy gCFocus_PS."""
import argparse
import hashlib
import json
from pathlib import Path
import re


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    assert not any(c['class_name'] == 'gCFocus_PS' for c in catalogue['classes'])
    expected = dict(catalogue['module_sha256'])
    expected.update({
        'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088',
        'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
        'scripts/Script_Game.dll': 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383',
    })
    names = ['Game.dll', 'Engine.dll', 'SharedBase.dll', 'Script.dll', 'scripts/Script_Game.dll']
    modules = {name: (args.game / 'bin' / name).read_bytes() for name in names}
    hashes = {name: hashlib.sha256(data).hexdigest() for name, data in modules.items()}
    assert all(hashes[name] == expected[name] for name in names)
    absent = {}
    for name in ['gCFocus_PS', 'gEFocus', 'gEFocusLookAt', 'gEFocusLookAtKeysFOR']:
        pattern = rb'(?<![A-Za-z0-9_])' + re.escape(name.encode()) + rb'(?![A-Za-z0-9_])'
        found = [module for module, data in modules.items() if re.search(pattern, data)]
        assert not found, (name, found)
        absent[name] = found
    report = dict(module_sha256=hashes, exact_identifiers_in_reviewed_modules=absent,
                  native_type_catalogue_entry=None,
                  limits='Absence in five reviewed images and the current catalogue; no legacy native reader, runtime behaviour or complete enum domains established.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print('Legacy Focus: five module hashes, class plus three old enum identifiers absent; no native ID assigned')


if __name__ == '__main__':
    main()
