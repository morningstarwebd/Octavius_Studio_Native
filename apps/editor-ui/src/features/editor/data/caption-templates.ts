import type { CaptionTemplate } from "./caption-template-types";

export const templates: CaptionTemplate[] = [
{
	"id": "kalakar-glow",
	"name": "Kalakar Glow",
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
	"id": "kalakar",
	"name": "Kalakar",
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
	"id": "deep-glow",
	"name": "Deep Glow",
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
	"id": "kalakar-word",
	"name": "Kalakar Word",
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
	"id": "kalakar-shadow",
	"name": "Kalakar Shadow",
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
	"id": "hormozi-style",
	"name": "Hormozi Style",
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
	"id": "double-trouble",
	"name": "Double Trouble",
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
	"id": "devin-jatho",
	"name": "Devin Jatho",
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
	"id": "black-punch",
	"name": "Black Punch",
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
	"id": "tabahi",
	"name": "Tabahi",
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
	"id": "seedha-saadha",
	"name": "Seedha Saadha",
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
	"id": "ziada",
	"name": "Ziada",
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
	"id": "mota",
	"name": "Mota",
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
	"id": "ali-abdaal",
	"name": "Ali Abdaal",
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
	"id": "clean-motion",
	"name": "Clean Motion",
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
	"id": "clean-glow-style",
	"name": "Clean Glow Style",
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
	"id": "kalakar-clean",
	"name": "Kalakar Clean",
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
	"id": "search-bar",
	"name": "Search Bar",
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
	"id": "dull",
	"name": "Lobster Soft",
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
	"id": "bubble-style",
	"name": "Bubble Style",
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
	"id": "editing-skool",
	"name": "Editing Skool",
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
	"id": "mr-beast-style-1",
	"name": "Mr Beast Style 1",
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
	"id": "mr-beast-style-2",
	"name": "Mr Beast Style 2",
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
	"id": "highlighted-word",
	"name": "Highlighted Word",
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
	"id": "top-up",
	"name": "Top Up",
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
	"id": "zero-gravity",
	"name": "Zero Gravity",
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
	"id": "delhi",
	"name": "Delhi",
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
	"id": "iman-gadzhi",
	"name": "Iman Gadzhi",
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
	"id": "pixelated-word",
	"name": "Pixelated Word",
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
	"id": "liquid-glass",
	"name": "Liquid Glass",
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

export const DEFAULT_TEMPLATE_ID = "clean-motion";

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

export function getTemplate(id: string): CaptionTemplate {
	return TEMPLATE_MAP[id] ?? TEMPLATE_MAP[DEFAULT_TEMPLATE_ID];
}
