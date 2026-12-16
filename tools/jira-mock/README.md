# Jira mock (IMP-001, IMP-006)

A minimal Jira REST API (v2) to test the Jira import without a Jira
instance: `GET /rest/api/2/search` with paging and a small JQL subset
(`project = KEY`, `project in (A, B)`).

```sh
node tools/jira-mock/server.mjs [port] [issues.json]   # default 8089, issues.json beside the script
```

| Environment | Default | Meaning |
| --- | --- | --- |
| `JIRA_USER`, `JIRA_PASSWORD` | `tester`, `secret` | HTTP Basic |
| `JIRA_TOKEN` | `token-123` | personal access token (Bearer) |
| `JIRA_PAGE` | `2` | page size (the server caps `maxResults` like Jira) |
| `JIRA_TLS` | – | directory with `server.pem`, `server-key.pem`, `ca.pem`: HTTPS, client certificate signed by `ca.pem` required |

From the Docker build backend the server on the host is reachable as
`http://host.docker.internal:8089` (Docker Desktop, Rancher Desktop).
Every request is logged to stderr with the kind of authentication.
