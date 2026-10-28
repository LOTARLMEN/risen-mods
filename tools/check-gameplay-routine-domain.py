"""Read-only Rev.2045 ScriptRoutine value domain: the allowed Routine names from the ScriptInit census.

Allowed = the class default "ContinueRoutine" plus every Rtn_* name of the Script_Game Script table
(tools/check-gameplay-routine-consumers.py `registrations`), compared with risen-formats
`script_routine::ALLOWED_ROUTINES`; `--print-rust` prints the generated constant instead.
Evidence for OpenSpec 2.2d step 3a; not an edit authorization.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy

SCRIPT_GAME_SHA = 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'
GETTER = 0xa46d0  # Script_Game ScriptInit descriptor getter
CONST = re.compile(r'pub const ALLOWED_ROUTINES: \[&str; (\d+)\] = \[(.*?)\];', re.S)


def rust_allowed(root):
    text = (root / 'rust/risen-formats/src/property_sets/script_routine.rs').read_text()
    m = CONST.search(text)
    names = re.findall(r'"([^"]*)"', m[2])
    assert int(m[1]) == len(names), 'ALLOWED_ROUTINES length'
    return names


def rust_block(names):
    rows = ''.join(f'    "{n}",\n' for n in names)
    return f'pub const ALLOWED_ROUTINES: [&str; {len(names)}] = [\n{rows}];'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path)
    parser.add_argument('--print-rust', action='store_true')
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    consumers = runpy.run_path(str(root / 'tools/check-gameplay-routine-consumers.py'))
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    game = pe_type(str(args.game / 'bin/Game.dll'))
    script = pe_type(str(args.game / 'bin/scripts/Script_Game.dll'))
    assert hashlib.sha256(game.d).hexdigest() == catalogue['module_sha256']['Game.dll']
    assert hashlib.sha256(script.d).hexdigest() == SCRIPT_GAME_SHA

    # Class default (PostInitializeProperties -> eCScriptProxy::SetScript("ContinueRoutine")).
    assert game.string_at(0xe58148) == '"ContinueRoutine"'
    assert game.d[game.off(0x9665b9):game.off(0x9665b9) + 7] == bytes.fromhex('488d15881b4f00')

    tables, calls = consumers['registrations'](script, GETTER)
    scripts = tables['Script']
    assert len(scripts) == 1238 and sum(map(len, tables.values())) == calls, (len(scripts), calls)
    assert 'ContinueRoutine' in scripts, 'default is not a registered script'
    rtn = sorted(n for n in scripts if n.startswith('Rtn_'))
    assert len(rtn) == 30, rtn
    # QueryScript compares exactly after trimming: no case or whitespace variants may collide.
    assert all(n == n.strip() for n in rtn)
    lowered = {n.lower() for n in scripts}
    assert len(lowered) == len(scripts)
    allowed = ['ContinueRoutine'] + rtn
    if args.print_rust:
        print(rust_block(allowed))
        return
    assert args.out, '--out is required without --print-rust'
    assert rust_allowed(root) == allowed, 'script_routine::ALLOWED_ROUTINES differs from Script_Game'
    report = dict(module_sha256={'Game.dll': catalogue['module_sha256']['Game.dll'],
                                 'scripts/Script_Game.dll': SCRIPT_GAME_SHA},
                  script_table=len(scripts), allowed=allowed,
                  other_script_names_refused=len(scripts) - len(allowed),
                  summary=f'ScriptRoutine domain: {len(allowed)} allowed names (ContinueRoutine + '
                          f'{len(rtn)} Rtn_*) match script_routine::ALLOWED_ROUTINES; '
                          f'{len(scripts) - len(allowed)} other Script-table names refused.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
