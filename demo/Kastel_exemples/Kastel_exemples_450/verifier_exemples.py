#!/usr/bin/env python3
"""Usage : python verifier_exemples.py <commande kastel> <dossier>"""
import sys, os, subprocess
cmd, root = sys.argv[1], sys.argv[2]
def norm(s): return s.replace('\r\n', '\n').replace('\r', '\n').rstrip()
ok = ko = 0
for d, _, fs in sorted(os.walk(root)):
    for f in sorted(fs):
        if not f.endswith('.ks'): continue
        p = os.path.join(d, f)
        exp = norm(open(p[:-3] + '.expected', encoding='utf-8').read())
        r = subprocess.run([cmd, p], capture_output=True, text=True, encoding='utf-8')
        if r.returncode == 0 and norm(r.stdout) == exp: ok += 1
        else:
            ko += 1; print('ECHEC', p); print((r.stderr or r.stdout)[:400])
print('%d reussis, %d echecs' % (ok, ko))
sys.exit(1 if ko else 0)
