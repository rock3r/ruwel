// Paused video clips in a browser (#781). Serves the web build in ../../out/web (make it with
// ./web.sh), opens it in headless Chromium, and fails unless every paused clip shows its first frame
// and no page breaks: two clips on `#media-check` (see media_web_check.rs), the second loaded a second
// after the first, and the clip of the showcase's Media page (`#media`).
//
// Needs Playwright and its Chromium; PLAYWRIGHT_MODULE and CHROMIUM_PATH work as in image_loader.mjs.
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('.', import.meta.url)), '../../../out/web');
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.ttf': 'font/ttf' };
// A point in each clip, which must turn red: the first of the four colours in the sample clip.
const PAGES = [
    { hash: 'media-check', viewport: { width: 400, height: 300 }, points: { 'first clip': [80, 60], 'second clip': [240, 60] } },
    { hash: 'media', viewport: { width: 960, height: 820 }, points: { 'Media page': [345, 420] } },
];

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
await new Promise((ok) => server.listen(0, '127.0.0.1', ok));

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ headless: true, executablePath: process.env.CHROMIUM_PATH, args: ['--enable-unsafe-webgpu', ...(process.platform === 'darwin' ? ['--use-angle=metal'] : [])] });
let failed = false;
const report = (ok, text) => {
    console.log(`RUWEL-MEDIA ${ok ? 'ok' : 'fail'} ${text}`);
    if (!ok) failed = true;
};
try {
    for (const { hash, viewport, points } of PAGES) {
        const page = await browser.newPage({ viewport });
        const errors = [];
        page.on('pageerror', (e) => errors.push(String(e)));
        await page.goto(`http://127.0.0.1:${server.address().port}/#${hash}`);
        const end = Date.now() + 15_000;
        let colours;
        do {
            await page.waitForTimeout(250);
            const shot = (await page.screenshot()).toString('base64');
            colours = await page.evaluate(async ([shot, points]) => {
                const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${shot}`)).blob());
                const context = new OffscreenCanvas(bitmap.width, bitmap.height).getContext('2d');
                context.drawImage(bitmap, 0, 0);
                return points.map(([x, y]) => [...context.getImageData(x, y, 1, 1).data].slice(0, 3));
            }, [shot, Object.values(points)]);
        } while (!errors.length && !colours.every(red) && Date.now() < end);
        Object.keys(points).forEach((name, i) => report(red(colours[i]), `${name}: rgb(${colours[i]})`));
        report(!errors.length, `#${hash}: ${errors.length ? errors.join('; ') : 'no page errors'}`);
        await page.close();
    }
} finally {
    await browser.close();
    server.close();
}
process.exit(failed ? 1 : 0);

function red([r, g, b]) { return r > 200 && g < 60 && b < 60; }
