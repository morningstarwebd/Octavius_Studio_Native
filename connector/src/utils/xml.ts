/** Minimal XML helpers — no external dependency. */

export function escapeXml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&apos;");
}

export function tag(name: string, content: string, attrs?: Record<string, string>): string {
  const a = attrs ? " " + Object.entries(attrs).map(([k, v]) => `${k}="${escapeXml(v)}"`).join(" ") : "";
  return `<${name}${a}>${content}</${name}>`;
}

export function selfTag(name: string, attrs?: Record<string, string>): string {
  const a = attrs ? " " + Object.entries(attrs).map(([k, v]) => `${k}="${escapeXml(v)}"`).join(" ") : "";
  return `<${name}${a}/>`;
}

export function cdata(s: string): string {
  return `<![CDATA[${s.replace(/]]>/g, "]]]]><![CDATA[>")}]]>`;
}
