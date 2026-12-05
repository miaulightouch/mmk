// Serves src/ for UI work in a normal browser (dev-mock.js stands in for Tauri).
// usage: node tools/serve-ui.mjs [port]
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../src');
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.jsonl': 'application/json' };
const port = Number(process.argv[2] || 5178);
http
  .createServer((req, res) => {
    const rel = decodeURIComponent(req.url.split('?')[0]);
    const p = path.join(root, rel === '/' ? 'index.html' : rel);
    if (!p.startsWith(root)) return res.writeHead(403).end();
    fs.readFile(p, (e, d) => {
      if (e) return res.writeHead(404).end();
      res.writeHead(200, { 'content-type': types[path.extname(p)] || 'application/octet-stream', 'cache-control': 'no-store' });
      res.end(d);
    });
  })
  .listen(port, '127.0.0.1', () => console.log(`http://127.0.0.1:${port}/`));
