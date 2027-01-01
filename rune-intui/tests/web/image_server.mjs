// A scripted image server for the image loader's browser tests (#637). The tests serve the web
// build from one origin and this server from another, so every fetch is cross-origin, as an app's
// images usually are, and CORS applies.
//
//   const images = await startImageServer();
//   images.origin                 // http://127.0.0.1:<port>
//   images.url('/png', { c: 'ff0000', w: 8 })
//   images.requests()             // what reached the server, oldest first
//   images.reset()                // forgets the requests and the counters
//   await images.close()
//
// Paths:
//   /png        a PNG, w × h pixels (8 × 8 by default) of the colour c (RRGGBB, ff0000 by default).
//               serial=1 gives each request its own colour instead, from the request count, so a
//               test sees whether two requests shared a response. cookie=1 takes the colour from
//               the request's `colour` cookie, and cookie=NAME from the cookie NAME.
//   /status/N   an empty response with status N.
//   /login      sets the cookie `colour` to c, for 1 hour, SameSite=Lax.
//   /redirect   a 302 to the query's `to`.
//
// Query parameters that every path takes:
//   delay=MS    waits MS milliseconds before it answers. A request that the client aborts while it
//               waits is recorded with `aborted: true`, and gets no answer.
//   cors=0      no CORS headers, so the browser refuses the response.
//   cred=1      CORS that allows credentials: the request's own origin, and
//               `Access-Control-Allow-Credentials: true`.
//   vary=V      a `Vary: V` header.
//   cache=V     a `Cache-Control: V` header; without it, `no-store`.
//   expose=H    `Access-Control-Expose-Headers: H`, so the page can read header H.
//
// The requests are also at /__requests, as JSON with CORS, for a page that reads them itself.
import { createServer } from 'node:http';
import { deflateSync, crc32 } from 'node:zlib';

/** A PNG of `width` × `height` pixels of one RGB colour, 8-bit RGBA, not interlaced. */
export function png(width, height, [r, g, b]) {
    const chunk = (type, data) => {
        const out = Buffer.alloc(12 + data.length);
        out.writeUInt32BE(data.length, 0);
        out.write(type, 4, 'latin1');
        data.copy(out, 8);
        out.writeUInt32BE(crc32(out.subarray(4, 8 + data.length)), 8 + data.length);
        return out;
    };
    const header = Buffer.alloc(13);
    header.writeUInt32BE(width, 0);
    header.writeUInt32BE(height, 4);
    header.set([8, 6, 0, 0, 0], 8);
    const row = Buffer.alloc(1 + width * 4);
    for (let x = 0; x < width; x++) row.set([r, g, b, 255], 1 + x * 4);
    const pixels = Buffer.concat(Array.from({ length: height }, () => row));
    const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
    return Buffer.concat([signature, chunk('IHDR', header), chunk('IDAT', deflateSync(pixels)), chunk('IEND', Buffer.alloc(0))]);
}

/** `RRGGBB` as [r, g, b]. */
export function rgb(hex) {
    const n = parseInt(hex, 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** The colour of the `n`th request of a serial image: a different one for each of the first 4096. */
export function serialColour(n) {
    return [(n * 67) & 255, (n * 131) & 255, (n * 197 + 64) & 255];
}

function cookies(header) {
    return Object.fromEntries((header ?? '').split(';').map((c) => c.trim().split('=')).filter(([k]) => k));
}

/** The colour in a `Cookie` header's cookie `name`, black without one. */
export function cookieColour(header, name = 'colour') { return rgb(cookies(header)[name] ?? '000000'); }

export async function startImageServer() {
    let log = [];
    let serial = 0;
    const server = createServer((req, res) => {
        const url = new URL(req.url, 'http://x');
        const q = url.searchParams;
        if (req.method === 'OPTIONS') {
            const headers = {
                'access-control-allow-origin': req.headers.origin ?? '*',
                'access-control-allow-methods': 'GET',
                'access-control-allow-headers': req.headers['access-control-request-headers'] ?? '',
                'access-control-max-age': '0',
            };
            if (q.get('cred') === '1') headers['access-control-allow-credentials'] = 'true';
            return res.writeHead(q.get('cors') === '0' ? 403 : 204, headers).end();
        }
        if (url.pathname === '/__requests') {
            return res.writeHead(200, { 'content-type': 'application/json', 'access-control-allow-origin': '*', 'cache-control': 'no-store' }).end(JSON.stringify(log));
        }
        const entry = { method: req.method, path: url.pathname, query: Object.fromEntries(q), headers: req.headers, aborted: false };
        log.push(entry);
        const headers = { 'cache-control': q.get('cache') ?? 'no-store' };
        if (q.get('cors') !== '0') {
            if (q.get('cred') === '1') {
                headers['access-control-allow-origin'] = req.headers.origin ?? '*';
                headers['access-control-allow-credentials'] = 'true';
            } else {
                headers['access-control-allow-origin'] = '*';
            }
        }
        if (q.has('vary')) headers.vary = q.get('vary');
        if (q.has('expose')) headers['access-control-expose-headers'] = q.get('expose');
        const answer = () => {
            if (url.pathname === '/png') {
                const colour = q.get('serial') === '1' ? serialColour(serial++)
                    : q.has('cookie') ? cookieColour(req.headers.cookie, q.get('cookie') === '1' ? 'colour' : q.get('cookie'))
                    : rgb(q.get('c') ?? 'ff0000');
                const body = png(Number(q.get('w') ?? 8), Number(q.get('h') ?? 8), colour);
                return res.writeHead(200, { ...headers, 'content-type': 'image/png', 'content-length': body.length }).end(body);
            }
            const status = url.pathname.match(/^\/status\/(\d{3})$/);
            if (status) return res.writeHead(Number(status[1]), headers).end();
            if (url.pathname === '/login') {
                const cookie = `colour=${q.get('c') ?? 'ff0000'}; Path=/; Max-Age=3600; SameSite=Lax`;
                return res.writeHead(204, { ...headers, 'set-cookie': cookie }).end();
            }
            if (url.pathname === '/redirect') return res.writeHead(302, { ...headers, location: q.get('to') ?? '/' }).end();
            res.writeHead(404, headers).end();
        };
        const delay = Number(q.get('delay') ?? 0);
        if (!delay) return answer();
        const timer = setTimeout(answer, delay);
        // The client went away before the answer: an abort.
        res.on('close', () => {
            if (!res.writableEnded) {
                clearTimeout(timer);
                entry.aborted = true;
            }
        });
    });
    await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
    const origin = `http://127.0.0.1:${server.address().port}`;
    return {
        origin,
        url: (path, query = {}) => `${origin}${path}${Object.keys(query).length ? `?${new URLSearchParams(query)}` : ''}`,
        requests: () => log.slice(),
        reset: () => { log = []; serial = 0; },
        close: () => new Promise((ok) => { server.closeAllConnections(); server.close(ok); }),
    };
}
