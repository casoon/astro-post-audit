import { after, before, describe, it } from "node:test";
import assert from "node:assert/strict";
import { createServer, get } from "node:http";
import type { Server } from "node:http";
import type { AddressInfo } from "node:net";
import { createRequire } from "node:module";

const { download } = createRequire(import.meta.url)("../bin/install.cjs") as {
  download(url: string, options: { get: typeof get; timeoutMs?: number }): Promise<Buffer>;
};

describe("binary download", () => {
  let server: Server;
  let base: string;

  before(async () => {
    server = createServer((req, res) => {
      if (req.url === "/ok") res.end("binary");
      else if (req.url === "/redirect") res.writeHead(302, { location: "/ok" }).end();
      else if (req.url === "/loop") res.writeHead(302, { location: "/loop" }).end();
      else if (req.url === "/missing") res.writeHead(404).end();
      else {
        // Both announce more than they send; /cut then drops the connection.
        res.writeHead(200, { "content-length": "100" });
        res.write("part");
        if (req.url === "/cut") setTimeout(() => res.destroy(), 20);
      }
    });
    await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
    base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  });

  after(() => {
    server.closeAllConnections();
    server.close();
  });

  it("follows redirects", async () => {
    assert.equal((await download(`${base}/redirect`, { get })).toString(), "binary");
    await assert.rejects(download(`${base}/loop`, { get }), /Too many redirects/);
  });

  it("reports HTTP errors, cut-off and stalled downloads", async () => {
    await assert.rejects(download(`${base}/missing`, { get }), /HTTP 404/);
    await assert.rejects(download(`${base}/cut`, { get }), /Connection lost/);
    await assert.rejects(download(`${base}/stall`, { get, timeoutMs: 200 }), /No data for 0\.2 s/);
  });
});
