import { z } from "zod"
import { ApiError, apiFetch } from "@/lib/error"
import type { AuditRequestType } from "./request-types"

const summarySchema = z.object({
  id: z.uuid(),
  created_at: z.iso.datetime(),
  request_id: z.string().nullable(),
  method: z.string(),
  path: z.string(),
  status_code: z.number().int().nullable(),
  latency_ms: z.number().int().nonnegative(),
})

const pageSchema = z.object({
  entries: z.array(summarySchema),
  next_cursor: z.string().nullable(),
})

const payloadSchema = z.object({
  encoding: z.enum(["utf8", "base64"]).nullable(),
  body: z.string().nullable(),
  observed_bytes: z.number().int().nonnegative(),
  complete: z.boolean(),
  truncated: z.boolean(),
  omitted: z.boolean(),
})

const headersSchema = z.record(z.string(), z.array(z.string()))

const statusCountSchema = z.object({
  status_code: z.number().int().nullable(),
  count: z.number().int().nonnegative(),
})

const routeCountSchema = z.object({
  path: z.string(),
  count: z.number().int().nonnegative(),
})

const outcomeCountSchema = z.object({
  outcome: z.string(),
  count: z.number().int().nonnegative(),
})

const statsSchema = z.object({
  total_requests: z.number().int().nonnegative(),
  decide_requests: z.number().int().nonnegative(),
  avg_latency_ms: z.number().int().nonnegative().nullable(),
  p95_latency_ms: z.number().int().nonnegative().nullable(),
  max_latency_ms: z.number().int().nonnegative().nullable(),
  first_request_at: z.iso.datetime().nullable(),
  last_request_at: z.iso.datetime().nullable(),
  status_counts: z.array(statusCountSchema),
  route_counts: z.array(routeCountSchema),
  decide_outcomes: z.array(outcomeCountSchema),
})

const detailSchema = summarySchema.extend({
  query_string: z.string().nullable(),
  query_omitted: z.boolean(),
  request_headers: headersSchema,
  response_headers: headersSchema,
  request_payload: payloadSchema,
  response_payload: payloadSchema,
})

export type AuditLogPage = z.infer<typeof pageSchema>
export type AuditLogStats = z.infer<typeof statsSchema>
export type AuditLogDetail = z.infer<typeof detailSchema>
export type AuditPayload = z.infer<typeof payloadSchema>

export type AuditFilters = {
  type?: AuditRequestType
  path?: string
  request_id?: string
  method?: string
  status?: string
  from?: string
  to?: string
  sort?: string
}

const endpoint = "/api/v1/audit-logs"

async function readAudit<T>(
  path: string,
  schema: z.ZodType<T>,
  token: string,
  signal?: AbortSignal
) {
  const { data, error } = await apiFetch<unknown>(path, {
    cache: "no-store",
    headers: { Authorization: `Bearer ${token}` },
    signal,
  })
  if (error) return { data: null, error }

  const result = schema.safeParse(data)
  if (!result.success) {
    return {
      data: null,
      error: new ApiError(
        502,
        "INVALID_AUDIT_RESPONSE",
        "The API returned invalid audit log data."
      ),
    }
  }
  return { data: result.data, error: null }
}

export function listAuditLogs(
  filters: AuditFilters,
  cursor: string | null,
  token: string,
  signal?: AbortSignal
) {
  const params = new URLSearchParams()
  for (const [key, value] of Object.entries(filters)) {
    if (value) params.set(key, value)
  }
  if (cursor) params.set("cursor", cursor)
  const query = params.toString()
  return readAudit(
    query ? `${endpoint}?${query}` : endpoint,
    pageSchema,
    token,
    signal
  )
}

export function getAuditStats(
  filters: AuditFilters,
  token: string,
  signal?: AbortSignal
) {
  const params = new URLSearchParams()
  for (const [key, value] of Object.entries(filters)) {
    if (value && key !== "sort") params.set(key, value)
  }
  const query = params.toString()
  return readAudit(
    query ? `${endpoint}/stats?${query}` : `${endpoint}/stats`,
    statsSchema,
    token,
    signal
  )
}

export function getAuditLog(
  id: string,
  token: string,
  signal?: AbortSignal,
  type?: AuditRequestType
) {
  const query = type ? `?${new URLSearchParams({ type })}` : ""
  return readAudit(
    `${endpoint}/${encodeURIComponent(id)}${query}`,
    detailSchema,
    token,
    signal
  )
}
