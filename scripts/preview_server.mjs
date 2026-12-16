import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';

const ROOT_DIR = path.resolve(process.cwd());
const PORT = Number(process.env.PORT || 3000);
const HOST = '0.0.0.0';

function listRepoFiles(dir, prefix = '') {
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  const results = [];
  for (const entry of entries) {
    if (entry.name === 'node_modules' || entry.name === '.git' || entry.name === 'target') {
      continue;
    }
    const rel = prefix ? `${prefix}/${entry.name}` : entry.name;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...listRepoFiles(full, rel));
    } else {
      results.push(rel);
    }
  }
  return results.sort();
}

function escapeHtml(str) {
  return str
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
}

const server = http.createServer((req, res) => {
  const url = new URL(req.url || '/', `http://${req.headers.host || 'localhost'}`);

  if (url.pathname === '/file') {
    const relPath = url.searchParams.get('path') || '';
    const resolved = path.resolve(ROOT_DIR, relPath);
    if (!resolved.startsWith(ROOT_DIR + path.sep) || !fs.existsSync(resolved)) {
      res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('File not found');
      return;
    }
    const stat = fs.statSync(resolved);
    if (!stat.isFile()) {
      res.writeHead(400, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('Not a file');
      return;
    }
    const content = fs.readFileSync(resolved, 'utf8');
    res.writeHead(200, { 'Content-Type': 'text/plain; charset=utf-8' });
    res.end(content);
    return;
  }

  const files = listRepoFiles(ROOT_DIR);
  const items = files
    .map(
      (f) =>
        `<li><a href="/file?path=${encodeURIComponent(f)}">${escapeHtml(f)}</a></li>`,
    )
    .join('\n');

  const html = `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Geometry+ — Godot 4 + Rust GDExtension Repository</title>
  <style>
    body { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; background: #0f141c; color: #e2e8f0; margin: 2rem auto; max-width: 920px; padding: 0 1rem; line-height: 1.5; }
    h1 { color: #7dd3fc; margin-bottom: 0.25rem; }
    .note { background: #172030; border: 1px solid #293548; padding: 1rem; border-radius: 6px; margin: 1rem 0; }
    code { color: #6ee7b7; }
    ul { columns: 2; gap: 1.5rem; padding-left: 1.25rem; font-size: 0.9rem; }
    a { color: #93c5fd; text-decoration: none; }
    a:hover { text-decoration: underline; }
    @media (max-width: 720px) { ul { columns: 1; } }
  </style>
</head>
<body>
  <h1>Geometry+ (Godot 4 Plugin &amp; Rust GDExtension)</h1>
  <p>This workspace contains the native <strong>Rust GDExtension</strong> + <strong>GDScript Godot 4</strong> plugin source repository (not a browser simulation).</p>
  <div class="note">
    <strong>Build &amp; Test Locally:</strong><br />
    Linux: <code>./scripts/test.sh &amp;&amp; ./scripts/build.sh</code><br />
    Windows: <code>.\\scripts\\test.ps1; .\\scripts\\build.ps1</code><br />
    Package ZIP: <code>./scripts/package.sh</code>
  </div>
  <h2>Repository Files (${files.length})</h2>
  <ul>${items}</ul>
</body>
</html>`;

  res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
  res.end(html);
});

server.listen(PORT, HOST, () => {
  console.log(`Geometry+ repository viewer listening on http://${HOST}:${PORT}`);
});
