#!/usr/bin/env node
// Minimal Jira REST API (v2) for testing the Jira import (IMP-001, IMP-006)
// without a Jira instance: GET /rest/api/2/search with paging, plus
// authentication by user/password (Basic) or personal access token (Bearer).
//
//   node tools/jira-mock/server.mjs [port] [issues.json]
//
// Environment: JIRA_USER (default tester), JIRA_PASSWORD (default secret),
// JIRA_TOKEN (default token-123), JIRA_PAGE (page size, default 2).
// JIRA_TLS=<dir>: HTTPS with <dir>/server.pem and <dir>/server-key.pem; a
// client certificate signed by <dir>/ca.pem is required (client-cert test).
// Every request is logged to stderr (method, path, authentication kind).

import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createServer as createTlsServer } from 'node:https';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const port = Number(process.argv[2] ?? 8089);
const issues = JSON.parse(readFileSync(process.argv[3] ?? join(here, 'issues.json'), 'utf8'));
const user = process.env.JIRA_USER ?? 'tester';
const password = process.env.JIRA_PASSWORD ?? 'secret';
const token = process.env.JIRA_TOKEN ?? 'token-123';
const page = Number(process.env.JIRA_PAGE ?? 2);

/** Very small JQL subset: `project = KEY` / `project in (A, B)`, rest ignored. */
export function matches(jql, issue) {
  const m = /project\s*(?:=\s*"?([\w-]+)"?|in\s*\(([^)]*)\))/i.exec(jql);
  if (!m) return true;
  const keys = (m[1] ?? m[2]).split(',').map((s) => s.trim().replace(/"/g, '').toUpperCase());
  return keys.includes(issue.fields.project.key.toUpperCase());
}

function authKind(header) {
  if (!header) return null;
  if (header === `Bearer ${token}`) return 'token';
  if (header === `Basic ${Buffer.from(`${user}:${password}`).toString('base64')}`) return 'basic';
  return null;
}

const tls = process.env.JIRA_TLS;
const options = tls
  ? { cert: readFileSync(join(tls, 'server.pem')), key: readFileSync(join(tls, 'server-key.pem')), ca: readFileSync(join(tls, 'ca.pem')), requestCert: true, rejectUnauthorized: true }
  : {};
const server = (tls ? createTlsServer : createServer)(options, (req, res) => {
  const url = new URL(req.url, 'http://localhost');
  const kind = authKind(req.headers.authorization);
  process.stderr.write(`${req.method} ${url.pathname}${url.search} auth=${kind ?? 'none'}\n`);
  const send = (status, body) => {
    res.writeHead(status, { 'content-type': 'application/json' });
    res.end(JSON.stringify(body));
  };
  if (!kind) return send(401, { errorMessages: ['You are not authenticated.'] });
  if (req.method !== 'GET' || !/\/rest\/api\/2\/search$/.test(url.pathname)) return send(404, { errorMessages: ['Not found'] });
  const jql = url.searchParams.get('jql') ?? '';
  const startAt = Number(url.searchParams.get('startAt') ?? 0);
  // Like Jira: the server caps maxResults; gather-jira continues with the returned value.
  const maxResults = Math.min(Number(url.searchParams.get('maxResults') ?? 50), page);
  const hits = issues.filter((i) => matches(jql, i));
  send(200, { startAt, maxResults, total: hits.length, issues: hits.slice(startAt, startAt + maxResults) });
});

server.listen(port, '0.0.0.0', () => process.stderr.write(`Jira mock on ${tls ? 'https' : 'http'}://localhost:${port} (${issues.length} issues)\n`));
