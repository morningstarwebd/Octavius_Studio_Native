# Security & Compatibility Report (Wave One local sprint)

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **Status: PARTIAL - review done, one open hardening item, release build running**

## 1. SSRF surface (media fetch)

`apps/desktop/src-tauri/src/media_fetch.rs` is the only server-side URL fetcher
(`fetch_to_file`, called from `commands/browser_cmd/media.rs:105`). Implemented
defences, read directly:

- HTTPS only; authority userinfo (`@`) refused regardless of host.
- `localhost`, `*.localhost`, `ip6-localhost` and empty hosts refused.
- Literal IPs and every DNS-resolved IP checked by `is_non_public_ip`:
  loopback, RFC1918, link-local, unspecified, multicast, broadcast,
  CGNAT (`100.64/10`), IPv6 ULA (`fc00::/7`), IPv6 link-local (`fe80::/10`),
  and IPv4-mapped IPv6 recursively.
- Redirects: a custom reqwest policy re-validates every hop (max 5), so an
  open redirect cannot hop into private space.
- The final `response.url()` is re-validated.
- Content-type allowlist (media + octet-stream), 200 MiB `Content-Length`
  pre-check and a running stream cap, filename sanitization (no traversal).

### Finding S-1: DNS-rebinding TOCTOU - FIXED in the production path

**Production call path (verified):**
`octavius_media_fetch` (Tauri command, `commands/browser_cmd/media.rs`) →
`media_fetch::fetch_to_file(url, dest)`.

**The defect:** `resolve_pinned_public_addr` existed but had no caller, so the
hostname was validated, then reqwest resolved it again at connect time. The
caller also built a plain client with default redirect following, so redirect
hops were only checked after the fact.

**The fix (`media_fetch.rs`):**
- `fetch_to_file` no longer takes a caller-supplied client. For EVERY hop it:
  1. `validate_fetch_url` (https, no userinfo, no localhost, literal and
     resolved IPs must be public),
  2. `resolve_pinned_public_addr` → the exact validated `SocketAddr`,
  3. `pinned_client(host, addr)` → `reqwest::ClientBuilder::resolve(host, addr)`
     with `redirect(Policy::none())` and the media-fetch user agent.
     `resolve` fixes only the TCP destination: TLS still verifies the
     hostname (SNI + certificate) and the HTTP `Host` header is the hostname.
- Redirects are followed MANUALLY (max `MAX_REDIRECTS = 5`): a 3xx reads
  `Location`, `redirect_target` joins it against the current URL and re-runs
  the full policy, then the loop re-pins for the next hop. There is no
  unpinned DNS lookup in this path and no automatic redirect.
- The final response URL is re-validated (defence in depth).

**Tests added (execution pending - see below):**
- `ssrf_metadata_and_special_range_hosts_are_refused`: v4-mapped cloud
  metadata, link-local metadata, `0.0.0.0`, CGNAT, multicast, broadcast,
  IPv6 ULA/link-local/unspecified, userinfo on a public host, non-HTTPS.
- `redirect_targets_are_joined_and_revalidated`: relative and absolute joins,
  plus refusal of private targets, https downgrade, metadata, IPv6 ULA and
  userinfo.
- `pinned_addr_is_the_validated_public_address`: the pinned address is the one
  that passed the policy, private addresses are refused, and the pinning
  client builds offline.

**Execution status: EXECUTED, PASS.** `cargo test -q --manifest-path apps/desktop/src-tauri/Cargo.toml -p octavius-tauri-shell --lib media_fetch -- --test-threads=1`
→ **7 passed, 0 failed, 0 ignored** (1375 filtered out), covering the existing
vectors plus the three new tests above.

**Residual limitation:** the pinning is verified by policy tests plus the
structure of the only request-construction site; a true rebinding attack
(hostname resolving public then private) cannot be reproduced deterministically
in a unit test without an injectable resolver, and the TLS handshake means a
local test server cannot stand in for the real host.

## 2. CSP review

Configured in `apps/desktop/src-tauri/tauri.conf.json`:

```
default-src 'self';
script-src 'self' 'unsafe-inline';
style-src 'self' 'unsafe-inline';
img-src 'self' asset: http://asset.localhost https: data: blob:;
media-src 'self' asset: http://asset.localhost blob: data:;
connect-src 'self' ipc: http://ipc.localhost asset: http://asset.localhost https: blob: wss: ws://localhost:3001;
frame-src 'self' https:;
object-src 'none';
base-uri 'self';
```

Strong points: `object-src 'none'`, `base-uri 'self'`, no `unsafe-eval`,
`default-src 'self'`.

Trade-offs (documented, not changed):

| Directive | Weakening | Why it is there / impact |
|---|---|---|
| `script-src 'unsafe-inline'` | Inline script execution | Next.js/Tauri bootstrap needs it today; it weakens XSS containment |
| `connect-src https:` | Any HTTPS endpoint | Needed for AI providers and media URLs; redundant with Rust-side fetch policy but broad in the webview |
| `img-src https:` | Any HTTPS image | Remote thumbnails/posters |
| `ws://localhost:3001` | Cleartext websocket to a dev server | Development hot reload; must not ship enabled in a production profile |
| `frame-src https:` | Any HTTPS iframe | Embedded content |

Compatibility consequence: tightening `script-src` or `connect-src` would need
a nonce/hash pipeline and a provider allowlist - a product-level change, out of
scope for this sprint. The current policy is compatible with the dev and
packaged app as shipped.

## 3. Release build

`cargo build --release --manifest-path apps/desktop/src-tauri/Cargo.toml -p octavius-tauri-shell`
is running in the background (target `D:\octavius-tauri-target`, `CARGO_BUILD_JOBS=1`).
Its result will be recorded here and in `RELEASE_BUILD_REPORT.md` when it
finishes - no result is claimed yet.

## 4. Remaining blockers

- S-1 DNS-rebinding hardening (code fix + test).
- CSP tightening is a product decision.
- Runtime qualifications (E6/E7, live W5/W6/W7, clean-machine MSI) need the
  Windows qualification machine.
