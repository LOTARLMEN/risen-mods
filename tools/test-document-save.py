"""CLI regression: real format donors, isolated installation, backup chains and staged outputs.
Run from the repo after cargo build --release. Never installs into the real game's data tree.
"""
from pathlib import Path
from datetime import datetime
import hashlib
import json
import re
import subprocess

repo = Path(__file__).resolve().parent.parent
game = repo.parent
cli = repo / 'rust/target/release/risen.exe'
stage = repo / 'build/tests' / datetime.now().strftime('document-save-%Y%m%d-%H%M%S')
stage.mkdir(parents=True)
fixture = stage / 'game'
commands = []

def run(*args, root=fixture, ok=True):
    result = subprocess.run([str(cli), '--game', str(root), *map(str, args)],
                            capture_output=True, text=True, encoding='utf-8')
    commands.append(dict(root=str(root), args=list(map(str, args)), code=result.returncode,
                         stdout=result.stdout, stderr=result.stderr))
    (stage / 'commands.json').write_text(json.dumps(commands, ensure_ascii=False, indent=2), encoding='utf-8')
    assert (result.returncode == 0) == ok, commands[-1]
    return result.stdout

def backup(output):
    return Path(re.search(r'^BACKUP: (.+)$', output, re.M).group(1).strip())

def entities(path='Game_Start_Item'):
    return json.loads(run('entities', path, '--json'))

def installed_snapshot():
    paths = []
    for scope in ('data/common/projects', 'data/common/meshes', 'data/common/physics',
                  'data/common/templates', 'data/compiled/strings'):
        paths.extend(p for p in (game / scope).rglob('*') if p.is_file())
    paths.extend(p for p in (game / 'bin').rglob('*')
                 if p.is_file() and p.suffix.lower() in ('.dll', '.ini'))
    return {str(p.relative_to(game)): hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}

before_game = installed_snapshot()
layer = fixture / 'data/common/projects/World/Game_Start_Item.lrent'
table = fixture / 'data/compiled/strings/items.tab'
template = fixture / 'data/common/templates/Obj_Dec_Crate_01.tple'
for path in (layer, table, template):
    path.parent.mkdir(parents=True, exist_ok=True)
templates = json.loads(run('templates', 'Obj_Dec_Crate_01', '--json', root=game))
crate = next(t for t in templates if t['name'] == 'Obj_Dec_Crate_01')
run('pak-extract', game / 'data/common/projects.pak', 'Game_Start_Item.lrent', layer, root=game)
run('pak-extract', game / 'data/compiled/strings.pak', 'items.tab', table, root=game)
run('pak-extract', game / 'data/common/templates.pak', crate['path'], template, root=game)
mount = fixture / 'bin/mountlist_packed.ini'
mount.parent.mkdir()
mount.write_text('[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\n'
                 'data/common/projects\ndata/common/templates\ndata/compiled/strings\n', encoding='ascii')
layer_before = layer.read_bytes()
table_before = table.read_bytes()
item = entities()[1]
run('move', 'Game_Start_Item', item['guid'], '--by', 10, 0, 0, '--dry-run')
assert layer.read_bytes() == layer_before
move_backup = backup(run('move', 'Game_Start_Item', item['guid'], '--by', 10, 0, 0))
moved = layer.read_bytes()
assert moved != layer_before
assert entities()[1]['position'][0] == item['position'][0] + 10
copy_backup = backup(run('copy', 'Game_Start_Item', item['guid'], '--by', 0, 20, 0))
copy = entities()[-1]
run('document-restore', move_backup, ok=False)  # refuses a newer state
delete_backup = backup(run('delete', 'Game_Start_Item', copy['guid']))
assert layer.read_bytes() == moved
run('document-restore', delete_backup)
run('document-restore', copy_backup)
run('document-restore', move_backup)
assert layer.read_bytes() == layer_before
run('world-restore', move_backup, ok=False)
run('asset-restore', move_backup, ok=False)

set_backup = backup(run('tab-set', 'items', 'DOCUMENT_SAVE_TEST', 'Проверка', '--lang', 'ru'))
assert 'Проверка' in run('tab', 'items', 'DOCUMENT_SAVE_TEST', '--lang', 'ru', '--json')
delete_backup = backup(run('tab-delete', 'items', 'DOCUMENT_SAVE_TEST'))
assert table.read_bytes() == table_before
run('document-restore', delete_backup)
run('document-restore', set_backup)
assert table.read_bytes() == table_before

new_name = 'RisenMods_Document_Crate'
template_backup = backup(run('template-copy', 'Obj_Dec_Crate_01', new_name))
created = template.with_name(new_name + '.tple')
assert created.is_file()
run('template-copy', 'Obj_Dec_Crate_01', new_name, ok=False)
assert json.loads(run('templates', new_name, '--json'))[0]['name'] == new_name
run('document-restore', template_backup)
assert not created.exists()

# Explicit staging: creation, same-file replacement and restoring the absent baseline.
scratch = stage / 'scratch.lrent'
spawn_backup = backup(run('spawn', 'Obj_Dec_Crate_01', '--from-template', '--layer',
                          'Game_Start_Item', '--to', 0, 200, 0, '--out', scratch, root=game))
spawned = json.loads(run('entities', scratch, '--props', '--json', root=game))[-1]
scratch_before = scratch.read_bytes()
collision = next(s for s in spawned['sets'] if s['class'] == 'eCCollisionShape_PS')
climbable = next(p for p in collision['props'] if p['name'] == 'IsClimbable')['value']
toggle_backup = backup(run('climbable', scratch, spawned['guid'], '--enabled',
                          'true' if climbable == '0' else 'false', root=game))
assert scratch.read_bytes() != scratch_before
run('document-restore', toggle_backup, root=game)
assert scratch.read_bytes() == scratch_before
run('document-restore', spawn_backup, root=game)
assert not scratch.exists()

mount.write_text(mount.read_text(encoding='ascii').replace('NoPhysical=false', 'NoPhysical=true'), encoding='ascii')
run('move', layer, item['guid'], '--by', 10, 0, 0, '--out', layer, ok=False)
assert layer.read_bytes() == layer_before
assert installed_snapshot() == before_game
result = dict(commands=len(commands), real_game_files_hashed=len(before_game),
              real_game_unchanged=True, default_layer_tab_template_saves=True,
              stage_spawn_and_geometry_save=True, reverse_backup_chain=True,
              nophysical_explicit_output_guard=True)
(stage / 'result.json').write_text(json.dumps(result, indent=2), encoding='utf-8')
print(json.dumps(dict(stage=str(stage), **result), indent=2))
