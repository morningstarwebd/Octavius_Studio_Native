#!/usr/bin/env python
"""Catalogue rebrand codemod v2: scoped, structural where positional context matters.

Classes:
 A global-unique quoted: fi-*-fx ids, lumetri-color, film-impact-* category slugs, FI: displays
 B transition hostKinds: only in transition-scoped files (path contains 'transition'
   or explicit allowlist), excluding structurally-rewritten catalogue files
 C transition donorIds: same scope as B
 D captions id+display: only caption-scoped files
 Structural: adopted catalog-*.ts (positional ready/partial/pending args),
   legacy video-transitions defs (id/kind fields), FI_* const identifiers in TS.
Dry-run by default; --apply writes. Excludes native-gpui, filmcraft-main, graft,
docs, connector, dist, node_modules, generated caption registry.
"""
import pathlib, re, json, sys, collections

ROOT = pathlib.Path(__file__).resolve().parents[2]
APPLY = "--apply" in sys.argv
BASIC_KINDS = {"none", "fade", "slide", "wipe", "flip", "clockWipe", "star", "circle", "rectangle"}

CAPTIONS = {
    "kalakar-gfxm":        ("ocx-cap-bodoni-radiance",    "Bodoni Radiance"),
    "kalakar-glow":        ("ocx-cap-imperial-lime",      "Imperial Lime"),
    "kalakar":             ("ocx-cap-regal-lime",         "Regal Lime"),
    "deep-glow":           ("ocx-cap-amethyst-pulse",     "Amethyst Pulse"),
    "kalakar-word":        ("ocx-cap-sovereign-focus",    "Sovereign Focus"),
    "kalakar-shadow":      ("ocx-cap-golden-scepter",     "Golden Scepter"),
    "hormozi-style":       ("ocx-cap-chartreuse-monarch", "Chartreuse Monarch"),
    "double-trouble":      ("ocx-cap-twin-crown",         "Twin Crown"),
    "devin-jatho":         ("ocx-cap-violet-emperor",     "Violet Emperor"),
    "black-punch":         ("ocx-cap-obsidian-punch",     "Obsidian Punch"),
    "tabahi":              ("ocx-cap-royal-impact",       "Royal Impact"),
    "seedha-saadha":       ("ocx-cap-majestic-pop",       "Majestic Pop"),
    "ziada":               ("ocx-cap-tiered-crown",       "Tiered Crown"),
    "mota":                ("ocx-cap-emerald-regal",      "Emerald Regal"),
    "ali-abdaal":          ("ocx-cap-ivory-scholar",      "Ivory Scholar"),
    "clean-motion":        ("ocx-cap-alabaster-fade",     "Alabaster Fade"),
    "clean-glow-style":    ("ocx-cap-pearl-glow",         "Pearl Glow"),
    "kalakar-clean":       ("ocx-cap-ivory-serene",       "Ivory Serene"),
    "search-bar":          ("ocx-cap-regent-rise",        "Regent Rise"),
    "dull":                ("ocx-cap-velvet-script",      "Velvet Script"),
    "bubble-style":        ("ocx-cap-jade-bubble",        "Jade Bubble"),
    "editing-skool":       ("ocx-cap-crown-punch",        "Crown Punch"),
    "mr-beast-style-1":    ("ocx-cap-grand-impact",       "Grand Impact"),
    "mr-beast-style-2":    ("ocx-cap-golden-thunder",     "Golden Thunder"),
    "highlighted-word":    ("ocx-cap-amber-regal",        "Amber Regal"),
    "top-up":              ("ocx-cap-topaz-highlight",    "Topaz Highlight"),
    "zero-gravity":        ("ocx-cap-ethereal-levitation","Ethereal Levitation"),
    "delhi":               ("ocx-cap-silver-cinema",      "Silver Cinéma"),
    "iman-gadzhi":         ("ocx-cap-sovereign-statement","Sovereign Statement"),
    "pixelated-word":      ("ocx-cap-digital-duchess",    "Digital Duchess"),
    "liquid-glass":        ("ocx-cap-venetian-glass",     "Venetian Glass"),
}
CAPTION_DISPLAY = {
    "Kalakar GFXM": "Bodoni Radiance", "Kalakar Glow": "Imperial Lime", "Kalakar": "Regal Lime",
    "Deep Glow": "Amethyst Pulse", "Kalakar Word": "Sovereign Focus", "Kalakar Shadow": "Golden Scepter",
    "Hormozi Style": "Chartreuse Monarch", "Double Trouble": "Twin Crown", "Devin Jatho": "Violet Emperor",
    "Black Punch": "Obsidian Punch", "Tabahi": "Royal Impact", "Seedha Saadha": "Majestic Pop",
    "Ziada": "Tiered Crown", "Mota": "Emerald Regal", "Ali Abdaal": "Ivory Scholar",
    "Clean Motion": "Alabaster Fade", "Clean Glow Style": "Pearl Glow", "Kalakar Clean": "Ivory Serene",
    "Search Bar": "Regent Rise", "Lobster Soft": "Velvet Script", "Bubble Style": "Jade Bubble",
    "Editing Skool": "Crown Punch", "Mr Beast Style 1": "Grand Impact", "Mr Beast Style 2": "Golden Thunder",
    "Highlighted Word": "Amber Regal", "Top Up": "Topaz Highlight", "Zero Gravity": "Ethereal Levitation",
    "Delhi": "Silver Cinéma", "Iman Gadzhi": "Sovereign Statement",
    "Pixelated Word": "Digital Duchess", "Liquid Glass": "Venetian Glass",
}
FI_EFFECTS = {
    "fi-alpha-fx": ("ocx-fx-alpha-regal", "Alpha Regal"), "fi-blur-fx": ("ocx-fx-velvet-blur", "Velvet Blur"),
    "fi-vignette-fx": ("ocx-fx-noir-vignette", "Noir Vignette"), "fi-mosaic-fx": ("ocx-fx-marble-mosaic", "Marble Mosaic"),
    "fi-rounded-crop-fx": ("ocx-fx-arched-crop", "Arched Crop"), "fi-stroke-fx": ("ocx-fx-gilded-stroke", "Gilded Stroke"),
    "fi-long-shadow-fx": ("ocx-fx-regal-shadow", "Regal Shadow"), "fi-rgb-split-fx": ("ocx-fx-prism-split", "Prism Split"),
    "fi-edge-glow-fx": ("ocx-fx-halo-edge", "Halo Edge"), "fi-echo-glow-fx": ("ocx-fx-echo-halo", "Echo Halo"),
    "fi-bokeh-blur-fx": ("ocx-fx-bokeh-velvet", "Bokeh Velvet"), "fi-focus-blur-fx": ("ocx-fx-velvet-focus", "Velvet Focus"),
    "fi-glint-fx": ("ocx-fx-diamond-glint", "Diamond Glint"), "fi-light-leaks-fx": ("ocx-fx-aurora-leaks", "Aurora Leaks"),
    "fi-volumetric-rays-fx": ("ocx-fx-celestial-rays", "Celestial Rays"), "fi-wonder-glow-fx": ("ocx-fx-stardust-glow", "Stardust Glow"),
    "fi-camera-shake-fx": ("ocx-fx-tempest-shake", "Tempest Shake"),
}
FI_DISPLAY = {
    "FI: Alpha FX": "Alpha Regal", "FI: Blur FX": "Velvet Blur", "FI: Vignette FX": "Noir Vignette",
    "FI: Mosaic FX": "Marble Mosaic", "FI: Rounded Crop FX": "Arched Crop", "FI: Stroke FX": "Gilded Stroke",
    "FI: Long Shadow FX": "Regal Shadow", "FI: RGB Split FX": "Prism Split", "FI: Edge Glow FX": "Halo Edge",
    "FI: Echo Glow FX": "Echo Halo", "FI: Bokeh Blur FX": "Bokeh Velvet", "FI: Focus Blur FX": "Velvet Focus",
    "FI: Glint FX": "Diamond Glint", "FI: Light Leaks FX": "Aurora Leaks", "FI: Volumetric Rays FX": "Celestial Rays",
    "FI: Wonder Glow FX": "Stardust Glow", "FI: Camera Shake FX": "Tempest Shake",
}
CATEGORIES = {
    "film-impact-essential": "regal-essentials", "film-impact-lights": "luminous",
    "film-impact-motion": "kinetic", "film-impact-tools": "atelier-tools",
    "film-impact-animation": "animation-looks", "film-impact-distortions": "distortion-looks",
    "film-impact-essentials": "essential-looks", "film-impact-smart-tools": "smart-looks",
    "film-impact-transformers": "transformer-looks",
}
FI_KIND_GLOBAL = {  # legacy fi-* transition kinds (unique prefix -> global safe)
    "fi-motion-camera": "ocx-motion-camera", "fi-motion-tween": "ocx-motion-tween", "fi-shape-flow": "ocx-shape-flow",
}

def parse_adopted():
    rows = []
    base = ROOT / "apps/editor-ui/src/features/editor/data/adopted-transitions"
    for p in sorted(base.glob("catalog-*.ts")):
        t = p.read_text(encoding="utf-8")
        for m in re.finditer(r'(ready|partial)\(\s*\n?\s*"([^"]+)"\s*,\s*\n?\s*"([^"]+)"\s*,\s*\n?\s*"([^"]+)"\s*,\s*\n?\s*"([^"]+)"', t):
            _, donor, disp, grp, host = m.groups()
            rows.append((donor, disp, host))
        for m in re.finditer(r'pending\(\s*\n?\s*"([^"]+)"\s*,\s*\n?\s*"([^"]+)"', t):
            rows.append((m.group(1), m.group(2), None))
    return rows

def host_new(host):
    if host in BASIC_KINDS or host.startswith("ocx-"):
        return host
    if host in FI_KIND_GLOBAL:
        return FI_KIND_GLOBAL[host]
    return "ocx-" + host

def build():
    adopted = parse_adopted()
    donor_pairs = {d: "ocx-tr-" + d.replace("_", "-") for d, _, _ in adopted}
    host_pairs = {}
    for _, _, host in adopted:
        if host and host not in BASIC_KINDS:
            host_pairs[host] = "ocx-" + host
    legacy = []
    for name in ("transitions-base.ts", "transitions-extended.ts"):
        p = ROOT / f"apps/editor-ui/src/features/editor/data/video-transitions/{name}"
        t = p.read_text(encoding="utf-8")
        for m in re.finditer(r'id\s*:\s*"([^"]+)"\s*,\s*kind\s*:\s*"([^"]+)"', t):
            lid, kind = m.groups()
            legacy.append((lid, kind))
            if kind not in BASIC_KINDS:
                host_pairs[kind] = host_new(kind)
    for k, v in FI_KIND_GLOBAL.items():
        host_pairs[k] = v
    global_pairs = {}
    global_pairs.update(CATEGORIES)
    global_pairs["lumetri-color"] = "ocx-color-grade"
    for old, (nid, _) in FI_EFFECTS.items(): global_pairs[old] = nid
    for old, new in FI_DISPLAY.items(): global_pairs[old] = new
    cap_pairs = {}
    for old, (nid, _) in CAPTIONS.items(): cap_pairs[old] = nid
    cap_pairs.update(CAPTION_DISPLAY)
    for d in (donor_pairs, host_pairs, global_pairs, cap_pairs):
        assert not (set(d.values()) & BASIC_KINDS), "keep-list collision"
    meta = {
        "captions": [{"old_id": k, "new_id": v[0], "new_name": v[1]} for k, v in CAPTIONS.items()],
        "effects": [{"old_id": k, "new_id": v[0], "new_name": v[1]} for k, v in FI_EFFECTS.items()]
                   + [{"old_id": "lumetri-color", "new_id": "ocx-color-grade", "new_name": "Color Grading (unchanged)"}],
        "adopted_transitions": [{"old_donor_id": d, "new_id": donor_pairs[d], "display": disp,
                                  "old_host_kind": h, "new_host_kind": host_new(h) if h else None} for d, disp, h in adopted],
        "legacy_transitions": [{"old_id": lid, "new_id": "ocx-tr-" + (lid[2:] if lid.startswith("t-") else lid),
                                 "old_kind": k, "new_kind": host_new(k)} for lid, k in legacy],
        "categories": CATEGORIES,
    }
    return global_pairs, cap_pairs, host_pairs, donor_pairs, meta

SCOPES = [ROOT / "apps/editor-ui/src", ROOT / "apps/editor-ui/tests",
          ROOT / "rust/export/crates", ROOT / "rust/export/tests",
          ROOT / "rust/engine/crates/octavius-core/src",
          ROOT / "specs/canonical-text-schema"]
EXCLUDE_FILES = {"caption_templates_registry.rs"}
STRUCTURAL_CATALOGS = {"catalog-base.ts", "catalog-extended.ts", "catalog-legacy.ts"}
LEGACY_FILES = {"transitions-base.ts", "transitions-extended.ts"}
TRANSITION_EXTRA = {"droppable.tsx", "timeline-drop-helpers.ts", "timeline-clip-interactions.ts",
                    "part_01.ts"}  # part_01 only counted when path has snapshot-validator (checked below)
CAPTION_EXTRA = {"text.rs"}

def in_caption_scope(rel_posix, name):
    low = rel_posix.lower()
    if name in CAPTION_EXTRA: return True
    return any(k in low for k in ("caption", "preset", "subtitle", "template", "typography"))

def in_transition_scope(rel_posix, name):
    low = rel_posix.lower()
    if "snapshot-validator" in low: return True
    if name in TRANSITION_EXTRA and name != "part_01.ts": return True
    return "transition" in low

def apply_pairs(text, pairs, counts):
    for old, new in sorted(pairs.items(), key=lambda kv: -len(kv[0])):
        for q in ('"', "'"):
            c = text.count(f"{q}{old}{q}")
            if c:
                text = text.replace(f"{q}{old}{q}", f"{q}{new}{q}")
                counts[f"{old}"] += c
    return text

def scrub_donor_text(text, counts):
    t, n = re.subn(r'Donor-faithful:[^"]*?\.\s+', "", text)
    if n: counts["<donor-desc-prefix>"] += n; text = t
    t, n = re.subn(r'\bdonor\'s\b', "the original", text)
    if n: counts["<donors>"] += n; text = t
    t, n = re.subn(r'\bDonor\b', "Original", text)
    if n: counts["<Donor>"] += n; text = t
    t, n = re.subn(r'\bdonor\b', "original", text)
    if n: counts["<donor>"] += n; text = t
    return text

def structural_catalog(text, donor_pairs, counts):
    def ready_repl(m):
        fn, donor, disp, grp, host = m.group(1), m.group(2), m.group(3), m.group(4), m.group(5)
        counts[f"catalog:{donor}"] += 1
        return f'{fn}({m.group(0).split("(",1)[1].split(chr(34))[0]}"{donor_pairs.get(donor, donor)}",\n\t\t"{disp}",\n\t\t"{grp}",\n\t\t"{host_new(host)}"'
    # simpler: replace arg1 and arg4 in-place via spans is fragile with formatting;
    # use regex that preserves separators
    pat = re.compile(r'(ready|partial)\((\s*")([^"]+)(")(\s*,\s*")([^"]+)("\s*,\s*")([^"]+)("\s*,\s*")([^"]+)(")')
    def repl(m):
        # groups: 1 fn, 2 open, 3 donor, 4 close, 5 sep+open, 6 disp,
        # 7 close+sep+open, 8 grp, 9 close+sep+open, 10 host, 11 close
        g = [m.group(i) for i in range(1, 12)]
        fn, s1, donor, c1, s2, disp, s3, grp, s4, host, c4 = g
        counts[f"catalog:{donor}"] += 1
        return f"{fn}({s1}{donor_pairs.get(donor, donor)}{c1}{s2}{disp}{s3}{grp}{s4}{host_new(host)}{c4}"
    text = pat.sub(repl, text)
    pat2 = re.compile(r'(pending\((\s*")([^"]+)("))')
    def repl2(m):
        counts[f"catalog-pending:{m.group(3)}"] += 1
        return f'{m.group(1).split(m.group(3))[0]}{donor_pairs.get(m.group(3), m.group(3))}{m.group(4)}'
    text = pat2.sub(repl2, text)
    return text

def structural_legacy(text, counts):
    pat = re.compile(r'(id\s*:\s*")([^"]+)("\s*,\s*\n?\s*kind\s*:\s*")([^"]+)(")')
    def repl(m):
        lid, kind = m.group(2), m.group(4)
        if lid.startswith("ocx-tr-"):
            nid = lid
        else:
            slug = lid[2:] if lid.startswith("t-") else lid
            if slug.startswith("fi-"): slug = slug[3:]
            nid = "ocx-tr-" + slug
        counts[f"legacy:{lid}"] += 1
        return f'{m.group(1)}{nid}{m.group(3)}{host_new(kind)}{m.group(5)}'
    return pat.sub(repl, text)

def main():
    sys.stdout.reconfigure(encoding="utf-8")
    gp, cap, hp, dp, meta = build()
    out = pathlib.Path(__file__).with_name("mapping.json")
    out.write_text(json.dumps({"global": gp, "captions": cap, "transition_host_kinds": hp,
                                "transition_donor_ids": dp, "meta": meta}, indent=1, ensure_ascii=False), encoding="utf-8")
    counts = collections.Counter()
    changed = []
    files = []
    for s in SCOPES:
        for p in s.rglob("*"):
            if p.is_file() and p.suffix in (".ts", ".tsx", ".rs", ".json") and p.name not in EXCLUDE_FILES \
               and not ({"node_modules", "dist", "target"} & set(p.parts)):
                files.append(p)
    for p in files:
        rel = p.relative_to(ROOT).as_posix()
        text = p.read_text(encoding="utf-8", errors="ignore")
        orig = text
        if p.name in STRUCTURAL_CATALOGS:
            text = structural_catalog(text, dp, counts)
            text = scrub_donor_text(text, counts)
            text, n = re.subn(r'\bdonorId\b', "id", text)
            if n: counts["<donorId-field>"] += n
            # catalog files also need global category pairs (none expected) - skip B/C/D (structural)
            text = apply_pairs(text, gp, counts)
        elif p.name in LEGACY_FILES and "video-transitions" in rel:
            text = structural_legacy(text, counts)
            text = scrub_donor_text(text, counts)
            text = apply_pairs(text, gp, counts)
            # FI_* const identifiers in TS
            text, n = re.subn(r'\bFI_([A-Z][A-Z0-9_]*)\b', r"OCX_\1", text)
            if n: counts["<FI_-consts-legacyfile>"] += n
        else:
            text = apply_pairs(text, gp, counts)
            if in_caption_scope(rel, p.name):
                text = apply_pairs(text, cap, counts)
            if in_transition_scope(rel, p.name):
                # donor ids: underscore tokens only (unique); single-word donor
                # ids (slide/wipe/push/flare...) collide with host kinds and are
                # handled positionally in catalogues + alias phase.
                text = apply_pairs(text, {k: v for k, v in dp.items() if "_" in k}, counts)
                text = apply_pairs(text, hp, counts)
            if "adopted-transitions" in rel:
                text, n = re.subn(r'\bdonorId\b', "id", text)
                if n: counts["<donorId-field>"] += n
                text = scrub_donor_text(text, counts)
        if rel.startswith("apps/editor-ui/"):
            text, n = re.subn(r'\bFI_([A-Z][A-Z0-9_]*)\b', r"OCX_\1", text)
            if n: counts["<FI_-consts>"] += n
        if rel.startswith("rust/export/"):
            t2 = text.replace("FilmImpact", "Octavius")
            if t2 != text: counts["<FilmImpact-word>"] += 1; text = t2
        if text != orig:
            changed.append(rel)
            if APPLY:
                p.write_text(text, encoding="utf-8")
    print(f"APPLY={APPLY} files_changed={len(changed)}")
    for rel in sorted(changed): print("  ", rel)
    print("special:", {k: v for k, v in sorted(counts.items()) if k.startswith("<")})
    allpairs = {**gp, **cap, **hp, **dp}
    zero = [o for o in allpairs if counts[o] == 0 and not o.startswith("catalog")]
    print(f"zero-hit pairs: {len(zero)}", zero[:50])
    print("top counts:", counts.most_common(15))
    print("mapping:", out.relative_to(ROOT))

if __name__ == "__main__":
    main()
