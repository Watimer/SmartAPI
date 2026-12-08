import http from 'node:http'

const server = http.createServer(async (request, response) => {
  try {
  const url = new URL(request.url, 'http://127.0.0.1:18999')
  if (url.pathname === '/slow') await new Promise(resolve => setTimeout(resolve, 10000))
  if (url.pathname === '/redirect') { response.writeHead(302, { Location: '/health' }); response.end(); return }
  if (url.pathname === '/large') {
    response.writeHead(200, { 'Content-Type': 'text/plain', 'Content-Length': 8 * 1024 * 1024 })
    const chunk = Buffer.alloc(64 * 1024, 'a')
    for (let index = 0; index < 128; index++) {
      if (response.destroyed) break
      if (!response.write(chunk)) await new Promise(resolve => response.once('drain', resolve))
    }
    response.end(); return
  }
  const chunks = []
  let length = 0
  for await (const chunk of request) {
    length += chunk.length
    if (length > 2 * 1024 * 1024) { response.writeHead(413); response.end(); return }
    chunks.push(chunk)
  }
  response.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8', 'X-NanoAPI-Fixture': 'true' })
  response.end(JSON.stringify({ ok: true, service: 'NanoAPI local fixture', method: request.method, path: url.pathname, query: [...url.searchParams], headers: request.headers, body: Buffer.concat(chunks).toString() }, null, 2))
  } catch {
    response.destroy()
  }
})

server.listen(18999, '127.0.0.1', () => console.log('NanoAPI fixture: http://127.0.0.1:18999 — /health /echo /large /slow /redirect'))
