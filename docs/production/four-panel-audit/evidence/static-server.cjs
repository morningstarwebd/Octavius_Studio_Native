// Minimal static file server for the Octavius static export on IPv6 loopback :3000.
const http = require("http");
const fs = require("fs");
const path = require("path");

const root = process.argv[2];
const port = 3000;
const types = {
  ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript",
  ".css": "text/css", ".json": "application/json", ".svg": "image/svg+xml",
  ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".webp": "image/webp",
  ".woff": "font/woff", ".woff2": "font/woff2", ".ttf": "font/ttf", ".wasm": "application/wasm",
  ".mp4": "video/mp4", ".ico": "image/x-icon", ".txt": "text/plain",
};

http.createServer((req, res) => {
  let p = decodeURIComponent(req.url.split("?")[0]);
  if (p.endsWith("/")) p += "index.html";
  let file = path.join(root, p);
  if (!file.startsWith(root)) { res.writeHead(403); res.end(); return; }
  if (!fs.existsSync(file) || fs.statSync(file).isDirectory()) {
    const withHtml = file + ".html";
    if (fs.existsSync(withHtml)) file = withHtml;
    else { res.writeHead(404); res.end("not found"); return; }
  }
  res.writeHead(200, { "Content-Type": types[path.extname(file)] || "application/octet-stream" });
  fs.createReadStream(file).pipe(res);
}).listen(port, "::1", () => console.log(`serving ${root} on http://[::1]:${port}`));
