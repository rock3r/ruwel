// Parity fixtures in a browser (#1079). Opens each fixture of the web build in ../../out/web_fixtures (make it with
// ./web.sh --fixtures) in headless Chromium, plays its scenarios with the browser's mouse, and fails unless every frame
// has exactly the pixels that Ruwel draws on the desktop. ./run_parity.sh compares those with Jewel's.
//
// It draws the desktop's frames itself, so it needs cargo and a GPU. It also needs Playwright and its Chromium;
// PLAYWRIGHT_MODULE and CHROMIUM_PATH work as in image_loader.mjs.
import { execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO = resolve(fileURLToPath(new URL('.', import.meta.url)), '../../..');
const ROOT = join(REPO, 'out/web_fixtures');
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const SCALE = 2;
const TIMEOUT_MS = 20_000;
// The fixtures of ../../parity/examples/web_fixtures.rs.
const FIXTURES = ['async_image', 'async_image_scale'];

const work = await mkdtemp(join(tmpdir(), 'ruwel-web-fixtures-'));

// Ruwel's frame on the desktop, as run_parity.sh draws it.
async function desktopFrame(fixture, name, args) {
    const file = join(work, `${fixture}-${name}.png`);
    execFileSync('cargo', ['run', '-q', '-p', 'ruwel-parity', '--bin', 'rune-intui', '--', '--fixture', fixture, '--snap', file, ...args, '--scale', String(SCALE), '--theme', 'light'],
        { cwd: join(REPO, 'rune-intui'), stdio: 'pipe', maxBuffer: 1 << 28 });
    return readFile(file);
}

// The fixture's first frame, and the frame of each `snap` of its scenarios, with the steps before it.
async function frames(fixture) {
    const all = [{ name: 'normal', steps: [], png: await desktopFrame(fixture, 'normal', ['--scene', 'normal']) }];
    const dir = join(REPO, 'scenarios', fixture);
    for (const file of (await readdir(dir)).filter((f) => f.endsWith('.json')).sort()) {
        const script = join(work, `${fixture}-${file}`);
        execFileSync('python3', [join(REPO, 'scenarios/to_rune_script.py'), join(dir, file), script], { stdio: 'ignore' });
        const { steps } = JSON.parse(await readFile(join(dir, file), 'utf8'));
        for (const [i, { snap }] of steps.entries()) {
            if (snap) all.push({ name: snap, steps: steps.slice(0, i + 1), png: await desktopFrame(fixture, snap, ['--script', script, '--at', `mark:${snap}`]) });
        }
    }
    return all;
}

async function play(page, { op, at }) {
    if (op !== 'move') throw new Error(`this script cannot play a "${op}" step yet`);
    await page.mouse.move(...at);
}

// How many pixels differ between two PNGs, and by how much at most, or why they cannot be compared.
function difference(page, a, b) {
    return page.evaluate(async (pngs) => {
        const [a, b] = await Promise.all(pngs.map(async (png) => {
            const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
            const context = new OffscreenCanvas(bitmap.width, bitmap.height).getContext('2d');
            context.drawImage(bitmap, 0, 0);
            return context.getImageData(0, 0, bitmap.width, bitmap.height);
        }));
        if (a.width !== b.width || a.height !== b.height) return `${b.width} × ${b.height} px, not ${a.width} × ${a.height}`;
        let [pixels, most] = [0, 0];
        for (let i = 0; i < a.data.length; i += 4) {
            const delta = Math.max(...[0, 1, 2, 3].map((c) => Math.abs(a.data[i + c] - b.data[i + c])));
            if (delta) pixels++;
            most = Math.max(most, delta);
        }
        return pixels ? `${pixels} pixels differ, by up to ${most}` : '';
    }, [a.toString('base64'), b.toString('base64')]);
}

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
const report = (problem, what) => {
    console.log(`RUWEL-FIXTURE ${problem ? 'fail' : 'ok'} ${what}${problem ? `: ${problem}` : ''}`);
    if (problem) failed = true;
};
try {
    for (const fixture of FIXTURES) {
        for (const { name, steps, png } of await frames(fixture)) {
            // A PNG's width and height are at bytes 16 and 20.
            const viewport = { width: png.readUInt32BE(16) / SCALE, height: png.readUInt32BE(20) / SCALE };
            const page = await browser.newPage({ viewport, deviceScaleFactor: SCALE });
            const errors = [];
            page.on('pageerror', (e) => errors.push(String(e)));
            await page.goto(`http://127.0.0.1:${server.address().port}/#${fixture}`);
            // Rune draws on the CPU until the GPU is ready, and keeps to it where there is none. Only the GPU is compared.
            const gpu = () => page.evaluate(() => !!document.querySelector('canvas').getContext('webgpu'));
            await page.waitForSelector('canvas');
            for (const step of steps) await play(page, step);
            const end = Date.now() + TIMEOUT_MS;
            let problem;
            let shot;
            do {
                await page.waitForTimeout(250);
                shot = await page.screenshot();
                problem = errors.join('; ') || await difference(page, png, shot) || (await gpu() ? '' : 'the page does not draw with WebGPU');
            } while (problem && !errors.length && Date.now() < end);
            report(problem, `${fixture} ${name}`);
            if (problem) {
                const file = join(REPO, `out/web_fixtures_${fixture}_${name}.png`);
                await writeFile(file, shot);
                console.log(`  the browser's frame: ${file}`);
            }
            await page.close();
        }
    }
} finally {
    await browser.close();
    server.close();
    await rm(work, { recursive: true });
}
process.exit(failed ? 1 : 0);
