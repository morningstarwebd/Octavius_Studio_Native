# Silent data-loss audit

Repo engineering rule §16 requires this question to be answered explicitly:
**"What silent edit-loss is still possible?"**

**Status: TEMPLATE — answered with evidence after the run.**

## Surfaces to audit (source inspection + run evidence)

| Surface | Question | Source anchor | Evidence | Verdict |
|---|---|---|---|---|
| Autosave | Does debounced localStorage save drop edits on navigation/close? | `editor.tsx:177-224` (`SET_PLAYHEAD` excluded) | CK4/CK6 SHA identical | No silent loss proven |
| Loader | Which clip/asset types are silently deleted on load? | `editor-storage.ts:80-82` drops `adjustment`/`colormatte` | CK1 vs injected payload | Silent loss observed |
| Preview | Does historical preview hydrate the live store? | prior gap G-notes: "Preview hydrates the live store" | snapshots CK3 vs CK4 | No silent loss proven |
| Merge | Does combine default to "ours" and drop conflicting data? | repo rule §7 / open R4 | conflict test N4 | Not tested |
| VCS UI | Is `VCS_ENABLED=false` hiding save/history entirely? | `native-vcs-client.ts:29` | P8 gates / P08-A | Silent loss observed |
| Save notices | Are native errors swallowed into "Saved"? | `navbar.tsx:180,214` | P08-B candidate validation | No silent loss proven |
| Candidate rule | Can a failed candidate mutate the active project? | repo rule §5 | P08-B / N1 malformed reject | No silent loss proven |
| Effects | Does remove-all drop param tracks correctly? | `applied-effects-section.tsx:76-91` | P05-D bypass/remove | No silent loss proven |
| Subtitles | Do per-word maps survive save/reopen? | `caption-preview.tsx:629-661` | CK3/CK6 verified identical | No silent loss proven |
| Export | Is a partial invalid artifact published on cancel? | `tauri-export-adapter.ts:118,188` | P07-B / P09 cancel cleanup | No silent loss proven |

## Verdict format

For each surface: `No silent loss proven` / `Silent loss observed` / `Not tested` with
the exact evidence. "Not tested" must not be worded as "no issue found".

## Mandatory conclusion

List every remaining silent-edit-loss path and put each into
`../09_REMEDIATION/PRIORITIZED_BACKLOG.md` with P0/P1 severity.
