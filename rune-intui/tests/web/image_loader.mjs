// The image loader's browser checks (#637, part 1). Serves the web build in ../../out/web (make it
// with ./web.sh), opens `#image-loader-check` and `#image-loader-frames` in headless Chromium, and
// fails unless every check passes. It also starts the scripted image server of image_server.mjs on
// a second origin, and gives the page that origin as `?images=ORIGIN`, for the network checks.
// Then it checks what reached that server for each check's tag (see web_check.rs). It prints the longest frame while a 4096 px PNG, APNG and SVG
// decode, measured with requestAnimationFrame.
//
// Needs Playwright and its Chromium, as Rune's scripts/web-smoke.mjs does. Point
// PLAYWRIGHT_MODULE at a playwright package if it is not installed here, and CHROMIUM_PATH at a
// Chrome or Chromium if Playwright's own is not downloaded:
//   PLAYWRIGHT_MODULE=/path/to/node_modules/playwright/index.mjs node rune-intui/tests/web/image_loader.mjs
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { startImageServer } from './image_server.mjs';

const ROOT = resolve(fileURLToPath(new URL('.', import.meta.url)), '../../../out/web');
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.ttf': 'font/ttf' };
// The issue's limit: a longer frame is a limitation the guide records.
const FRAME_LIMIT_MS = 50;

function serve() {
    const server = createServer(async (req, res) => {
        const path = join(ROOT, decodeURIComponent(new URL(req.url, 'http://x').pathname));
        if (!path.startsWith(ROOT)) return res.writeHead(403).end();
        const file = path.endsWith('/') ? join(path, 'index.html') : path;
        try {
            const body = await readFile(file);
            res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' }).end(body);
        } catch {
            res.writeHead(404).end();
        }
    });
    return new Promise((ok) => server.listen(0, '127.0.0.1', () => ok(server)));
}

// Opens `hash` and resolves with the page's RUWEL lines once `last` arrives.
async function run(browser, origin, images, hash, last, timeoutMs) {
    const page = await browser.newPage({ viewport: { width: 400, height: 300 } });
    // A cookie for the image server, which a fetch with credentials would send.
    await page.context().addCookies([{ name: 'colour', value: '00ff00', url: images.origin }]);
    // Every frame's start time, from the first script on.
    await page.addInitScript(() => {
        window.__frames = [];
        const tick = (t) => { window.__frames.push(t); requestAnimationFrame(tick); };
        requestAnimationFrame(tick);
    });
    const lines = [];
    const errors = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    const done = new Promise((ok, fail) => {
        const timer = setTimeout(() => fail(new Error(`${hash}: no "${last}" in ${timeoutMs} ms; got ${JSON.stringify(lines)}`)), timeoutMs);
        page.on('console', (m) => {
            const text = m.text();
            if (!text.startsWith('RUWEL-')) return;
            lines.push(text);
            if (text === last) {
                clearTimeout(timer);
                ok();
            }
        });
    });
    await page.goto(`${origin}/?images=${encodeURIComponent(images.origin)}#${hash}`);
    await done;
    const frames = await page.evaluate(() => window.__frames);
    await page.close();
    if (errors.length) throw new Error(`${hash}: page errors: ${errors.join('; ')}`);
    return { lines, frames };
}

// What must have reached the image server for each tag of the network checks.
const SERVER_CHECKS = {
    png: (r) => r.length === 1 || `${r.length} requests`,
    headers: (r) => r[0]?.headers['x-ruwel'] === '1' || `x-ruwel: ${r[0]?.headers['x-ruwel']}`,
    cookie: (r) => (r.length === 1 && r[0].headers.cookie === undefined) || `cookie: ${r[0]?.headers.cookie}`,
    forbidden: (r) => r.length === 0 || `${r.length} requests`,
    shared: (r) => r.length === 1 || `${r.length} requests, not 1: the browser's cache did not answer the second`,
    partitioned: (r) => r.length === 2 || `${r.length} requests, not 2: the browser's cache answered a request with a partition`,
    early: (r) => r.length === 0 || `${r.length} requests`,
    'vary-target': (r) => r.length === 2 || `${r.length} requests, not 2: the memory cache reused a response behind a redirect that varies`,
    redirect: (r) => r[0]?.headers.authorization === 'Bearer secret' || `authorization: ${r[0]?.headers.authorization}`,
    redirected: (r) => (r.length === 1 && r[0].headers.authorization === undefined) || `${r.length} requests, authorization: ${r[0]?.headers.authorization}`,
    abort: (r) => (r.length === 1 && r[0].aborted) || `${r.length} requests, aborted: ${r[0]?.aborted}`,
    'widths-16': (r) => (r.length === 1 && r[0].headers['x-ruwel'] === '1') || `${r.length} requests, x-ruwel: ${r[0]?.headers['x-ruwel']}`,
    'widths-8': (r) => r.length === 0 || `${r.length} requests to a source too narrow`,
    'widths-32': (r) => r.length === 0 || `${r.length} requests to a source wider than needed`,
    'widths-big': (r) => r.length === 1 || `${r.length} requests`,
    'widths-small': (r) => r.length === 0 || `${r.length} requests to a narrower source with no width`,
    'widths-abort': (r) => (r.length === 1 && r[0].aborted) || `${r.length} requests, aborted: ${r[0]?.aborted}`,
};

function serverVerdicts(requests) {
    const lines = [];
    for (const [tag, check] of Object.entries(SERVER_CHECKS)) {
        const verdict = check(requests.filter((r) => r.query.tag === tag && r.method === 'GET'));
        lines.push(verdict === true ? `RUWEL-SERVER ok ${tag}` : `RUWEL-SERVER fail ${tag}: ${verdict}`);
    }
    return lines;
}

// The longest gap between two frames that overlaps the decode from `start` to `end`.
function longestFrame(frames, start, end) {
    let longest = 0;
    for (let i = 1; i < frames.length; i++) {
        if (frames[i] >= start && frames[i - 1] <= end) longest = Math.max(longest, frames[i] - frames[i - 1]);
    }
    return longest;
}

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const server = await serve();
const origin = `http://127.0.0.1:${server.address().port}`;
const images = await startImageServer();
const browser = await chromium.launch({ headless: true, executablePath: process.env.CHROMIUM_PATH, args: ['--enable-unsafe-webgpu', ...(process.platform === 'darwin' ? ['--use-angle=metal'] : [])] });
let failed = false;
try {
    const checks = await run(browser, origin, images, 'image-loader-check', 'RUWEL-CHECK done', 60_000);
    for (const line of checks.lines) {
        console.log(line);
        if (line.startsWith('RUWEL-CHECK fail')) failed = true;
    }
    // The aborted request's server side ends when the browser closes the connection.
    await new Promise((ok) => setTimeout(ok, 200));
    for (const line of serverVerdicts(images.requests())) {
        console.log(line);
        if (line.includes(' fail ')) failed = true;
    }
    const timed = await run(browser, origin, images, 'image-loader-frames', 'RUWEL-FRAMES done', 120_000);
    const starts = new Map();
    for (const line of timed.lines.filter((l) => l.startsWith('RUWEL-FRAMES '))) {
        if (line.startsWith('RUWEL-FRAMES fail')) {
            console.log(line);
            failed = true;
            continue;
        }
        const [, what, kind, t, ms, size] = line.split(' ');
        if (what === 'start') starts.set(kind, Number(t));
        if (what !== 'end') continue;
        const longest = longestFrame(timed.frames, starts.get(kind), Number(t));
        console.log(`RUWEL-FRAMES ${kind}: ${size} decoded in ${Number(ms).toFixed(0)} ms, longest frame ${longest.toFixed(1)} ms${longest > FRAME_LIMIT_MS ? ` (over ${FRAME_LIMIT_MS} ms)` : ''}`);
    }
    const quiet = timed.frames.slice(5, 30);
    const typical = quiet.slice(1).map((t, i) => t - quiet[i]).sort((a, b) => a - b)[Math.floor((quiet.length - 1) / 2)];
    console.log(`RUWEL-FRAMES typical frame before the decodes: ${typical?.toFixed(1)} ms`);
} finally {
    await browser.close();
    server.close();
    await images.close();
}
process.exit(failed ? 1 : 0);
