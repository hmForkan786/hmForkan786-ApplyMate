// R3C-2 deterministic verification of the published SPA build tree.
// Node.js built-in modules only. Read-only: does not modify or delete any file.
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { createHash } from 'node:crypto';

const root = process.argv[2] || '../backend/public/build';
const sha = (buf) => createHash('sha256').update(buf).digest('hex');

function walk(dir, out = []) {
    for (const name of readdirSync(dir)) {
        const p = join(dir, name);
        if (statSync(p).isDirectory()) walk(p, out);
        else out.push(p);
    }
    return out;
}

const files = walk(root).sort();
const problems = [];

// Reject source maps and empty assets (the comment-only CSS shim is the sole
// deliberate exception, documented in the build configuration).
const allowedEmpty = new Set(['assets/app-tn0RQdqM.css']);
const rows = [];
for (const f of files) {
    const rel = relative(root, f).split(sep).join('/');
    const buf = readFileSync(f);
    if (rel.endsWith('.map')) problems.push(`source map present: ${rel}`);
    if (buf.length === 0 && !allowedEmpty.has(rel)) problems.push(`empty asset: ${rel}`);
    rows.push(`${sha(buf)}  ${rel}`);
}

// Validate manifest and every referenced file.
const manifestPath = join(root, 'manifest.json');
let manifest;
try {
    manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
} catch (e) {
    problems.push(`manifest.json missing or invalid: ${e.message}`);
}
if (manifest) {
    const expected = ['resources/css/app.css', 'resources/js/app.js'];
    const entries = Object.keys(manifest).filter((k) => manifest[k].isEntry).sort();
    if (entries.join(',') !== expected.join(',')) {
        problems.push(`entry keys mismatch: ${entries.join(',')}`);
    }
    const refs = new Set();
    for (const v of Object.values(manifest)) {
        if (v.file) refs.add(v.file);
        if (Array.isArray(v.css)) v.css.forEach((c) => refs.add(c));
    }
    for (const rel of refs) {
        const p = join(root, rel);
        let st;
        try { st = statSync(p); } catch { problems.push(`manifest ref missing: ${rel}`); continue; }
        if (!st.isFile() || (st.size === 0 && !allowedEmpty.has(rel))) {
            problems.push(`manifest ref not a non-empty file: ${rel}`);
        }
    }
    const present = new Set(files.map((f) => relative(root, f).split(sep).join('/')));
    for (const rel of refs) {
        if (!present.has(rel)) problems.push(`manifest ref absent from tree: ${rel}`);
    }
}

if (problems.length) {
    console.error('FAIL');
    problems.forEach((p) => console.error('  ' + p));
    process.exit(1);
}

console.log(`# spa-checksum root=${root} files=${rows.length}`);
rows.forEach((r) => console.log(r));
