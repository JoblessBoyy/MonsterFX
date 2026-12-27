import http from 'node:http'
/** A small OpenAI-compatible server that behaves like FreeLLMAPI. */
export const KEY = 'sk-mock-123'
export const mock = (port) => new Promise((done) => { const s =
http.createServer((q, r) => { let b = ''; q.on('data', (d) => (b += d)); q.on('end', () => {
  const J = (o, h = {}) => { r.writeHead(200, { 'content-type': 'application/json', ...h }); r.end(JSON.stringify(o)) }
  if (q.headers.authorization !== 'Bearer ' + KEY) { r.writeHead(401); return r.end('{"error":{"message":"bad key"}}') }
  if (q.url.endsWith('/models')) return J({ data: [{ id: 'auto' }, { id: 'auto:fast' }, { id: 'llama-3.3-70b' }] })
  const a = JSON.parse(b), last = a.messages.at(-1), text = typeof last.content === 'string' ? last.content : JSON.stringify(last.content)
  const H = { 'x-routed-via': 'groq/llama-3.3-70b' }
  let content = 'ready', tc = null
  if (/set_level/.test(b) && last.role === 'user') { content = null; tc = [{ index: 0, id: 'c1', type: 'function', function: { name: 'set_level', arguments: '{"level":7}' } }] }
  else if (/"ok"/.test(text)) content = '{"ok": true, "n": 3}'
  else if (/colour is this/.test(text)) content = 'Red'
  else if (/Count from/.test(text)) content = 'one two three four five six seven eight nine ten'
  else if (last.role === 'user' && a.tools?.some((t) => t.function.name === 'add_text')) { content = 'I will add a title.'; tc = [{ index: 0, id: 'c2', type: 'function', function: { name: 'add_text', arguments: JSON.stringify({ text: 'أهلا وسهلا', start: 5, duration: 3 }) } }] }
  else if (last.role === 'tool') content = 'I added an Arabic title at 5 seconds for you to review.'
  const base = { id: 'x', model: 'llama-3.3-70b', object: 'chat.completion' }
  if (!a.stream) return J({ ...base, choices: [{ index: 0, message: { role: 'assistant', content, tool_calls: tc?.map(({ index, ...t }) => t) }, finish_reason: tc ? 'tool_calls' : 'stop' }] }, H)
  r.writeHead(200, { 'content-type': 'text/event-stream', ...H })
  const send = (d, f = null) => r.write('data: ' + JSON.stringify({ ...base, choices: [{ index: 0, delta: d, finish_reason: f }] }) + '\n\n')
  for (const w of (content ?? '').split(/(?<= )/)) if (w) send({ content: w })
  if (tc) send({ tool_calls: tc })
  send({}, tc ? 'tool_calls' : 'stop'); r.end('data: [DONE]\n\n')
}) }).listen(port, '127.0.0.1', () => done(s)) })
