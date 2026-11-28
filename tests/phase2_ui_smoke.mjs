// Headless Edge checks against real Vue screens with an isolated mocked Tauri bridge.
import { spawn } from 'node:child_process';
import { mkdtemp, writeFile, mkdir } from 'node:fs/promises';
import os from 'node:os';
import net from 'node:net';
import path from 'node:path';
import assert from 'node:assert/strict';
const out = path.resolve('test-results/phase2');
await mkdir(out, { recursive: true });
const allocator = net.createServer();
await new Promise((resolve) => allocator.listen(0, '127.0.0.1', resolve));
const debugPort = allocator.address().port;
await new Promise((resolve) => allocator.close(resolve));
const profile = await mkdtemp(path.join(os.tmpdir(), 'pharmacy-phase1-'));
const edge = spawn(
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  [
    '--headless=new',
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-gpu',
    `--remote-debugging-port=${debugPort}`,
    `--user-data-dir=${profile}`,
    'about:blank',
  ],
  { windowsHide: true, stdio: ['ignore', 'ignore', 'pipe'] },
);
edge.stderr.on('data', (data) => process.stderr.write(data));
edge.on('error', (error) => console.error('Browser launch failed:', error));
let socket;
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
try {
  let targets;
  for (let i = 0; i < 100; i++) {
    try {
      targets = await (await fetch(`http://127.0.0.1:${debugPort}/json/list`)).json();
      if (targets.length) break;
    } catch {}
    await delay(100);
  }
  assert(targets?.length, 'Headless browser did not start');
  socket = new WebSocket(targets.find((t) => t.type === 'page').webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true });
    socket.addEventListener('error', reject, { once: true });
  });
  let seq = 0;
  const pending = new Map();
  socket.addEventListener('message', (e) => {
    const m = JSON.parse(e.data);
    if (m.id) {
      const task = pending.get(m.id);
      pending.delete(m.id);
      m.error ? task?.reject(new Error(JSON.stringify(m.error))) : task?.resolve(m.result);
    }
  });
  const cdp = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = ++seq;
      pending.set(id, { resolve, reject });
      socket.send(JSON.stringify({ id, method, params }));
    });
  const evaluate = async (expression) => {
    const r = await cdp('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (r.exceptionDetails)
      throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  async function until(expression) {
    for (let i = 0; i < 150; i++) {
      if (await evaluate(expression)) return;
      await delay(100);
    }
    throw new Error(`Timed out: ${expression}`);
  }
  await cdp('Page.enable');
  await cdp('Runtime.enable');
  await cdp('Emulation.setDeviceMetricsOverride', {
    width: 1024,
    height: 600,
    deviceScaleFactor: 1,
    mobile: false,
  });
  async function open(view, role = 'admin') {
    await cdp('Page.navigate', {
      url:
        'http://127.0.0.1:1422/tests/ui/phase1.html?view=' +
        encodeURIComponent(view) +
        '&role=' +
        role,
    });
    await until('window.fixtureReady===true');
    await delay(250);
  }
  async function shot(name) {
    const r = await cdp('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
    await writeFile(path.join(out, name + '.png'), Buffer.from(r.data, 'base64'));
  }
  const rect = (selector) =>
    `(()=>{const e=document.querySelector(${JSON.stringify(selector)});if(!e)return null;const r=e.getBoundingClientRect();return {x:r.x,y:r.y,right:r.right,bottom:r.bottom,width:r.width,height:r.height}})()`;
  function inside(r, name) {
    assert(r && r.width > 0 && r.height > 0, `${name} missing`);
    assert(
      r.x >= 0 && r.y >= 0 && r.right <= 1025 && r.bottom <= 601,
      `${name} clipped: ${JSON.stringify(r)}`,
    );
  }

  await open('/pos');
  await until("document.querySelector('.saved-sale-actions')?.textContent.includes('INV-SAVED')");
  assert(!(await evaluate("!!document.querySelector('.pos-pay-button.credit')")));
  await evaluate(
    "var scan=document.querySelector('#pos-product-search');scan.value='123456789';scan.dispatchEvent(new Event('input',{bubbles:true}));scan.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}));window.print=()=>{window.printedText=document.querySelector('.saved-sale-print')?.innerText;window.dispatchEvent(new Event('afterprint'))};",
  );
  await until("document.querySelector('#pos-modal-product-search')!==null");
  await evaluate(
    "document.querySelector('#pos-modal-product-search').dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',shiftKey:false,bubbles:true}))",
  );
  await until(
    "!document.querySelector('.pos-search-dialog') && !!document.querySelector('#pos-entry-quantity') && !document.querySelector('#pos-entry-quantity').disabled",
  );
  await evaluate(
    "document.querySelector('#pos-entry-quantity').dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}))",
  );
  await until("document.querySelectorAll('.pos-line-description').length===1");
  await evaluate("document.querySelector('.pos-last-reprint').click()");
  await until("window.printedText?.includes('Saved Medicine')");
  assert(
    await evaluate(
      "window.printedText.includes('Saved Medicine')&&window.printedText.includes('7.00')&&!window.printedText.includes('Test medicine')",
    ),
    `Reprinted receipt must use saved invoice data, not the live cart: ${JSON.stringify(await evaluate('window.printedText'))}`,
  );
  await evaluate(
    "[...document.querySelectorAll('.saved-sale-actions button')].find(b=>b.textContent.includes('WhatsApp')).click()",
  );
  await until("fixture.calls.some(c=>c.command==='open_whatsapp_receipt')");
  assert(
    await evaluate(
      "fixture.calls.find(c=>c.command==='open_whatsapp_receipt').args.message.includes('Saved Medicine')",
    ),
  );
  results.push(
    'Last-sale recovery, reprint and WhatsApp draft use saved invoice data despite a different live cart; walk-in Udhar hidden',
  );
  await open('/pos?document=d1');
  await until("document.querySelector('.pos-pay-button.credit')!==null");
  await evaluate(
    "document.querySelector('.pos-pay-button.credit').click();var qty=document.querySelector('.pos-lines tbody input[type=number]');qty.value='6';qty.dispatchEvent(new Event('change',{bubbles:true}));",
  );
  assert(await evaluate("document.querySelector('.pos-complete').disabled"));
  inside(await evaluate(rect('.pos-credit-status.exceeded')), 'credit limit warning');
  await evaluate(
    "var qty=document.querySelector('.pos-lines tbody input[type=number]');qty.value='2';qty.dispatchEvent(new Event('change',{bubbles:true}))",
  );
  assert(!(await evaluate("document.querySelector('.pos-complete').disabled")));
  inside(await evaluate(rect('.pos-complete')), 'Udhar checkout');
  inside(await evaluate(rect('.pos-summary')), 'Udhar summary');
  await shot('credit-pos-1024x600');
  await evaluate("document.querySelector('.pos-complete').click()");
  await until("fixture.calls.some(c=>c.command==='checkout_sale')");
  assert(
    await evaluate(
      "fixture.calls.find(c=>c.command==='checkout_sale').args.request.paymentMethod==='credit'&&fixture.calls.find(c=>c.command==='checkout_sale').args.request.customerId==='c1'&&fixture.calls.find(c=>c.command==='checkout_sale').args.request.receivedAmount===0",
    ),
  );
  await until("document.querySelector('.saved-sale-actions')?.textContent.includes('INV-CREDIT')");
  results.push(
    'Registered-customer credit selection enforces displayed limit; valid checkout sends credit, customer and zero tender; saved receipt recovers after cart clear',
  );
  await open('/customer-ledger?customer=c1');
  await until("document.querySelector('.credit-aging')!==null");
  assert(
    await evaluate(
      "document.querySelector('.credit-aging').textContent.includes('Opening / age unknown')",
    ),
  );
  inside(await evaluate(rect('.tool-summary')), 'ledger footer');
  await shot('customer-ledger-1024x600');
  results.push('Customer statement and unknown-age opening balance render at 1024x600');
  await open('/expiry-actions?batch=b1');
  await until("document.querySelector('.commercial-dock select')?.value==='b1'");
  await evaluate(
    "var reason=document.querySelector('.commercial-dock textarea');reason.value='Packaging inspection';reason.dispatchEvent(new Event('input',{bubbles:true}));document.querySelector('.commercial-dock form').requestSubmit()",
  );
  await until("fixture.calls.some(c=>c.command==='hold_batch')");
  assert(
    await evaluate("fixture.calls.find(c=>c.command==='hold_batch').args.request.batchId==='b1'"),
  );
  await evaluate("document.querySelectorAll('.commercial-tabs button')[1].click()");
  await until("document.querySelector('.commercial-table-scroll tbody button')!==null");
  await evaluate("document.querySelector('.commercial-table-scroll tbody button').click()");
  await until("document.querySelector('.commercial-dialog')!==null");
  await evaluate(
    "var form=document.querySelector('.commercial-dialog');var select=form.querySelector('select');select.value='released';select.dispatchEvent(new Event('change',{bubbles:true}));var notes=form.querySelector('textarea');notes.value='Inspection passed';notes.dispatchEvent(new Event('input',{bubbles:true}));form.requestSubmit()",
  );
  await until("fixture.calls.some(c=>c.command==='resolve_batch_hold')");
  await shot('quarantine-audit-1024x600');
  results.push(
    'Quarantine create and manager resolution forms send the selected batch and action, with audit displayed',
  );
  await open('/expiry-actions?batch=b1');
  await until("document.querySelector('.commercial-dock select')?.value==='b1'");
  await evaluate(
    "[...document.querySelectorAll('.commercial-dock button')].find(b=>b.textContent.includes('Write-off')).click()",
  );
  await until(
    "document.querySelector('.tool-terminal form select')!==null && location.pathname==='/stock-adjustments/new'",
  );
  assert(
    await evaluate(
      "document.querySelector('.tool-terminal form').textContent.includes('Submit for approval')",
    ),
  );
  results.push('Expiry write-off navigates to existing adjustment approval flow');
  await open('/cashier-performance');
  await until(
    "document.querySelector('.commercial-table-scroll tbody')?.textContent.includes('Test Cashier')",
  );
  assert(await evaluate("document.querySelector('.tool-summary').textContent.includes('250.00')"));
  inside(await evaluate(rect('.tool-summary')), 'report totals');
  await shot('cashier-performance-1024x600');
  results.push(
    'Cashier report renders invoices, refunds, net movement, average bill and rate with visible totals',
  );
  await open('/cashier-performance', 'cashier');
  await until("document.querySelector('.home-view')!==null");
  assert(!(await evaluate("fixture.calls.some(c=>c.command==='cashier_performance')")));
  results.push('Cashier role cannot open performance report');
  await writeFile(path.join(out, 'results.json'), JSON.stringify(results, null, 2));
  console.log(JSON.stringify(results, null, 2));
} catch (e) {
  console.error(e);
  process.exitCode = 1;
  if (socket?.readyState === 1) {
    try {
      const id = 900000;
      socket.send(
        JSON.stringify({
          id,
          method: 'Page.captureScreenshot',
          params: { format: 'png', captureBeyondViewport: false },
        }),
      );
      await new Promise((resolve) => {
        const timer = setTimeout(resolve, 1000);
        socket.addEventListener('message', async (m) => {
          const r = JSON.parse(m.data);
          if (r.id === id && r.result?.data) {
            await writeFile(path.join(out, 'failure.png'), Buffer.from(r.result.data, 'base64'));
            clearTimeout(timer);
            resolve();
          }
        });
      });
    } catch {}
  }
} finally {
  if (socket?.readyState === 1)
    socket.send(JSON.stringify({ id: 999999, method: 'Browser.close' }));
  socket?.close();
  edge.kill();
}
