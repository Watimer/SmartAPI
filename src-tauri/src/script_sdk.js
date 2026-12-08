(() => {
  const input = JSON.parse(__input);
  const stringify = JSON.stringify.bind(JSON);
  const variables = Object.assign(Object.create(null), input.variables);
  const logs = [], assertions = [];
  const response = input.response;
  const text = () => {
    if (!response) throw new Error('前置脚本没有响应');
    if (response.truncated || response.binary) throw new Error('响应正文超过 256 KiB 或为二进制，禁止作为完整文本读取');
    return response.preview;
  };
  const log = (...values) => {
    if (logs.length >= 100) throw new Error('日志超过 100 条');
    logs.push(values.map(value => typeof value === 'string' ? value : stringify(value)).join(' ').slice(0, 2000));
  };
  const api = Object.freeze({
    request: input.request,
    variables: Object.freeze({
      get: key => variables[String(key)],
      set: (key, value) => { variables[String(key)] = String(value); },
      unset: key => { delete variables[String(key)]; },
    }),
    response: response ? Object.freeze({
      status: response.status, elapsed: response.elapsed, size: response.size,
      headers: response.headers, text, json: () => JSON.parse(text()),
      header: name => response.headers.find(entry => entry[0].toLowerCase() === String(name).toLowerCase())?.[1],
    }) : undefined,
    log,
    assert: (condition, message = '断言失败') => { if (!condition) throw new Error(String(message)); },
    test: (name, callback) => {
      if (assertions.length >= 100) throw new Error('断言超过 100 条');
      let passed = true;
      try {
        const result = callback();
        if (result === false || (result && typeof result.then === 'function')) passed = false;
      } catch { passed = false; }
      assertions.push({ name: String(name).slice(0, 200), passed });
    },
  });
  Object.defineProperty(globalThis, 'api', { value: api });
  Object.defineProperty(globalThis, 'console', { value: Object.freeze({ log, info: log, warn: log, error: log }) });
  Object.defineProperty(globalThis, '__result', { value: () => stringify({ request: input.request, variables, logs, assertions }) });
  delete globalThis.__input;
})();
