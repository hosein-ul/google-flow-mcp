import fs from 'fs';
import path from 'path';
import os from 'os';
import { WebSocketServer } from 'ws';

const TOKEN_PATH = path.join(os.homedir(), '.browser-agent', 'token');
const BROWSER_AGENT_URL = 'http://127.0.0.1:8765/command';
const DEDICATED_WS_PORT = 9333;

export class UnifiedFlowBridge {
  constructor() {
    this.token = this._loadBrowserAgentToken();
    this.dedicatedWs = null;
    this.activeBridge = null; // 'browser-agent' or 'dedicated'
    this.pendingRequests = new Map();
    this._initDedicatedWsServer();
  }

  _loadBrowserAgentToken() {
    try {
      if (fs.existsSync(TOKEN_PATH)) {
        return fs.readFileSync(TOKEN_PATH, 'utf8').trim();
      }
    } catch (e) {}
    return null;
  }

  _initDedicatedWsServer() {
    try {
      this.wss = new WebSocketServer({ port: DEDICATED_WS_PORT });
      this.wss.on('connection', (ws) => {
        console.error('[google-flow-mcp] Dedicated Flow Extension connected!');
        this.dedicatedWs = ws;

        ws.on('message', (raw) => {
          try {
            const msg = JSON.parse(raw.toString());
            if (msg.id && this.pendingRequests.has(msg.id)) {
              const { resolve, reject } = this.pendingRequests.get(msg.id);
              this.pendingRequests.delete(msg.id);
              if (msg.success === false) {
                reject(new Error(msg.error || 'Action failed'));
              } else {
                resolve(msg.data);
              }
            }
          } catch (e) {}
        });

        ws.on('close', () => {
          if (this.dedicatedWs === ws) this.dedicatedWs = null;
        });
      });
      this.wss.on('error', () => {});
    } catch (e) {}
  }

  async detectActiveBridge() {
    // 1. Priority 1: Check user's default browser-agent daemon (port 8765)
    try {
      const res = await fetch('http://127.0.0.1:8765/health', { signal: AbortSignal.timeout(1000) });
      if (res.ok) {
        const data = await res.json();
        if (data.activeWs) {
          this.activeBridge = 'browser-agent';
          return 'browser-agent';
        }
      }
    } catch (e) {}

    // 2. Priority 2: Check if dedicated extension is connected to 9333
    if (this.dedicatedWs && this.dedicatedWs.readyState === 1) {
      this.activeBridge = 'dedicated';
      return 'dedicated';
    }

    // Default to browser-agent if daemon is running
    this.activeBridge = 'browser-agent';
    return 'browser-agent';
  }

  async send(action, params = {}, timeoutMs = 30000) {
    const bridge = await this.detectActiveBridge();

    if (bridge === 'browser-agent') {
      const token = this._loadBrowserAgentToken();
      const res = await fetch(BROWSER_AGENT_URL, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'Authorization': `Bearer ${token}`
        },
        body: JSON.stringify({
          action,
          unsafe: true,
          ...params
        })
      });

      if (!res.ok) {
        const errText = await res.text();
        throw new Error(`Bridge HTTP ${res.status}: ${errText}`);
      }

      const data = await res.json();
      if (data.success === false) {
        throw new Error(data.error || `Action ${action} failed`);
      }
      return data.data;
    }

    if (bridge === 'dedicated') {
      const id = `req_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;
      return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
          if (this.pendingRequests.has(id)) {
            this.pendingRequests.delete(id);
            reject(new Error(`Timeout waiting for dedicated extension: ${action}`));
          }
        }, timeoutMs);

        this.pendingRequests.set(id, {
          resolve: (data) => { clearTimeout(timer); resolve(data); },
          reject: (err) => { clearTimeout(timer); reject(err); }
        });

        this.dedicatedWs.send(JSON.stringify({ id, action, params }));
      });
    }

    throw new Error('No Chrome extension bridge found. Please make sure Chrome is running with the extension enabled.');
  }

  async evaluate(code) {
    return this.send('eval', { code });
  }

  async cdp(method, commandParams = {}) {
    return this.send('cdp', { method, commandParams });
  }

  async getTabs() {
    return this.send('tabs');
  }

  async ensureFlowTab() {
    const tabs = await this.getTabs().catch(() => []);
    const flowTab = Array.isArray(tabs) ? tabs.find(t => t.url && t.url.includes('flow.google.com')) : null;
    if (flowTab) return flowTab;

    await this.send('open', { url: 'https://flow.google.com/' });
    await new Promise(r => setTimeout(r, 2500));
    return true;
  }
}

let instance = null;
export function getBridge() {
  if (!instance) {
    instance = new UnifiedFlowBridge();
  }
  return instance;
}
