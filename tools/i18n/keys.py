import glob, re, sys, json

ROOT = sys.argv[1]
OUT = sys.argv[2]
BS = chr(92)
keys = set()
pat = re.compile(r'\btrf?\("((?:[^"' + BS + BS + ']|' + BS + BS + '.)*)"')
for p in glob.glob(ROOT + '/app/src/**/*.rs', recursive=True) + glob.glob(ROOT + '/core/src/**/*.rs', recursive=True):
    s = open(p, encoding='utf-8').read()
    for m in pat.finditer(s):
        keys.add(m.group(1).encode('utf-8').decode('unicode_escape'))
    for m in re.finditer(r'title: "([A-Za-z][^"]*)"', s):
        keys.add(m.group(1))
    for m in re.finditer(r'tool_button\(app, ui, Icon::\w+, "([^"]+)"', s):
        keys.add(m.group(1))
keys.update(['Merge Conflicts', 'Staged', 'Changes', 'Unversioned Files', 'Local', 'Remote', 'Tags'])
keys.discard('')
keys = sorted(keys)
json.dump(keys, open(OUT, 'w', encoding='utf-8'), ensure_ascii=False, indent=0)
print(len(keys))
