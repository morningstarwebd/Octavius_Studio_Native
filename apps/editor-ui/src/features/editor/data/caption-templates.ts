import type { CaptionTemplate } from "./caption-template-types";

export const templates: CaptionTemplate[] = [
{
	// Bodoni Radiance: white Libre Bodoni lowercase base with a soft white glow (source:
	// 40px blur at 25% opacity); power words switch to huge Anton
	// uppercase with a vertical yellow→orange gradient fill. Entrance is
	// the template's soft-focus blur-in. Gradient angle 180 == CSS
	// "to bottom" (both Octavius renderers share the CSS angle
	// convention), matching the source's vertical gradient. Listed first
	// so the recreation is easy to find in the gallery.
	"id": "ocx-cap-bodoni-radiance",
	"name": "Bodoni Radiance",
	"category": "creator",
	"typography": {
		"fontFamily": "Libre Bodoni",
		"fontWeight": 400,
		"fontSize": 105,
		"textTransform": "lowercase",
		"lineHeight": 1,
		"letterSpacing": -8
	},
	"colors": {
		"text": "#FFFFFF",
		"highlight": "#FF8400",
		"glow": "#FFFFFF"
	},
	"effects": {
		"glow": {
			"radius": 40,
			"color": "#FFFFFF",
			"intensity": 2,
			"opacity": 0.25
		}
	},
	"wordBehavior": {
		"mode": "keywordHighlight",
		"activeWordColor": "#FF8400",
		"activeTypography": {
			"fontFamily": "Anton",
			"fontWeight": 400,
			"fontSize": 1.266,
			"textTransform": "uppercase",
			"gradient": {
				"type": "linear",
				"angle": 180,
				"colorA": "#FFEC00",
				"colorB": "#C14000",
				"stops": [
					{ "color": "#FFEC00", "position": 0 },
					{ "color": "#FF8400", "position": 0.434 },
					{ "color": "#C14000", "position": 1 }
				],
				"gradient": "linear-gradient(180deg, #FFEC00 0%, #FF8400 43.4%, #C14000 100%)"
			}
		}
	},
	"animation": {
		"entry": "softFocus",
		"durationMs": 400
	}
},
{
	"id": "ocx-cap-imperial-lime",
	"name": "Imperial Lime",
	"category": "neon",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 104,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"colors": {
		"text": "#FFFFFF",
		"highlight": "#C8FF00",
		"glow": "#C8FF00"
	},
	"effects": {
		"glow": {
			"radius": 22,
			"color": "#C8FF00",
			"intensity": 1.2
		}
	},
	"wordBehavior": {
		"mode": "keywordHighlight",
		"activeWordColor": "#C8FF00",
		"layoutMode": "break",
		"breakMode": "centre",
		"breakRowScale": 0.55
	},
	"animation": {
		"entry": "slideUpImpact",
		"durationMs": 200
	}
},
{
	"id": "ocx-cap-regal-lime",
	"name": "Regal Lime",
	"category": "neon",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 100,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"colors": {
		"text": "#FFFFFF",
		"highlight": "#C8FF00"
	},
	"effects": {
		"glow": {
			"radius": 10,
			"color": "#C8FF00",
			"intensity": 0.8
		}
	},
	"wordBehavior": {
		"mode": "keywordHighlight",
		"activeWordColor": "#C8FF00",
		"layoutMode": "break",
		"breakMode": "centre",
		"breakRowScale": 0.6
	},
	"animation": {
		"entry": "slideUpImpact",
		"durationMs": 180
	}
},
{
	"id": "ocx-cap-amethyst-pulse",
	"name": "Amethyst Pulse",
	"category": "neon",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 100,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"colors": {
		"text": "#FFFFFF",
		"glow": "#BF5FFF"
	},
	"effects": {
		"glow": {
			"radius": 24,
			"color": "#BF5FFF",
			"intensity": 1.4
		}
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "pulseGlow",
		"durationMs": 300
	}
},
{
	"id": "ocx-cap-sovereign-focus",
	"name": "Sovereign Focus",
	"category": "neon",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 88,
		"lineHeight": 1,
		"textTransform": "uppercase"
	},
	"colors": {
		"text": "#FFFFFF"
	},
	"wordBehavior": {
		"mode": "blurInactive",
		"inactiveWordOpacity": 0.25,
		"layoutMode": "break",
		"breakMode": "centre",
		"breakRowScale": 0.5
	},
	"effects": {
		"blur": {
			"amount": 6
		}
	},
	"animation": {
		"entry": "wordReveal",
		"durationMs": 300,
		"perWordStaggerMs": 70
	}
},
{
	"id": "ocx-cap-golden-scepter",
	"name": "Golden Scepter",
	"category": "bold",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 96,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"colors": {
		"text": "#FFFFFF",
		"highlight": "#FF9500"
	},
	"effects": {
		"shadow": {
			"x": 4,
			"y": 4,
			"blur": 2,
			"color": "#000000"
		}
	},
	"wordBehavior": {
		"mode": "keywordHighlight",
		"activeWordColor": "#FF9500",
		"layoutMode": "break",
		"breakMode": "centre",
		"breakRowScale": 0.6
	},
	"animation": {
		"entry": "slideUpImpact",
		"durationMs": 200
	}
},
{
	"id": "ocx-cap-chartreuse-monarch",
	"name": "Chartreuse Monarch",
	"category": "bold",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 112,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"colors": {
		"text": "#A8E535"
	},
	"effects": {
		"shadow": {
			"x": 8,
			"y": 8,
			"blur": 4,
			"color": "rgba(0,0,0,0.95)"
		},
		"stroke": {
			"width": 0.03,
			"color": "#000000"
		}
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "scalePop",
		"durationMs": 180
	}
},
{
	"id": "ocx-cap-twin-crown",
	"name": "Twin Crown",
	"category": "bold",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 88,
		"lineHeight": 1,
		"textTransform": "uppercase"
	},
	"layout": {
		"align": "center",
		"lineGap": 0.2,
		"borderRadius": 8,
		"containerPaddingX": 22,
		"containerPaddingY": 12
	},
	"colors": {
		"text": "#FFFFFF",
		"background": "rgba(0,0,0,0.85)"
	},
	"wordBehavior": {
		"mode": "doubleLine"
	},
	"animation": {
		"entry": "staggeredLineReveal",
		"durationMs": 260,
		"perWordStaggerMs": 50
	}
},
{
	"id": "ocx-cap-violet-emperor",
	"name": "Violet Emperor",
	"category": "bold",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 108,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"colors": {
		"text": "#B56DFF"
	},
	"effects": {
		"shadow": {
			"x": 6,
			"y": 6,
			"blur": 16,
			"color": "rgba(0,0,0,0.75)"
		}
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "scalePop",
		"durationMs": 160
	}
},
{
	"id": "ocx-cap-obsidian-punch",
	"name": "Obsidian Punch",
	"category": "bold",
	"typography": {
		"fontFamily": "Luckiest Guy",
		"fontWeight": 400,
		"fontSize": 110,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"colors": {
		"text": "#111111"
	},
	"effects": {
		"stroke": {
			"width": 0.04,
			"color": "#FFFFFF"
		},
		"shadow": {
			"x": 3,
			"y": 3,
			"blur": 14,
			"color": "rgba(0,0,0,0.7)"
		}
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "scalePop",
		"durationMs": 180
	}
},
{
	"id": "ocx-cap-royal-impact",
	"name": "Royal Impact",
	"category": "bold",
	"typography": {
		"fontFamily": "Luckiest Guy",
		"fontWeight": 400,
		"fontSize": 108,
		"textTransform": "uppercase",
		"fontStyle": "italic",
		"lineHeight": 1
	},
	"colors": {
		"text": "#FFFFFF"
	},
	"effects": {
		"stroke": {
			"width": 0.05,
			"color": "#000000"
		},
		"shadow": {
			"x": 3,
			"y": 3,
			"blur": 0,
			"color": "#000000"
		}
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "slideUpImpact",
		"durationMs": 180
	}
},
{
	"id": "ocx-cap-majestic-pop",
	"name": "Majestic Pop",
	"category": "bold",
	"typography": {
		"fontFamily": "Luckiest Guy",
		"fontWeight": 400,
		"fontSize": 100,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"colors": {
		"text": "#FFFFFF"
	},
	"effects": {
		"stroke": {
			"width": 0.04,
			"color": "#000000"
		},
		"shadow": {
			"x": 4,
			"y": 4,
			"blur": 1,
			"color": "#000000"
		}
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "scalePop",
		"durationMs": 180
	}
},
{
	"id": "ocx-cap-tiered-crown",
	"name": "Tiered Crown",
	"category": "bold",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 80,
		"lineHeight": 1,
		"textTransform": "uppercase"
	},
	"layout": {
		"borderRadius": 10,
		"align": "center",
		"lineGap": 0.25,
		"containerPaddingX": 22,
		"containerPaddingY": 14
	},
	"colors": {
		"text": "#FFFFFF",
		"background": "rgba(10,10,10,0.9)"
	},
	"wordBehavior": {
		"mode": "stackedLines"
	},
	"animation": {
		"entry": "staggeredLineReveal",
		"durationMs": 220,
		"perWordStaggerMs": 60
	}
},
{
	"id": "ocx-cap-emerald-regal",
	"name": "Emerald Regal",
	"category": "bold",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 92,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"colors": {
		"text": "#FFFFFF",
		"highlight": "#86FF00"
	},
	"wordBehavior": {
		"mode": "keywordHighlight",
		"activeWordColor": "#86FF00"
	},
	"animation": {
		"entry": "karaoke",
		"durationMs": 100
	}
},
{
	"id": "ocx-cap-ivory-scholar",
	"name": "Ivory Scholar",
	"category": "minimal",
	"typography": {
		"fontFamily": "Poppins",
		"fontWeight": 600,
		"fontSize": 72,
		"lineHeight": 1.2
	},
	"layout": {
		"borderRadius": 10,
		"containerPaddingX": 20,
		"containerPaddingY": 12,
		"align": "center"
	},
	"colors": {
		"text": "#000000",
		"background": "rgba(255,255,255,0.95)"
	},
	"wordBehavior": {
		"mode": "splitBlocks"
	},
	"animation": {
		"entry": "slideUp",
		"durationMs": 160
	}
},
{
	"id": "ocx-cap-alabaster-fade",
	"name": "Alabaster Fade",
	"category": "minimal",
	"typography": {
		"fontFamily": "Inter",
		"fontWeight": 500,
		"fontSize": 68,
		"lineHeight": 1.15
	},
	"colors": {
		"text": "#FFFFFF"
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "fadeIn",
		"durationMs": 120
	}
},
{
	"id": "ocx-cap-pearl-glow",
	"name": "Pearl Glow",
	"category": "minimal",
	"typography": {
		"fontFamily": "Inter",
		"fontWeight": 500,
		"fontSize": 64,
		"lineHeight": 1.2
	},
	"colors": {
		"text": "#FFFFFF",
		"glow": "#FFFFFF"
	},
	"effects": {
		"glow": {
			"radius": 10,
			"color": "#FFFFFF",
			"intensity": 0.7
		}
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "fadeIn",
		"durationMs": 130
	}
},
{
	"id": "ocx-cap-ivory-serene",
	"name": "Ivory Serene",
	"category": "minimal",
	"typography": {
		"fontFamily": "Inter",
		"fontWeight": 500,
		"fontSize": 68,
		"lineHeight": 1.2
	},
	"colors": {
		"text": "#FFFFFF"
	},
	"effects": {
		"shadow": {
			"x": 1,
			"y": 1,
			"blur": 3,
			"color": "rgba(0,0,0,0.5)"
		}
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "fadeIn",
		"durationMs": 140
	}
},
{
	"id": "ocx-cap-regent-rise",
	"name": "Regent Rise",
	"category": "minimal",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 76,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"layout": {
		"borderRadius": 999,
		"align": "center",
		"containerPaddingX": 24,
		"containerPaddingY": 12
	},
	"colors": {
		"text": "#FFFFFF",
		"background": "rgba(0,0,0,0.88)"
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "slideUp",
		"durationMs": 160
	}
},
{
	"id": "ocx-cap-velvet-script",
	"name": "Velvet Script",
	"category": "minimal",
	"typography": {
		"fontFamily": "Lobster",
		"fontWeight": 400,
		"fontSize": 84,
		"lineHeight": 1.15
	},
	"colors": {
		"text": "#FFFFFF"
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"effects": {
		"stroke": {
			"width": 0.04,
			"color": "#000000"
		},
		"shadow": {
			"x": 3,
			"y": 3,
			"blur": 0,
			"color": "rgba(0,0,0,0.5)"
		}
	},
	"animation": {
		"entry": "wordReveal",
		"durationMs": 180,
		"perWordStaggerMs": 50
	}
},
{
	"id": "ocx-cap-jade-bubble",
	"name": "Jade Bubble",
	"category": "viral",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 92,
		"lineHeight": 1
	},
	"colors": {
		"text": "#FFFFFF",
		"highlight": "#48A680"
	},
	"wordBehavior": {
		"mode": "bubbleHighlight",
		"activeWordColor": "#FFFFFF",
		"highlightBackground": "#3DB87A"
	},
	"animation": {
		"entry": "scalePop",
		"durationMs": 140
	}
},
{
	"id": "ocx-cap-crown-punch",
	"name": "Crown Punch",
	"category": "viral",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 100,
		"lineHeight": 1,
		"textTransform": "uppercase"
	},
	"colors": {
		"text": "#FFFFFF",
		"highlight": "#FF8C00",
		"background": "#F48601"
	},
	"wordBehavior": {
		"mode": "singleWordPunch",
		"activeWordColor": "#FFFFFF",
		"highlightBackground": "#FF8C00"
	},
	"animation": {
		"entry": "scalePop",
		"durationMs": 130
	}
},
{
	"id": "ocx-cap-grand-impact",
	"name": "Grand Impact",
	"category": "viral",
	"typography": {
		"fontFamily": "Luckiest Guy",
		"fontWeight": 400,
		"fontSize": 110,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"colors": {
		"text": "#FFFFFF"
	},
	"effects": {
		"stroke": {
			"width": 0.055,
			"color": "#000000"
		},
		"shadow": {
			"x": 2,
			"y": 2,
			"blur": 2,
			"color": "#000000"
		}
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "scalePop",
		"durationMs": 180
	}
},
{
	"id": "ocx-cap-golden-thunder",
	"name": "Golden Thunder",
	"category": "viral",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 108,
		"lineHeight": 1,
		"textTransform": "uppercase"
	},
	"colors": {
		"text": "#FFD600"
	},
	"effects": {
		"stroke": {
			"width": 0.03,
			"color": "rgba(0,0,0,1)"
		},
		"shadow": {
			"x": 2,
			"y": 3,
			"blur": 0,
			"color": "rgba(0,0,0,0.95)"
		}
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "scalePop",
		"durationMs": 180
	}
},
{
	"id": "ocx-cap-amber-regal",
	"name": "Amber Regal",
	"category": "viral",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 92,
		"lineHeight": 1
	},
	"colors": {
		"text": "#FFFFFF",
		"highlight": "#FF9F1C"
	},
	"wordBehavior": {
		"mode": "keywordHighlight",
		"activeWordColor": "#FF9F1C"
	},
	"animation": {
		"entry": "karaoke",
		"durationMs": 100
	}
},
{
	"id": "ocx-cap-topaz-highlight",
	"name": "Topaz Highlight",
	"category": "viral",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 92,
		"lineHeight": 1
	},
	"colors": {
		"text": "#FFFFFF",
		"highlight": "#FFD600"
	},
	"wordBehavior": {
		"mode": "keywordHighlight",
		"activeWordColor": "#FFD600"
	},
	"animation": {
		"entry": "karaoke",
		"durationMs": 100
	}
},
{
	"id": "ocx-cap-ethereal-levitation",
	"name": "Ethereal Levitation",
	"category": "viral",
	"typography": {
		"fontFamily": "Bebas Neue",
		"fontWeight": 400,
		"fontSize": 88,
		"lineHeight": 1.2
	},
	"layout": {
		"align": "center",
		"borderRadius": 999,
		"containerPaddingX": 32,
		"containerPaddingY": 18
	},
	"colors": {
		"text": "#FFFFFF",
		"background": "#E5325E"
	},
	"wordBehavior": {
		"mode": "stackedLines"
	},
	"animation": {
		"entry": "staggeredLineReveal",
		"durationMs": 200,
		"perWordStaggerMs": 55
	}
},
{
	"id": "ocx-cap-silver-cinema",
	"name": "Silver Cinéma",
	"category": "cinematic",
	"typography": {
		"fontFamily": "Inter",
		"fontWeight": 300,
		"fontSize": 60,
		"lineHeight": 1.2
	},
	"colors": {
		"text": "#999999",
		"highlight": "#FFFFFF"
	},
	"effects": {
		"glow": {
			"radius": 20,
			"color": "#FFFFFF",
			"intensity": 0.5
		}
	},
	"wordBehavior": {
		"mode": "keywordHighlight",
		"activeWordColor": "#FFFFFF"
	},
	"animation": {
		"entry": "fadeIn",
		"durationMs": 250
	}
},
{
	"id": "ocx-cap-sovereign-statement",
	"name": "Sovereign Statement",
	"category": "creator",
	"typography": {
		"fontFamily": "Poppins",
		"fontWeight": 700,
		"fontSize": 80,
		"lineHeight": 1.1
	},
	"colors": {
		"text": "#FFFFFF"
	},
	"wordBehavior": {
		"mode": "plain"
	},
	"animation": {
		"entry": "slideUp",
		"durationMs": 160
	},
	"effects": {
		"shadow": {
			"x": 2,
			"y": 2,
			"blur": 12,
			"color": "rgba(0,0,0,0.5)"
		}
	}
},
{
	"id": "ocx-cap-digital-duchess",
	"name": "Digital Duchess",
	"category": "retro",
	"typography": {
		"fontFamily": "VT323",
		"fontWeight": 400,
		"fontSize": 92,
		"textTransform": "uppercase",
		"lineHeight": 1
	},
	"colors": {
		"text": "#E0FFE0"
	},
	"wordBehavior": {
		"mode": "retroPixel"
	},
	"animation": {
		"entry": "typeIn",
		"durationMs": 90
	},
	"effects": {
		"glow": {
			"radius": 8,
			"color": "#00FF41",
			"intensity": 0.6
		}
	}
},
{
	"id": "ocx-cap-venetian-glass",
	"name": "Venetian Glass",
	"category": "glass",
	"typography": {
		"fontFamily": "Poppins",
		"fontWeight": 400,
		"fontSize": 64,
		"lineHeight": 1.2
	},
	"layout": {
		"borderRadius": 40,
		"align": "center"
	},
	"colors": {
		"text": "#FFFFFF",
		"secondary": "#918B7C"
	},
	"effects": {
		"backdropBlur": 16,
		"stroke": {
			"width": 0.0078125,
			"color": "rgba(255,255,255,0.3)"
		}
	},
	"wordBehavior": {
		"mode": "glass"
	},
	"animation": {
		"entry": "fadeIn",
		"durationMs": 180
	}
},
];

export const DEFAULT_TEMPLATE_ID = "ocx-cap-alabaster-fade";

export const CATEGORY_LABELS: Record<string, string> = {
	neon: "Neon",
	bold: "Bold",
	minimal: "Minimal",
	cinematic: "Cinematic",
	viral: "Viral",
	creator: "Creator",
	retro: "Retro",
	glass: "Glass",
};

export const CATEGORY_ORDER = [
	"viral",
	"bold",
	"neon",
	"minimal",
	"cinematic",
	"creator",
	"retro",
	"glass",
] as const;

export const TEMPLATE_MAP: Record<string, CaptionTemplate> = Object.fromEntries(
	templates.map((t) => [t.id, t]),
);

/** Catalogue-rebrand alias: pre-rebrand template ids resolve to the
 *  canonical ocx-cap-* id so old saved projects keep their preset. */
export const LEGACY_CAPTION_TEMPLATE_ALIASES: Record<string, string> = {
	"kalakar-gfxm": "ocx-cap-bodoni-radiance",
	"kalakar-glow": "ocx-cap-imperial-lime",
	"kalakar": "ocx-cap-regal-lime",
	"deep-glow": "ocx-cap-amethyst-pulse",
	"kalakar-word": "ocx-cap-sovereign-focus",
	"kalakar-shadow": "ocx-cap-golden-scepter",
	"hormozi-style": "ocx-cap-chartreuse-monarch",
	"double-trouble": "ocx-cap-twin-crown",
	"devin-jatho": "ocx-cap-violet-emperor",
	"black-punch": "ocx-cap-obsidian-punch",
	"tabahi": "ocx-cap-royal-impact",
	"seedha-saadha": "ocx-cap-majestic-pop",
	"ziada": "ocx-cap-tiered-crown",
	"mota": "ocx-cap-emerald-regal",
	"ali-abdaal": "ocx-cap-ivory-scholar",
	"clean-motion": "ocx-cap-alabaster-fade",
	"clean-glow-style": "ocx-cap-pearl-glow",
	"kalakar-clean": "ocx-cap-ivory-serene",
	"search-bar": "ocx-cap-regent-rise",
	"dull": "ocx-cap-velvet-script",
	"bubble-style": "ocx-cap-jade-bubble",
	"editing-skool": "ocx-cap-crown-punch",
	"mr-beast-style-1": "ocx-cap-grand-impact",
	"mr-beast-style-2": "ocx-cap-golden-thunder",
	"highlighted-word": "ocx-cap-amber-regal",
	"top-up": "ocx-cap-topaz-highlight",
	"zero-gravity": "ocx-cap-ethereal-levitation",
	"delhi": "ocx-cap-silver-cinema",
	"iman-gadzhi": "ocx-cap-sovereign-statement",
	"pixelated-word": "ocx-cap-digital-duchess",
	"liquid-glass": "ocx-cap-venetian-glass",
};

export function resolveCaptionTemplateId(id: string): string {
	return LEGACY_CAPTION_TEMPLATE_ALIASES[id] ?? id;
}

export function getTemplate(id: string): CaptionTemplate {
	return TEMPLATE_MAP[resolveCaptionTemplateId(id)] ?? TEMPLATE_MAP[DEFAULT_TEMPLATE_ID];
}
