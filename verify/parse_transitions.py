import re
import glob

transitions = []
for f in sorted(glob.glob('apps/editor-ui/src/features/editor/data/adopted-transitions/catalog-*.ts')):
    with open(f, encoding='utf-8') as fh:
        content = fh.read()
    for m in re.finditer(r'(ready|partial|pending)\(\s*"([^"]+)",\s*"([^"]+)",\s*"([^"]+)"', content):
        status, id_, name, group = m.groups()
        badge = 'Approx' if status == 'partial' else ('Soon' if status == 'pending' else '')
        transitions.append((name, group, badge, id_))

print(f"Total transitions: {len(transitions)}")
with open('verify/transitions_dump.txt', 'w', encoding='utf-8') as out:
    for name, group, badge, id_ in transitions:
        out.write(f"{group}\t{name}\t{badge}\t{id_}\n")
