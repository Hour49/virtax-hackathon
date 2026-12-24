"""Check the actual Apache/OPcache process in the disposable app container."""
import json
from pathlib import Path
import subprocess
import sys

app = sys.argv[1]
root = Path(__file__).resolve().parents[1]


def php(source):
    return subprocess.check_output(['docker', 'exec', app, 'php', '-r', source], text=True)


def get(path):
    return json.loads(php('echo file_get_contents("http://127.0.0.1' + path + '");'))


health = get('/health')
expected = {'/var/www/html/' + str(p.relative_to(root)) for folder in ('public', 'lib', 'pages') for p in (root / folder).rglob('*.php')}
assert health == {'status': 'ok', 'warmed': len(expected)}, health
probe = '''<?php
header('Content-Type: application/json');
echo json_encode(['marker'=>'before', 'cached'=>array_keys(opcache_get_status()['scripts']),
 'children'=>trim(file_get_contents('/proc/1/task/1/children')),
 'revalidate'=>ini_get('opcache.revalidate_freq'), 'protection'=>ini_get('opcache.file_update_protection'),
 'timestamps'=>ini_get('opcache.validate_timestamps'), 'jit'=>ini_get('opcache.jit')]);
'''
# The test, outside the app, changes files only in this throwaway container.
php('file_put_contents("/var/www/html/public/runtime-check.php", ' + json.dumps(probe) + ');')
first = get('/runtime-check.php')
assert expected <= set(first['cached']), expected - set(first['cached'])
assert len(first['children'].split()) == 4, first['children']
assert (first['revalidate'], first['protection'], first['timestamps'], first['jit']) == ('0', '0', '1', 'disable'), first
php('$p="/var/www/html/public/runtime-check.php"; $mtime=filemtime($p); file_put_contents($p, str_replace("before", "after", file_get_contents($p))); touch($p, $mtime + 2);')
assert get('/runtime-check.php')['marker'] == 'after', 'Patched file was served stale'
print('PASS: /health warmed every shipped PHP file; 4 Apache children; live OPcache settings; changed timestamp served immediately.')
