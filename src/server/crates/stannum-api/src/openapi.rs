use serde_json::{json, Value};

pub fn build_spec() -> Value {
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Stannum SSLVPN API",
            "version": "1.0.0",
            "description": "External HTTPS control-plane and discovery API served on the same TLS 1.3 port as STP-1 v2 via ALPN (`h2`/`http/1.1` vs `h3` QUIC). All JSON responses (except `/openapi.json`) use the unified `stannum_protocol::ApiResponse<T>` envelope (13-digit Unix ms `timestamp`). `/api/hi` requires `x-stannum-fp`, `x-stannum-client-version`, `x-stannum-protocol-version`, `x-stannum-timestamp`, and `x-stannum-nonce`, and returns `apiEncPubkey`, `spkiSha256`, and TLS channel-binding `x-stannum-cb-sig`. All `/api/v1/*` routes enforce timestamp freshness, nonce replay protection, TLS 1.3 channel-binding HMAC (`x-stannum-cb-sig`), and mandatory X25519+HKDF+ChaCha20-Poly1305 E2EE envelopes (`x-stannum-enc`, `x-stannum-epk`, and `x-stannum-aad-tag` for empty bodies)."
        },
        "paths": {
            "/api/hi": {
                "get": { "summary": "Server discovery, STP-1 protocol check, and client version gate" }
            },
            "/api/update/version": {
                "get": { "summary": "Query required client version and fallback installer availability" }
            },
            "/api/update/download": {
                "get": { "summary": "Download stored client installer package (?platform=win&arch=amd64&version=latest)" }
            },
            "/healthz": { "get": { "summary": "Liveness probe" } },
            "/readyz": { "get": { "summary": "Readiness probe and online tunnel count" } },
            "/openapi.json": { "get": { "summary": "OpenAPI 3.1 schema" } },
            "/api/v1/auth/login": { "post": { "summary": "Password (+ optional TOTP) login" } },
            "/api/v1/auth/register": { "post": { "summary": "Register account using activation code" } },
            "/api/v1/auth/refresh": { "post": { "summary": "Rotate access/refresh token pair" } },
            "/api/v1/auth/logout": { "post": { "summary": "Revoke active tokens" } },
            "/api/v1/auth/password": { "post": { "summary": "Change current user password" } },
            "/api/v1/profile": { "get": { "summary": "Get authenticated user profile and license history" } },
            "/api/v1/devices": { "get": { "summary": "List user device bindings" } },
            "/api/v1/devices/unbind": { "post": { "summary": "Unbind device consuming monthly quota" } },
            "/api/v1/gateways": { "get": { "summary": "List available VPN gateways" } },
            "/api/v1/sessions": { "get": { "summary": "List authenticated user active sessions" } },
            "/api/v1/updates/check": { "get": { "summary": "Check client version against server policy" } },
            "/api/v1/admin/users": { "get": { "summary": "List all users (admin)" } },
            "/api/v1/admin/users/{username}": { "put": { "summary": "Edit user role/expiry/password (admin)" } },
            "/api/v1/admin/users/{username}/toggle-status": { "post": { "summary": "Ban/unban user (admin)" } },
            "/api/v1/admin/users/{username}/kick": { "post": { "summary": "Kick user live tunnels (admin)" } },
            "/api/v1/admin/licenses": {
                "get": { "summary": "List licenses (admin)" },
                "post": { "summary": "Batch generate licenses (admin)" }
            },
            "/api/v1/admin/licenses/{code}/revoke": { "post": { "summary": "Revoke unused license (admin)" } },
            "/api/v1/admin/licenses/{code}": { "delete": { "summary": "Delete non-used license (admin)" } },
            "/api/v1/admin/devices": { "get": { "summary": "List all device bindings (admin)" } },
            "/api/v1/admin/devices/{username}/unbind": { "post": { "summary": "Force unbind user devices (admin)" } },
            "/api/v1/admin/gateways": {
                "get": { "summary": "List gateways (admin)" },
                "post": { "summary": "Upsert gateway (admin)" }
            },
            "/api/v1/admin/gateways/metrics": { "get": { "summary": "Get runtime gateway metrics (admin)" } },
            "/api/v1/admin/gateways/{host}": { "delete": { "summary": "Delete gateway (admin)" } },
            "/api/v1/admin/sessions": { "get": { "summary": "List live tunnel sessions (admin)" } },
            "/api/v1/admin/sessions/{session_id}/kick": { "post": { "summary": "Kick specific tunnel session (admin)" } },
            "/api/v1/admin/roles": { "get": { "summary": "List RBAC roles (admin)" } },
            "/api/v1/admin/audit-logs": { "get": { "summary": "List audit logs (admin)" } }
        }
    })
}
