/** Minimal XML helpers — no external dependency. */
export declare function escapeXml(s: string): string;
export declare function tag(name: string, content: string, attrs?: Record<string, string>): string;
export declare function selfTag(name: string, attrs?: Record<string, string>): string;
export declare function cdata(s: string): string;
