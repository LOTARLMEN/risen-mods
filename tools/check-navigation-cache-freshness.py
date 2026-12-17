"""Verify Rev.2045 XNAV date notifications and cache-selection branches."""

import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).resolve().parent
TICK = 20_000_000  # FILETIME counts 100 ns intervals.
DATE_CLASSES = ('gCNavZone_PS', 'gCNavPath_PS', 'gCPrefPath_PS', 'gCNegZone_PS')
CIRCLE = 'gCCollisionCircle_PS'
COUNT_CLASSES = (*DATE_CLASSES, CIRCLE, 'gCInteraction_PS')
SPANS = {
    'Game.dll': (
        (0x4a8310, 0x4a835b, '815a1cd7d9e8f1d92608df2c69ebe108e12ae336d72d7d7a51a083c98505fa88'),
        (0x4ae060, 0x4ae0a8, '6be5b3fea23d4c2f323c98bc6282e6f2d8aa5e070d9d2facc82313df6374fd60'),
        (0x87af8d, 0x87af9a, '5d61b61a82fc7314d9329e9e586d1b5a3f2bd345046484caee888a0cd7d7c228'),
        (0x87b1a1, 0x87b1ab, '9280c0af88c2e511e217ab9f283711e26b2bc9dbb0c52e1ff07cde9487eca001'),
        (0x973df0, 0x973e43, '65bdd0f59ee9aa381adcfef9f5cdf3e4c883efdc56be0b208aaece428c02a47b'),
        (0x8face0, 0x8facf4, '174bd0ae895b7fbad1c4ab8129071107f8f47bf681aa9d7fa0f64ef8efab89b7'),
        (0x90ef1f, 0x90ef92, 'da6d89e3d9723eb13c1537021cc8f4a8af329087701d148353d5026e85761d6b'),
        (0x905d3e, 0x905d62, '11e6f7fe08e2ac235bb006c1d4429520e67a25179289b4f515d2f73d650f2d53'),
        (0x907880, 0x907b54, '3dde0404d92b0c202ff3793c9b96d24c84500717d5cf136f2093346e6a1982c8'),
        (0x907b60, 0x907d24, '02ab3a9bfd3aff6bda5dbbdffa64f01569a75f236769e210aee969a58a98afda'),
        (0x90b5b8, 0x90b743, '6b2795aab10b4a15de014df642788b7896ce1772cdd2524c1e721fa346321b3a'),
        (0x90c74b, 0x90c783, '9d556d65fe743c2a4cf86598da1dbf9c7262078acb0e0d61e05b3867c5fe5db3'),
        (0x90cc15, 0x90cc63, '0a12f3bffd2f4c149a49456ba1596d9e934ec7d020b9ed031f31b2e341dfa8f9'),
        (0x937a00, 0x937a82, '23aa2b762f031a3a819994f8f7d2dc48406c1bbc14e5580a0f0c2893e7e81ade'),
        (0x93c760, 0x93c7e2, 'af6d7a9b5b193b1aa4002ee9932734494c1ddfa06b90f0f3c6ae01ec599bfc55'),
        (0x941af0, 0x941b5c, '94e19a046fbfc3253501691ed29c4df2a52472be054363767616ba3c97cc7658'),
        (0x943a30, 0x943a9f, '8079baf570f513eaaadf8bfac80b237be75f42205d4f895d663019bc0e0f4ef4'),
        (0x9266d0, 0x926781, '84148ecdd9fe72571b618cdf5dff091cfd3241b28bcbda2fd09d8acb5d1d4c0c'),
    ),
    'Engine.dll': (
        (0x282970, 0x282975, '2a0c05b547620f32eb862e23015183656e25ac55b8febeff3e039f8d8292e3c8'),
    ),
    'SharedBase.dll': (
        (0x7d2e0, 0x7d30b, '519bfbc80afdf04d49f76251e8f044688a701bc46444c72d1703bc8f84f88d13'),
        (0xaa050, 0xaa06a, '4216582c63e68416ddc27a91a3318b04404ccf3a93bfbb0d802406ec7663ce2e'),
        (0xaa4e0, 0xaa509, '1d95502d5173f7c73a8c49e9f3e09723e20fd5192e7d2ce083e3332acd2cd15d'),
    ),
}
CALLBACKS = dict(zip((*DATE_CLASSES, CIRCLE), (0x93c760, 0x937a00, 0x943a30, 0x941af0, 0x9266d0)))


def check_code(game):
    pe = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    catalog = HERE.parent / 'rust/risen-formats/data/property-set-types-rev2045.json'
    hashes = json.loads(catalog.read_bytes())['module_sha256']
    hashes['SharedBase.dll'] = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    modules = {name: pe(str(game / 'bin' / name)) for name in SPANS}
    spans = []
    for name, expected in SPANS.items():
        module = modules[name]
        assert hashlib.sha256(module.d).hexdigest() == hashes[name]
        for start, end, digest in expected:
            offset = module.off(start)
            assert hashlib.sha256(module.d[offset:offset + end - start]).hexdigest() == digest
            spans.append(dict(module=name, rva=hex(start), size=end - start, sha256=digest))
    native_game = modules['Game.dll']
    tables = {}
    for cls, callback in CALLBACKS.items():
        table, = (rva for rva, export in native_game.exports.items() if export == f'??_7{cls}@@6B@')
        entries = {slot: struct.unpack_from('<Q', native_game.d, native_game.off(table + slot))[0]
                   - native_game.base for slot in (0xb0, 0xb8, 0xc8)}
        assert entries == {0xb0: 0x7826db, 0xb8: 0x7826e1, 0xc8: callback}
        tables[cls] = {hex(slot): hex(entry) for slot, entry in entries.items()}
    imports = {}
    for at, phase in ((0x7826db, 'Enter'), (0x7826e1, 'Exit')):
        opcode, displacement = struct.unpack_from('<2si', native_game.d, native_game.off(at))
        expected = f'SharedBase.dll!?NotifyPropertyValueChanged{phase}Ex@bCObjectBase@@UEAA_NPEBD_N@Z'
        assert opcode == b'\xff\x25' and native_game.iat[at + 6 + displacement] == expected
        imports[hex(at)] = expected
    return dict(spans=spans, vtables=tables, dispatcher_imports=imports)


class NativeDates:
    def __init__(self, game):
        self.kernel = c.WinDLL('kernel32', use_last_error=True)
        self.kernel.GetModuleHandleW.argtypes = [c.c_wchar_p]
        self.kernel.GetModuleHandleW.restype = c.c_void_p
        self.check_isolated()
        self.version = c.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
        self.shared = c.WinDLL(str(game / 'bin/SharedBase.dll'), winmode=0x1100)
        self.set_date = getattr(self.shared, '?SetDateTime@bCDateTime@@QEAAXAEBUtagUI_FILETIME@@@Z')
        self.less_than = getattr(self.shared, '??MbCDateTime@@QEBA_NAEBV0@@Z')
        self.not_equal = getattr(self.shared, '??9bCDateTime@@QEBA_NAEBV0@@Z')
        for func, result in ((self.set_date, None), (self.less_than, c.c_bool), (self.not_equal, c.c_bool)):
            func.argtypes, func.restype = [c.POINTER(c.c_uint64)] * 2, result

    def check_isolated(self):
        assert not self.kernel.GetModuleHandleW('Game.dll')
        assert not self.kernel.GetModuleHandleW('Engine.dll')

    def round_ticks(self, raw):
        rounded = c.c_uint64()
        self.set_date(c.byref(rounded), c.byref(c.c_uint64(raw)))
        return rounded.value

    def max_date(self, values):
        latest = c.c_uint64()
        for value in values:
            if self.less_than(c.byref(latest), c.byref(c.c_uint64(value))):
                latest.value = value
        return latest.value

    def differs(self, cached, latest):
        return self.not_equal(c.byref(c.c_uint64(cached)), c.byref(c.c_uint64(latest)))


def select_cache(header, observed, latest, *, force=False, bypass=False, compiled_project=False,
                 read_ok=True):
    if bypass:
        check = 'caller bypass'
    elif compiled_project:
        check = 'compiled project suppresses check'
    elif header is None:
        check = 'cache unavailable'
    elif header['body_signature'] != 'GE3-NAV-MAP' or header['native_version'] < 6:
        check = 'header rejected'
    elif header['date'] != latest:
        check = 'date differs'
    else:
        unequal = next((name for name in COUNT_CLASSES if header['list_counts'][name] != observed[name]), None)
        check = f'{unequal} count differs' if unequal else 'header matches'
    if force or check not in ('caller bypass', 'compiled project suppresses check', 'header matches'):
        action = 'compile with write requested'
    elif read_ok:
        action = 'load cache'
    else:
        action = 'compile in memory'
    return dict(header_check=check, action=action)


def check_cases(dates, baseline):
    latest = baseline['date']
    counts = baseline['list_counts']
    next_tick = dates.round_ticks(latest + TICK)
    same_tick = dates.round_ticks(latest + TICK - 1)
    assert same_tick == latest and next_tick == latest + TICK
    assert not dates.differs(latest, same_tick)
    assert dates.differs(latest, next_tick) and dates.differs(latest, latest - TICK)
    changed_counts = {name: {**counts, name: counts[name] + 1} for name in counts}
    date_after_circle_edit = dict.fromkeys(COUNT_CLASSES, latest)
    date_after_circle_edit[CIRCLE] = next_tick
    cases = {}

    def case(name, expected, observed=counts, date=latest, header=baseline, **flags):
        result = select_cache(header, observed, date, **flags)
        assert result['action'] == expected, (name, result)
        cases[name] = result

    case('matching header', 'load cache')
    case('zone or path date in the same two-second interval', 'load cache', date=same_tick)
    case('later maximum zone or path date', 'compile with write requested', date=next_tick)
    case('earlier maximum date', 'compile with write requested', date=latest - TICK)
    case('later unscanned circle date only', 'load cache',
         date=dates.max_date(date_after_circle_edit[name] for name in DATE_CLASSES))
    case('same-count file edit with original date', 'load cache')
    for cls, observed in changed_counts.items():
        case(f'{cls} registration count changes', 'compile with write requested', observed=observed)
        assert cases[f'{cls} registration count changes']['header_check'] == f'{cls} count differs'
    case('missing cache with stale check enabled', 'compile with write requested', header=None, read_ok=False)
    case('old version with stale check enabled', 'compile with write requested',
         header={**baseline, 'native_version': 5}, read_ok=False)
    case('wrong signature with stale check enabled', 'compile with write requested',
         header={**baseline, 'body_signature': 'INVALID'}, read_ok=False)
    case('load failure after matching header', 'compile in memory', read_ok=False)
    case('session loads readable cache with stale date and counts', 'load cache',
         observed=changed_counts[CIRCLE], date=next_tick, bypass=True)
    case('session falls back when cache read fails', 'compile in memory', header=None, bypass=True, read_ok=False)
    case('compiled project suppresses stale check', 'load cache', date=next_tick, compiled_project=True)
    case('compiled project still handles read failure', 'compile in memory', header=None,
         compiled_project=True, read_ok=False)
    case('forced build bypasses cache load', 'compile with write requested', force=True, bypass=True)
    return cases


def date_from_hex(raw):
    data = bytes.fromhex(raw)
    assert len(data) == 8
    return int.from_bytes(data, 'little')


def world_report(dates, report, cache):
    world = cache['path'].rsplit('_', 1)[1].removesuffix('.xnav')
    world_key = f'data/common/projects/{world.lower()}/{world.lower()}.wrl/selectedtrue'
    world_counts = report['world_set_counts'][world_key]
    mounted_counts = {name: world_counts.get(name, 0) for name in COUNT_CLASSES}
    mounted_counts[CIRCLE] = world_counts.get(CIRCLE + '/EnabledAsObstacle', 0)
    observed_dates = report['world_dates'][world_key]
    classes = {}
    cache_date = date_from_hex(cache['date_hex'])
    for name in (*DATE_CLASSES, CIRCLE):
        dates_by_value = observed_dates.get(name, {}).get('dates', {})
        values = [date_from_hex(raw) for raw in dates_by_value]
        latest = dates.max_date(values)
        assert latest == max(values, default=0)
        assert all(raw % TICK == 0 for raw in values)
        expected = world_counts.get(name, 0)
        assert sum(dates_by_value.values()) == expected
        classes[name] = dict(scanned=name in DATE_CLASSES, dates=expected, latest=latest,
                             latest_owner=observed_dates.get(name, {}).get('latest_sample'),
                             dates_after_cache=sum(count for raw, count in dates_by_value.items()
                                                   if date_from_hex(raw) > cache_date))
    latest = max(classes[name]['latest'] for name in DATE_CLASSES)
    assert dates.differs(cache_date, latest) == (cache_date != latest)
    mismatches = {name: mounted_counts[name] - cache['list_counts'][name] for name in COUNT_CLASSES
                  if mounted_counts[name] != cache['list_counts'][name]}
    header = {**cache, 'date': cache_date}
    return world, dict(cache_date=cache_date, mounted_latest=latest, dates=classes,
                       mounted_count_deltas=mismatches,
                       optional_stale_check=select_cache(header, mounted_counts, latest),
                       session_if_readable=select_cache(header, mounted_counts, latest, bypass=True))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--evidence', required=True, type=Path)
    args = parser.parse_args()
    game, folder = args.game.resolve(), args.evidence
    raw = (folder / 'owners-cache-freshness.json').read_bytes()
    assert raw == (folder / 'owners-cache-freshness-repeat.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    native = check_code(game)
    dates = NativeDates(game)
    worlds = dict(world_report(dates, report, cache) for cache in report['caches'])
    assert worlds.keys() == {'Testlevel', 'World'}
    cache = next(cache for cache in report['caches'] if '_Testlevel.xnav' in cache['path'])
    baseline = {**cache, 'date': date_from_hex(cache['date_hex'])}
    samples = [0, 1, TICK - 1, TICK, TICK + 1, *(baseline['date'] + delta for delta in (-1, 0, 1, TICK - 1, TICK))]
    for raw_date in samples:
        assert dates.round_ticks(raw_date) == raw_date - raw_date % TICK
    cases = check_cases(dates, baseline)
    dates.check_isolated()
    result = dict(native=native, report_sha256=hashlib.sha256(raw).hexdigest(), filetime_bucket=TICK,
                  date_roundings=len(samples), caches=worlds, decision_cases=cases)
    (folder / 'verification.json').write_text(json.dumps(result, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    print(f'Verified {len(native["spans"])} native spans, {len(cases)} decisions and dates from both worlds')


if __name__ == '__main__':
    main()
