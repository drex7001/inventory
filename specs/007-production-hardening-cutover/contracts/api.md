# API Contract: Production Hardening + Cutover

Status: Draft
Base path: `/api/inventory`
Milestone: 007

## Authorization Model

M007 replaces the M001 single shared key with per-tenant scoped API keys.
Scope enforcement is applied per route.

### Headers

Required for all authenticated M007 endpoints:

```http
Accept: application/json
Content-Type: application/json
X-Tenant-Code: tes
X-Inventory-Api-Key: inv_XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX
```

Health endpoints are unauthenticated:

```http
GET /api/inventory/health/live   -- no auth required
GET /api/inventory/health/ready  -- no auth required
```

### Grace Period

During the grace period (controlled by `INVENTORY_API_KEY_GRACE_PERIOD_ENDS`
in `.env`), the M001 shared key value is also accepted in `X-Inventory-Api-Key`.
After the grace period, only per-tenant keys are valid.

### Scope Reference

| Scope                 | Required for                                              |
|-----------------------|-----------------------------------------------------------|
| `inventory.read`      | GET balances, ledger, drift reports, metrics              |
| `inventory.write`     | POST movements, receipts, adjustments, opening balances   |
| `inventory.admin`     | API key management, role management                       |
| `inventory.cutover`   | Cutover advance, rollback                                 |
| `inventory.parity`    | Parity verification, connector runs                       |

### Error Envelope

All error responses use the M001 envelope format:

```json
{
  "error": {
    "code": "inventory.<domain_code>",
    "message": "Human-readable description.",
    "details": {}
  }
}
```

---

## Health Endpoints (no auth)

### GET /api/inventory/health/live

Liveness probe. Returns `200` if the process is running.

Response `200`:

```json
{
  "status": "ok"
}
```

### GET /api/inventory/health/ready

Readiness probe. Checks database connection pool. Returns `200` if ready,
`503` if any dependency is unhealthy.

Response `200`:

```json
{
  "status": "ok",
  "checks": {
    "database": "ok",
    "legacy_connector": "ok"
  }
}
```

Response `503`:

```json
{
  "status": "degraded",
  "checks": {
    "database": "error",
    "legacy_connector": "ok"
  }
}
```

---

## Metrics Endpoint

### GET /api/inventory/metrics

Required scope: `inventory.read`

Response `200`:

```json
{
  "data": {
    "outbox_pending_count": 12,
    "reservation_reaper_lag_seconds": 45,
    "last_parity_drift_count": 0,
    "last_parity_run_age_seconds": 420,
    "ledger_entries_per_minute": 34.5
  },
  "meta": {}
}
```

Alert thresholds (informational; enforced by external alerting, not the API):

- `outbox_pending_count > 500`: outbox drain may be stalled.
- `last_parity_run_age_seconds > 1800`: parity connector is not running.
- `last_parity_drift_count > 0`: unexplained drift detected.

---

## API Key Management

Required scope for all key management endpoints: `inventory.admin`

### POST /api/inventory/api-keys

Create a new per-tenant API key.

Request:

```json
{
  "name": "POS Integration",
  "scopes": ["inventory.read", "inventory.write"],
  "expires_at": null
}
```

Response `201`:

```json
{
  "data": {
    "id": "uuid",
    "name": "POS Integration",
    "prefix": "inv_abcd",
    "raw_key": "inv_abcd1234...FULL_SECRET_SHOWN_ONCE",
    "scopes": ["inventory.read", "inventory.write"],
    "expires_at": null,
    "created_at": "2026-07-01T10:00:00Z"
  },
  "meta": {
    "warning": "Store this key securely. It will not be shown again."
  }
}
```

Note: `raw_key` is returned only in the `201` response. Subsequent list calls
do not include it.

Domain errors:

- `inventory.invalid_scope`: one or more requested scopes are not recognized.

### GET /api/inventory/api-keys

List active API keys for the tenant. Does not return `raw_key` or
`hashed_secret`.

Response `200`:

```json
{
  "data": [
    {
      "id": "uuid",
      "name": "POS Integration",
      "prefix": "inv_abcd",
      "scopes": ["inventory.read", "inventory.write"],
      "last_used_at": "2026-07-01T10:05:00Z",
      "expires_at": null,
      "created_at": "2026-07-01T10:00:00Z"
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50
  }
}
```

### DELETE /api/inventory/api-keys/{id}

Revoke a key immediately.

Response `204`: no body.

Domain errors:

- `inventory.key_not_found`: the key id does not exist or does not belong to the
  tenant.
- `inventory.key_already_revoked`: the key was already revoked.

---

## Role Administration

Required scope for role management: `inventory.admin`

### GET /api/inventory/roles

List available roles and their scopes.

Response `200`:

```json
{
  "data": [
    {
      "name": "inventory_operator",
      "scopes": ["inventory.read", "inventory.write"],
      "description": "Can read and write stock movements."
    }
  ],
  "meta": {}
}
```

### POST /api/inventory/roles/{role}/assign

Assign a role to a user within the current tenant.

Request:

```json
{
  "user_id": 42
}
```

Response `201`:

```json
{
  "data": {
    "user_id": 42,
    "role": "inventory_operator",
    "granted_at": "2026-07-01T10:00:00Z"
  },
  "meta": {}
}
```

Domain errors:

- `inventory.role_not_found`.
- `inventory.user_already_has_role`.

### DELETE /api/inventory/roles/{role}/revoke/{user_id}

Revoke a role from a user.

Response `204`: no body.

---

## Cutover Management

Required scope: `inventory.cutover`

### GET /api/inventory/cutover/status

Returns the current cutover phase for the tenant and the gate status.

Response `200`:

```json
{
  "data": {
    "tenant_code": "tes",
    "phase": "shadow",
    "gate_status": {
      "passed": false,
      "consecutive_clean_days": 3,
      "required_days": 7,
      "last_checked_at": "2026-07-01T08:00:00Z",
      "last_drift_count": 0,
      "blocking_reason": null
    },
    "dual_write_started_at": null,
    "primary_started_at": null,
    "sku_overrides": []
  },
  "meta": {}
}
```

`blocking_reason` values:

- `null`: no blocker.
- `"gate_not_passed"`: fewer than seven consecutive clean business days.
- `"drift_detected"`: the most recent parity run had non-zero drift.
- `"connector_unavailable"`: the live connector has not run within the expected
  interval.

### POST /api/inventory/cutover/advance

Advance the tenant to the next phase. The gate must be passed for each
advancement.

Request (optional, for adding notes):

```json
{
  "notes": "All SKUs verified in staging. Advancing to dual_write."
}
```

Response `200` (gate passed, advancement succeeded):

```json
{
  "data": {
    "previous_phase": "shadow",
    "new_phase": "dual_write",
    "event_id": "uuid",
    "occurred_at": "2026-07-01T12:00:00Z"
  },
  "meta": {}
}
```

Domain errors:

- `inventory.cutover.gate_not_passed` → `422`: gate criteria not satisfied.
- `inventory.cutover.already_primary` → `422`: already in `primary` phase;
  no further advancement.
- `inventory.cutover.connector_unavailable` → `422`: the live connector has not
  produced a run in the last `legacy_parity_interval_minutes * 2`.

### POST /api/inventory/cutover/rollback

Roll back the tenant from `dual_write` to `shadow`. Only valid in `dual_write`
phase.

Request:

```json
{
  "notes": "Drift detected in SKU-999. Rolling back pending investigation."
}
```

Response `200`:

```json
{
  "data": {
    "previous_phase": "dual_write",
    "new_phase": "shadow",
    "event_id": "uuid",
    "occurred_at": "2026-07-01T14:00:00Z"
  },
  "meta": {}
}
```

Domain errors:

- `inventory.cutover.not_in_dual_write` → `422`: rollback is only valid from
  `dual_write` phase. Rolling back from `primary` requires a manual ops
  procedure (out of scope for this endpoint).

### GET /api/inventory/cutover/events

List cutover events for the tenant (most recent first).

Response `200`:

```json
{
  "data": [
    {
      "id": "uuid",
      "event_type": "gate_passed",
      "from_phase": "shadow",
      "to_phase": null,
      "triggered_by": "user:42",
      "drift_count_at_event": 0,
      "notes": null,
      "occurred_at": "2026-07-01T12:00:00Z"
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50
  }
}
```

---

## Live Legacy Connector

Required scope: `inventory.parity`

### GET /api/inventory/legacy-connector/runs

List recent connector runs for the tenant.

Response `200`:

```json
{
  "data": [
    {
      "id": 1,
      "started_at": "2026-07-01T12:00:00Z",
      "finished_at": "2026-07-01T12:00:28Z",
      "status": "completed",
      "rows_read": 1420,
      "drift_count": 0,
      "drift_report_id": 801,
      "error_message": null
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50
  }
}
```

`status` values: `running`, `completed`, `failed`, `connector_unavailable`.

### POST /api/inventory/legacy-connector/run

Manually trigger a live connector parity run outside the scheduled interval.
Used during incident investigation or after a known legacy batch job.

Response `202`:

```json
{
  "data": {
    "run_id": 2,
    "status": "running",
    "started_at": "2026-07-01T13:00:00Z"
  },
  "meta": {}
}
```

Note: the response is returned before the run completes. Poll
`GET /api/inventory/legacy-connector/runs/{run_id}` or the drift report to
check the result.

---

## HTTP Status Codes (M007 additions)

All M001 status codes apply. M007 additions:

- `202`: asynchronous operation accepted (manual connector run trigger).
- `403`: authenticated but insufficient scope.
- `503`: readiness check failed (health/ready endpoint only).

Full reference:

| Status | Meaning                                                       |
|--------|---------------------------------------------------------------|
| `200`  | Successful read, idempotent replay, or state query            |
| `201`  | Successful write or key creation                              |
| `202`  | Asynchronous operation accepted                               |
| `204`  | Successful delete or revoke (no body)                         |
| `400`  | Malformed request                                             |
| `401`  | Missing, invalid, revoked, or expired API key                 |
| `403`  | Authenticated but scope is insufficient                       |
| `404`  | Tenant, SKU, location, key, role, report, or run not found    |
| `409`  | Idempotency conflict or domain state conflict                 |
| `422`  | Validation failure or domain rule violation                   |
| `503`  | Service not ready (health/ready only)                         |

---

## Error Code Reference (M007 additions)

| Code                                       | Status | Meaning                                           |
|--------------------------------------------|--------|---------------------------------------------------|
| `inventory.invalid_scope`                  | 422    | Requested scope string not recognized             |
| `inventory.key_not_found`                  | 404    | API key not found for this tenant                 |
| `inventory.key_already_revoked`            | 409    | Key was already revoked                           |
| `inventory.role_not_found`                 | 404    | Role name not recognized                          |
| `inventory.user_already_has_role`          | 409    | User already holds this role in this tenant       |
| `inventory.cutover.gate_not_passed`        | 422    | Shadow gate criteria not satisfied                |
| `inventory.cutover.already_primary`        | 422    | Tenant is already in primary phase                |
| `inventory.cutover.not_in_dual_write`      | 422    | Rollback only valid from dual_write phase         |
| `inventory.cutover.connector_unavailable`  | 422    | Live connector has not run within expected window |

All M001 error codes (`inventory.negative_on_hand`, `inventory.reason_required`,
`inventory.idempotency_conflict`, etc.) remain unchanged.
