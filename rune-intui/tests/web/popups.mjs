// Ruwel's popups in a browser (#1121). Opens the page of ../../parity/examples/web_popups.rs, built into ../../../out/web_popups
// by ./web.sh --popups, in headless Chromium, and plays it with the browser's own mouse and keys. It fails unless each popup
// opens and closes as on the desktop.
//
// It needs Playwright and its Chromium; PLAYWRIGHT_MODULE and CHROMIUM_PATH work as in image_loader.mjs.
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(resolve(fileURLToPath(new URL('.', import.meta.url)), '../../..'), 'out/web_popups');
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const TIMEOUT_MS = 10_000;
const PAGE = { width: 420, height: 320 };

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

// Waits until `done` returns something.
async function until(what, done) {
    const end = Date.now() + TIMEOUT_MS;
    for (;;) {
        const value = done();
        if (value) return value;
        if (Date.now() > end) throw new Error(what());
        await new Promise((ok) => setTimeout(ok, 50));
    }
}

// A fresh page, and what its console says: the last line of each part.
async function open() {
    const page = await browser.newPage({ viewport: PAGE });
    const said = {};
    const errors = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    page.on('console', (m) => { const [name, ...rest] = m.text().split(' '); said[name] = rest.join(' '); });
    await page.goto(`http://127.0.0.1:${server.address().port}/`);
    const at = async (part) => {
        const [x, y, w, h] = await until(() => `no ${part}: ${errors.join('; ')}`, () => { const r = said[part]?.split(' ').map(Number); return r?.[2] > 0 && r; });
        return [x + w / 2, y + h / 2];
    };
    return {
        at,
        mouse: page.mouse,
        close: () => page.close(),
        click: async (part) => page.mouse.click(...(await at(part))),
        keys: async (...keys) => { for (const key of keys) await page.keyboard.press(key); },
        // Waits until the state has all of `parts`, such as `menu=true`.
        state: (...parts) => until(() => `not ${parts.join(' ')}, but ${said.STATE} ${errors.join('; ')}`, () => parts.every((p) => `${said.STATE} `.includes(`${p} `))),
    };
}

const CHECKS = {
    'a click outside closes a popup that takes no focus, and reaches the button there': async (p) => {
        await p.click('hint'); await p.at('hint_popup'); await p.click('behind'); await p.state('hint=false', 'picked=behind');
    },
    'a click picks from a list, and Escape or a click outside closes it': async (p) => {
        await p.click('city'); await p.click('city_popup_1'); await p.state('city=false/1');
        await p.click('city'); await p.state('city=true/1'); await p.keys('Escape'); await p.state('city=false/1');
        await p.click('city'); await p.state('city=true/1'); await p.click('behind'); await p.state('city=false/1', 'picked=behind');
    },
    'the keys move in an open list': async (p) => {
        await p.click('city'); await p.at('city_popup'); await p.keys('ArrowDown', 'Enter'); await p.state('city=false/1');
    },
    'a click picks from a menu, and Escape closes it': async (p) => {
        await p.click('menu'); await p.click('copy'); await p.state('menu=false', 'picked=copy');
        await p.click('menu'); await p.state('menu=true'); await p.keys('Escape'); await p.state('menu=false', 'picked=copy');
    },
    'a menu waits for the release of a click outside, also outside the page': async (p) => {
        await p.click('menu'); await p.at('copy');
        await p.mouse.move(...(await p.at('behind'))); await p.mouse.down();
        await new Promise((ok) => setTimeout(ok, 300)); await p.state('menu=true');
        await p.mouse.move(PAGE.width + 200, PAGE.height + 200); await p.mouse.up(); await p.state('menu=false');
    },
    'a menu waits for the release of the middle button too': async (p) => {
        await p.click('menu'); await p.at('copy');
        await p.mouse.move(...(await p.at('behind'))); await p.mouse.down({ button: 'middle' });
        await new Promise((ok) => setTimeout(ok, 300)); await p.state('menu=true');
        await p.mouse.up({ button: 'middle' }); await p.state('menu=false');
    },
    'a dialog keeps clicks from what is behind it, and a list opens over it': async (p) => {
        await p.click('open'); await p.at('ok'); await p.click('behind');
        await p.click('size'); await p.click('size_popup_2'); await p.state('dialog=true', 'size=false/2');
        await p.click('ok'); await p.state('dialog=true', 'picked=ok');
        await p.click('size'); await p.state('size=true/2'); await p.keys('Escape'); await p.state('dialog=true', 'size=false/2');
        await p.keys('Escape'); await p.state('dialog=false');
    },
    'letters search the list, and Escape ends the search': async (p) => {
        await p.click('list'); await p.keys('p', 'e'); await p.state('search=Some("pe")'); await p.at('input');
        await p.keys('Escape'); await p.state('search=None');
    },
};

let failed = false;
try {
    for (const [name, check] of Object.entries(CHECKS)) {
        const page = await open();
        try {
            await check(page);
            console.log(`RUWEL-POPUPS ok ${name}`);
        } catch (e) {
            console.log(`RUWEL-POPUPS fail ${name}: ${e.message}`);
            failed = true;
        }
        await page.close();
    }
} finally {
    await browser.close();
    server.close();
}
process.exit(failed ? 1 : 0);
