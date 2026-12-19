(() => {
  const input = JSON.parse(__input);
  const stringify = JSON.stringify.bind(JSON);
  const variables = Object.assign(Object.create(null), input.variables);
  const logs = [], assertions = [];
  const writes = new Set();
  let decision;
  const decide = (state, message = '') => {
    if (decision) throw new Error('每轮只能设置一次轮询结果');
    decision = { state, message: String(message).slice(0, 500) };
  };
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
    poll: input.poll ? Object.freeze({
      success: message => decide('success', message),
      fail: message => decide('fail', message),
      retry: message => decide('retry', message),
    }) : undefined,
    request: input.request,
    variables: Object.freeze({
      get: key => variables[String(key)],
      set: (key, value) => { variables[String(key)] = String(value); writes.add(String(key)); },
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
  const compatible = (name, members) => new Proxy(Object.freeze(members), {
    get: (target, key) => {
      if (typeof key === 'symbol' || Object.prototype.hasOwnProperty.call(target, key)) return Reflect.get(target, key);
      throw new Error(`暂不支持 ${name}.${String(key)}，请使用 SmartAPI 的 api 接口改写脚本`);
    },
  });
  const environment = compatible('pm.environment', {
    get: api.variables.get, set: api.variables.set, unset: api.variables.unset,
  });
  const requestBody = compatible('pm.request.body', {
    get raw() { return input.request.body; },
    set raw(value) { input.request.body = String(value); },
  });
  const pm = compatible('pm', {
    environment,
    variables: environment,
    request: compatible('pm.request', {
      body: requestBody,
      get method() { return input.request.method; },
    }),
    response: response ? compatible('pm.response', {
      code: response.status, responseTime: response.elapsed,
      json: api.response.json, text: api.response.text,
    }) : undefined,
    test: api.test,
  });
  Object.defineProperty(globalThis, 'pm', { value: pm });
  Object.defineProperty(globalThis, 'console', { value: Object.freeze({ log, info: log, warn: log, error: log }) });
  Object.defineProperty(globalThis, '__result', { value: () => stringify({ request: input.request, variables, logs, assertions, writes: [...writes], decision }) });
  delete globalThis.__input;
})();
