// Tests of the browser tests' image server: node --test rune-intui/tests/web/
import { test, before, after, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import { inflateSync, crc32 } from 'node:zlib';
import { startImageServer, serialColour } from './image_server.mjs';

let images;
before(async () => { images = await startImageServer(); });
after(() => images.close());
beforeEach(() => images.reset());

/** The size and the first pixel of a PNG, checking its signature and every chunk's CRC. */
function decode(bytes) {
    assert.deepEqual([...bytes.subarray(0, 8)], [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
    let at = 8;
    let width, height, data = [];
    while (at < bytes.length) {
        const length = bytes.readUInt32BE(at);
        const type = bytes.toString('latin1', at + 4, at + 8);
        const body = bytes.subarray(at + 8, at + 8 + length);
        assert.equal(bytes.readUInt32BE(at + 8 + length), crc32(bytes.subarray(at + 4, at + 8 + length)), `${type} CRC`);
        if (type === 'IHDR') [width, height] = [body.readUInt32BE(0), body.readUInt32BE(4)];
        if (type === 'IDAT') data.push(body);
        at += 12 + length;
    }
    const pixels = inflateSync(Buffer.concat(data));
    assert.equal(pixels.length, height * (1 + width * 4));
    return { width, height, first: [...pixels.subarray(1, 5)] };
}

async function get(path, query, init) {
    const response = await fetch(images.url(path, query), init);
    return { response, bytes: Buffer.from(await response.arrayBuffer()) };
}

test('a PNG of the size and colour asked for', async () => {
    const { response, bytes } = await get('/png', { c: '3366cc', w: 12, h: 5 });
    assert.equal(response.status, 200);
    assert.equal(response.headers.get('content-type'), 'image/png');
    assert.deepEqual(decode(bytes), { width: 12, height: 5, first: [0x33, 0x66, 0xcc, 255] });
    assert.deepEqual(decode((await get('/png')).bytes), { width: 8, height: 8, first: [255, 0, 0, 255] });
});

test('a serial image has its own colour for each request', async () => {
    const colours = [];
    for (let i = 0; i < 3; i++) colours.push(decode((await get('/png', { serial: 1 })).bytes).first);
    assert.deepEqual(colours, [0, 1, 2].map((n) => [...serialColour(n), 255]));
    assert.equal(new Set(colours.map(String)).size, 3);
});

test('the login cookie gives the cookie image its colour', async () => {
    const login = await get('/login', { c: '00ff00' });
    assert.equal(login.response.status, 204);
    assert.match(login.response.headers.get('set-cookie'), /^colour=00ff00; Path=\/; Max-Age=3600; SameSite=Lax$/);
    const { bytes } = await get('/png', { cookie: 1 }, { headers: { cookie: 'colour=00ff00' } });
    assert.deepEqual(decode(bytes).first, [0, 255, 0, 255]);
    assert.deepEqual(decode((await get('/png', { cookie: 1 })).bytes).first, [0, 0, 0, 255], 'no cookie is black');
});

test('a status, a redirect, and an unknown path', async () => {
    assert.equal((await get('/status/404')).response.status, 404);
    assert.equal((await get('/status/500')).response.status, 500);
    const moved = await fetch(images.url('/redirect', { to: '/png?c=0000ff' }), { redirect: 'manual' });
    assert.equal(moved.status, 302);
    assert.equal(moved.headers.get('location'), '/png?c=0000ff');
    assert.deepEqual(decode((await get('/redirect', { to: '/png?c=0000ff' })).bytes).first, [0, 0, 255, 255]);
    assert.equal((await get('/nothing')).response.status, 404);
});

test('CORS: open by default, none with cors=0, and with credentials for the origin', async () => {
    assert.equal((await get('/png')).response.headers.get('access-control-allow-origin'), '*');
    const closed = (await get('/png', { cors: 0 })).response.headers;
    assert.equal(closed.get('access-control-allow-origin'), null);
    const cred = (await get('/png', { cred: 1 }, { headers: { origin: 'http://127.0.0.1:1' } })).response.headers;
    assert.equal(cred.get('access-control-allow-origin'), 'http://127.0.0.1:1');
    assert.equal(cred.get('access-control-allow-credentials'), 'true');
    const preflight = await fetch(images.url('/png', { cred: 1 }), { method: 'OPTIONS', headers: { origin: 'http://127.0.0.1:1', 'access-control-request-headers': 'authorization' } });
    assert.equal(preflight.status, 204);
    assert.equal(preflight.headers.get('access-control-allow-headers'), 'authorization');
    assert.equal(preflight.headers.get('access-control-allow-credentials'), 'true');
    assert.equal((await fetch(images.url('/png', { cors: 0 }), { method: 'OPTIONS' })).status, 403);
    assert.equal(images.requests().length, 3, 'the two preflights are not requests');
});

test('Vary, Cache-Control and exposed headers', async () => {
    const headers = (await get('/png', { vary: 'Cookie', cache: 'max-age=60', expose: 'Vary' })).response.headers;
    assert.equal(headers.get('vary'), 'Cookie');
    assert.equal(headers.get('cache-control'), 'max-age=60');
    assert.equal(headers.get('access-control-expose-headers'), 'Vary');
    const plain = (await get('/png')).response.headers;
    assert.equal(plain.get('cache-control'), 'no-store');
    assert.equal(plain.get('vary'), null);
});

test('the requests, with their headers, and an abort while the answer waits', async () => {
    await get('/png', { c: '010203' }, { headers: { authorization: 'Bearer a' } });
    const abort = new AbortController();
    const slow = fetch(images.url('/png', { delay: 2000 }), { signal: abort.signal });
    await new Promise((ok) => setTimeout(ok, 100));
    abort.abort();
    await assert.rejects(slow, { name: 'AbortError' });
    await new Promise((ok) => setTimeout(ok, 100));
    const [first, second] = images.requests();
    assert.deepEqual([first.path, first.query, first.headers.authorization, first.aborted], ['/png', { c: '010203' }, 'Bearer a', false]);
    assert.deepEqual([second.query, second.aborted], [{ delay: '2000' }, true]);
    const shared = await (await fetch(`${images.origin}/__requests`)).json();
    assert.equal(shared.length, 2);
    const done = await get('/png', { delay: 50 });
    assert.equal(done.response.status, 200);
    assert.equal(images.requests().at(-1).aborted, false);
});
