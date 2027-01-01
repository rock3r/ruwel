// The image loader's browser checks (#637, part 1). Serves the web build in ../../out/web (make it
// with ./web.sh --features web-checks), opens `#image-loader-check` and `#image-loader-frames` in headless Chromium, and
// fails unless every check passes. It also starts the scripted image server of image_server.mjs on
// a second origin, and gives the page that origin as `?images=ORIGIN`, for the network checks.
// Then it checks what reached that server for each check's tag (see web_check.rs). It opens the
// showcase's Images page and checks that each `async_image` shows its image or its stand-in, and
// `#image-loader-draw` to check that an animation plays, or stays still, as asked. It prints the longest frame while a 4096 px PNG, APNG and SVG decode, measured with
// requestAnimationFrame.
//
// Needs Playwright and its Chromium, as Rune's scripts/web-smoke.mjs does. Point
// PLAYWRIGHT_MODULE at a playwright package if it is not installed here, and CHROMIUM_PATH at a
// Chrome or Chromium if Playwright's own is not downloaded:
//   PLAYWRIGHT_MODULE=/path/to/node_modules/playwright/index.mjs node rune-intui/tests/web/image_loader.mjs
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { cookieColour, png, startImageServer } from './image_server.mjs';

const ROOT = resolve(fileURLToPath(new URL('.', import.meta.url)), '../../../out/web');
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.ttf': 'font/ttf' };
// The issue's limit: a longer frame is a limitation the guide records.
const FRAME_LIMIT_MS = 50;

function serve() {
    const server = createServer(async (req, res) => {
        // An image with the colour of the page's own cookie, for the same-origin checks.
        if (req.url.startsWith('/cookie.png')) {
            return res.writeHead(200, { 'content-type': 'image/png', 'cache-control': 'no-store' }).end(png(8, 8, cookieColour(req.headers.cookie)));
        }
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
// With `runners` false, the page starts no task runners, so nothing in it may wait.
async function run(browser, origin, images, hash, last, timeoutMs, runners = true) {
    const page = await browser.newPage({ viewport: { width: 400, height: 300 } });
    // A cookie for the image server, which only a fetch with credentials sends. A cookie's host has no port, so the page's own server gets it too.
    await page.context().addCookies([{ name: 'colour', value: '00ff00', url: images.origin }]);
    // And one for the same server as `localhost`, another site, which a redirect leads to. It allows use from other sites.
    await page.context().addCookies([{ name: 'colour', value: '0000ff', url: 'https://localhost', secure: true, sameSite: 'None' }]);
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
    await page.goto(`${origin}/?images=${encodeURIComponent(images.origin)}${runners ? '' : '&runners=0'}#${hash}`);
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
    'cookie-include': (r) => r[0]?.headers.cookie?.includes('colour=00ff00') || `cookie: ${r[0]?.headers.cookie}`,
    'cookie-same-origin': (r) => (r.length === 1 && r[0].headers.cookie === undefined) || `cookie: ${r[0]?.headers.cookie}`,
    'cookie-header': (r) => (r.length === 1 && r[0].headers.cookie === undefined) || `cookie: ${r[0]?.headers.cookie}`,
    'cookie-wrapped': (r) => r.length === 0 || `${r.length} requests`,
    'cookie-redirected': (r) => r[0]?.headers.cookie === 'colour=0000ff' || `cookie: ${r[0]?.headers.cookie}`,
    'cookie-redirected-refused': (r) => r[0]?.headers.cookie === 'colour=0000ff' || `cookie: ${r[0]?.headers.cookie}`,
    'cookie-no-partition': (r) => r.length === 0 || `${r.length} requests`,
    'vary-any': (r) => r.length === 2 || `${r.length} requests, not 2: a hidden Vary was reused`,
    'vary-any-overlapping': (r) => r.length === 2 || `${r.length} requests, not 2: overlapping requests merged`,
    'vary-cookie': (r) => r.length === 2 || `${r.length} requests, not 2: a response that varies on the cookie was reused`,
    'session-partition': (r) => r.length === 2 || `${r.length} requests, not 2, for two partitions`,
    'session-authorization': (r) => r.length === 2 || `${r.length} requests, not 2, for two users`,
    'session-overlapping': (r) => r.length === 2 || `${r.length} requests, not 2, for two sessions`,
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

// The showcase's Images page (`#images`), in a 900 × 1500 window: a point in each image, and whether
// `async_image` must show an image there (a colour) or a grey stand-in (its error or fallback).
const IMAGES_PAGE = [
    ...[0, 1, 2, 3, 4, 5, 6, 7].map((i) => ({ name: `grid ${i}`, at: [253 + 104 * (i % 4), 192 + 104 * Math.floor(i / 4)], image: true })),
    { name: 'slow', at: [253, 560], image: true },
    { name: 'fails once', at: [389, 560], image: false },
    { name: 'no data', at: [525, 560], image: false },
    { name: 'fades in', at: [253, 820], image: true },
    { name: 'panorama sky', at: [445, 994], image: true },
    { name: 'panorama hills', at: [445, 1034], image: true },
];

// The colours of `points` in a screenshot of `page`, as [r, g, b].
async function coloursAt(page, points) {
    const shot = (await page.screenshot()).toString('base64');
    return page.evaluate(async ([shot, points]) => {
        const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${shot}`)).blob());
        const context = new OffscreenCanvas(bitmap.width, bitmap.height).getContext('2d');
        context.drawImage(bitmap, 0, 0);
        return points.map(([x, y]) => [...context.getImageData(x, y, 1, 1).data].slice(0, 3));
    }, [shot, points]);
}

// `#image-loader-draw` (see `draw_requests` in web_check.rs): a point in each image, and every colour
// it must show over 3 seconds. An animated image changes colour every 0.4 s.
const DRAWN = [
    { name: 'animation off', at: [40, 40], colours: ['red'] },
    { name: 'animation on', at: [120, 40], colours: ['blue', 'red'] },
    { name: 'oversized animation', at: [200, 40], colours: ['red'] },
    { name: '6000 px, left half', at: [260, 40], colours: ['green'] },
    { name: '6000 px, right half', at: [300, 40], colours: ['red'] },
];

// The two places of one slot on that page whose session changes. Each must show the first user's red, then
// neither colour while the server holds the second user's image back, then only blue.
const SESSION = [{ name: 'session, first place', at: [360, 40] }, { name: 'session, second place', at: [440, 40] }];

function sessionVerdict({ name }, shown) {
    const steps = shown.map((c) => (c === 'red' || c === 'blue' ? c : 'neither')).filter((c, i, all) => c !== all[i - 1]);
    return steps.join(', ') === 'red, neither, blue' ? `RUWEL-DRAW ok ${name}` : `RUWEL-DRAW fail ${name}: showed ${steps.join(', ')}`;
}

function colourName(rgb) {
    const [high, ...rest] = rgb.map((v, i) => [v, ['red', 'green', 'blue'][i]]).sort((a, b) => b[0] - a[0]);
    return high[0] > 200 && rest.every(([v]) => v < 60) ? high[1] : `rgb(${rgb})`;
}

// Opens the draw page, waits up to 20 s for every image, then watches them for 3 s.
async function drawPage(browser, origin, images) {
    const page = await browser.newPage({ viewport: { width: 500, height: 300 } });
    const errors = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    await page.goto(`${origin}/?images=${encodeURIComponent(images.origin)}#image-loader-draw`);
    const look = async () => (await coloursAt(page, [...DRAWN, ...SESSION].map((d) => d.at))).map(colourName);
    const loadEnd = Date.now() + 20_000;
    let names = await look();
    while (names.some((n) => n.startsWith('rgb')) && Date.now() < loadEnd) {
        await page.waitForTimeout(100);
        names = await look();
    }
    const seen = names.map((n) => [n]);
    const end = Date.now() + 3000;
    while (Date.now() < end) {
        await page.waitForTimeout(50);
        (await look()).forEach((n, i) => seen[i].push(n));
    }
    await page.close();
    return [
        ...DRAWN.map(({ name, colours }, i) => {
            const got = [...new Set(seen[i])].sort().join(', ');
            return got === colours.join(', ') ? `RUWEL-DRAW ok ${name}` : `RUWEL-DRAW fail ${name}: showed ${got}, not ${colours.join(', ')}`;
        }),
        ...SESSION.map((place, i) => sessionVerdict(place, seen[DRAWN.length + i])),
        ...errors.map((e) => `RUWEL-DRAW fail page error: ${e}`),
    ];
}

// Opens the Images page and resolves with one line for each point, once all are right or after 20 s.
async function imagesPage(browser, origin) {
    const page = await browser.newPage({ viewport: { width: 900, height: 1500 } });
    const errors = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    await page.goto(`${origin}/#images`);
    const end = Date.now() + 20_000;
    let lines;
    do {
        await page.waitForTimeout(250);
        const colours = await coloursAt(page, IMAGES_PAGE.map((p) => p.at));
        lines = IMAGES_PAGE.map(({ name, image }, i) => {
            const coloured = Math.max(...colours[i]) - Math.min(...colours[i]) > 40;
            return coloured === image ? `RUWEL-PAGE ok ${name}` : `RUWEL-PAGE fail ${name}: rgb(${colours[i]}), not ${image ? 'an image' : 'a stand-in'}`;
        });
    } while (lines.some((l) => l.includes(' fail ')) && Date.now() < end);
    await page.close();
    return [...lines, ...errors.map((e) => `RUWEL-PAGE fail page error: ${e}`)];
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
    // A link can name any server as `images`. The page uses only one on this computer's 127.0.0.1, so no link makes it
    // send cookies to a server of somebody else's.
    images.reset();
    await run(browser, origin, { origin: images.origin.replace('127.0.0.1', 'localhost') }, 'image-loader-check', 'RUWEL-CHECK done', 60_000);
    const other = images.requests().length;
    console.log(other === 0 ? 'RUWEL-SERVER ok another server' : `RUWEL-SERVER fail another server: ${other} requests`);
    if (other !== 0) failed = true;
    // A transformed image also loads in a page where nothing may wait. The network needs the task runners, so its checks fail there.
    const waitless = await run(browser, origin, images, 'image-loader-check', 'RUWEL-CHECK done', 60_000, false);
    const transformed = waitless.lines.filter((l) => l.includes(' transformed_'));
    for (const line of transformed) console.log(`${line} (without runners)`);
    if (transformed.length !== 5 || transformed.some((l) => !l.startsWith('RUWEL-CHECK ok'))) failed = true;
    if (!waitless.lines.some((l) => l.startsWith('RUWEL-CHECK fail network_png'))) {
        console.log('RUWEL-CHECK fail without runners: the network works, so the page has runners');
        failed = true;
    }
    for (const line of await imagesPage(browser, origin)) {
        console.log(line);
        if (line.includes(' fail ')) failed = true;
    }
    for (const line of await drawPage(browser, origin, images)) {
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
