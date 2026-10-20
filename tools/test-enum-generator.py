"""Small independent fixtures for strict reference/census import; no game access."""
import json
from pathlib import Path
import runpy
import tempfile
import unittest

generate = runpy.run_path(str(Path(__file__).with_name('generate-enum-catalog.py')))['generate']


class GeneratorTests(unittest.TestCase):
    def snapshot(self, source, values=None):
        with tempfile.TemporaryDirectory(prefix='risen-enum-generator-') as directory:
            root = Path(directory)
            reference, census = root / 'reference.cs', root / 'census.json'
            reference.write_text(source, encoding='utf-8')
            census.write_text(json.dumps(dict(files=1, enum_values=values if values is not None else {'Test': {'0': 1}})), encoding='utf-8')
            return json.loads(generate(reference, census))

    def test_comments_named_values_and_unknown_observations_are_kept_separate(self):
        result = self.snapshot('namespace X { // comment\npublic enum Test : uint { Test_None=0, Test_One=0x01u, /* comment */ }; }',
                               {'Test': {'0': 2, '400': 3}, 'Missing': {'5': 1}})
        schema = result['schemas'][0]
        self.assertEqual([m['value'] for m in schema['members']], [0, 1])
        self.assertEqual(schema['observed'], [{'value': 0, 'count': 2}, {'value': 400, 'count': 3}])
        self.assertEqual(result['unresolved'][0]['name'], 'Missing')
        self.assertEqual(len(result['provenance']['reference_sha256']), 64)

    def test_expressions_aliases_and_duplicate_declarations_need_explicit_review(self):
        for source in ['public enum Test { A=1 << 2 }', 'public enum Test { A=0, B=A }',
                       'public enum Test { A=0 } public enum Test { B=1 }',
                       'public enum Test { A=0, A=1 }', 'public enum Test { }']:
            with self.subTest(source=source), self.assertRaises(ValueError):
                self.snapshot(source)

    def test_numeric_overflow_and_invalid_counts_are_refused(self):
        for literal in ['4294967296', '-2147483649']:
            with self.subTest(literal=literal), self.assertRaises(ValueError):
                self.snapshot(f'public enum Test {{ A={literal} }}')
        for observed in [{'4294967296': 1}, {'-1': 1}, {'0': 0}, {'0': -1}, {'0': True}]:
            with self.subTest(observed=observed), self.assertRaises(ValueError):
                self.snapshot('public enum Test { A=0 }', {'Test': observed})

    def test_count_markers_are_inspectable_but_new_sentinels_require_review(self):
        result = self.snapshot('public enum gEComment { gEComment_None=0, gEComment_Count=5 }', {'gEComment': {'0': 1}})
        self.assertFalse(result['schemas'][0]['members'][1]['selectable'])
        for member, number in [('Test_Count', '5'), ('Test_ForceDWORD', '0xffffffff'), ('Test_Invalid', '-1')]:
            with self.subTest(member=member), self.assertRaises(ValueError):
                self.snapshot(f'public enum Test {{ Test_None=0, {member}={number} }}')

    def test_sequential_enums_do_not_become_masks_from_power_of_two_members(self):
        result = self.snapshot('public enum Test { Test_One=1, Test_Two=2, Test_Three=3 }', {'Test': {'1': 1}})
        self.assertIsNone(result['schemas'][0]['mask'])

    def test_skill_none_is_a_reviewed_selectable_value_not_a_general_sentinel_exception(self):
        source = 'public enum gESkill : uint { gESkill_None=0xffffffff, gESkill_Atrib_HP=0 }'
        result = self.snapshot(source, {'gESkill': {'0': 1}})
        self.assertEqual(result['schemas'][0]['members'][0],
                         dict(name='gESkill_None', value=0xffffffff, selectable=True))
        for source, name in [
                ('public enum Other { gESkill_None=0xffffffff }', 'Other'),
                ('public enum gESkill { gESkill_None=0 }', 'gESkill'),
                ('public enum gESkill { gESkill_Unknown=0xffffffff }', 'gESkill')]:
            with self.subTest(source=source), self.assertRaises(ValueError):
                self.snapshot(source, {name: {'0': 1}})


if __name__ == '__main__':
    unittest.main()
