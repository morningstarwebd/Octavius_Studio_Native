/** Minimal XML helpers — no external dependency. */
export function escapeXml(s) {
    return s
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;")
        .replace(/'/g, "&apos;");
}
export function tag(name, content, attrs) {
    const a = attrs ? " " + Object.entries(attrs).map(([k, v]) => `${k}="${escapeXml(v)}"`).join(" ") : "";
    return `<${name}${a}>${content}</${name}>`;
}
export function selfTag(name, attrs) {
    const a = attrs ? " " + Object.entries(attrs).map(([k, v]) => `${k}="${escapeXml(v)}"`).join(" ") : "";
    return `<${name}${a}/>`;
}
export function cdata(s) {
    return `<![CDATA[${s.replace(/]]>/g, "]]]]><![CDATA[>")}]]>`;
}
