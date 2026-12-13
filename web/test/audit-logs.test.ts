import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
  spyOn,
  type Mock,
} from "bun:test"
import { createElement } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import {
  getAuditLog,
  getAuditStats,
  listAuditLogs,
} from "../features/audit-logs/api"
import {
  AuditLogStatsOverview,
  formatShare,
} from "../features/audit-logs/components/audit-log-stats"

const entry = {
  id: "743dfc61-5d07-47f7-81fc-606db3438db0",
  created_at: "2026-12-10T06:50:12.143Z",
  request_id: "judge-test-1",
  method: "POST",
  path: "/api/evaluate",
  status_code: 200,
  latency_ms: 42,
}

describe("Audit log API client", () => {
  let fetchMock: Mock<typeof fetch>
  beforeEach(() => {
    fetchMock = spyOn(globalThis, "fetch")
  })
  afterEach(() => {
    fetchMock.mockRestore()
  })

  it("encodes filters and sends the token only in a no-store request header", async () => {
    fetchMock.mockResolvedValue(
      Response.json({ entries: [entry], next_cursor: "next" })
    )
    const signal = new AbortController().signal
    const result = await listAuditLogs(
      {
        path: "/api/evaluate?round=1&x=%",
        request_id: "judge-test-1",
        method: "POST",
        status: "200",
        from: "2026-12-10T00:00:00.000Z",
        to: "",
        sort: "slowest",
      },
      "cursor+1",
      "local-test-token",
      signal
    )
    expect(result).toEqual({
      data: { entries: [entry], next_cursor: "next" },
      error: null,
    })

    const [url, options] = fetchMock.mock.calls[0]
    const parsed = new URL(String(url))
    expect(parsed.pathname).toBe("/api/v1/audit-logs")
    expect(Object.fromEntries(parsed.searchParams)).toEqual({
      path: "/api/evaluate?round=1&x=%",
      request_id: "judge-test-1",
      method: "POST",
      status: "200",
      from: "2026-12-10T00:00:00.000Z",
      sort: "slowest",
      cursor: "cursor+1",
    })
    expect(new Headers(options?.headers).get("Authorization")).toBe(
      "Bearer local-test-token"
    )
    expect(options?.cache).toBe("no-store")
    expect(options?.signal).toBe(signal)
  })

  it("preserves exact body text and distinguishes omitted responses from empty bodies", async () => {
    const raw = '{\n  "z": 1.00, "a": "second\\nline"\n}'
    fetchMock.mockResolvedValue(
      Response.json({
        ...entry,
        query_string: null,
        query_omitted: false,
        request_headers: { "content-type": ["application/json"] },
        response_headers: {},
        request_payload: {
          body: raw,
          encoding: "utf8",
          observed_bytes: raw.length,
          complete: true,
          truncated: false,
          omitted: false,
        },
        response_payload: {
          body: null,
          encoding: null,
          observed_bytes: 64,
          complete: true,
          truncated: false,
          omitted: true,
        },
      })
    )
    const { data, error } = await getAuditLog(entry.id, "local-test-token")
    expect(error).toBeNull()
    expect(data?.request_payload.body).toBe(raw)
    expect(data?.response_payload.omitted).toBe(true)
    expect(String(fetchMock.mock.calls[0][0])).toEndWith(
      `/api/v1/audit-logs/${entry.id}`
    )
  })

  it("sends the selected request type for both list and detail reads", async () => {
    fetchMock
      .mockResolvedValueOnce(Response.json({ entries: [], next_cursor: null }))
      .mockResolvedValueOnce(
        Response.json(
          { error: "NOT_FOUND", message: "Audit log entry was not found" },
          { status: 404 }
        )
      )

    const listed = await listAuditLogs(
      { type: "redis", path: "cache" },
      null,
      "local-test-token"
    )
    expect(listed.data).toEqual({ entries: [], next_cursor: null })
    const listUrl = new URL(String(fetchMock.mock.calls[0][0]))
    expect(Object.fromEntries(listUrl.searchParams)).toEqual({
      type: "redis",
      path: "cache",
    })

    const detail = await getAuditLog(
      entry.id,
      "local-test-token",
      undefined,
      "redis"
    )
    expect(detail.error?.status).toBe(404)
    const detailUrl = new URL(String(fetchMock.mock.calls[1][0]))
    expect(detailUrl.pathname).toBe(`/api/v1/audit-logs/${entry.id}`)
    expect(detailUrl.searchParams.get("type")).toBe("redis")
  })

  it("reports auth failures and malformed data through the shared API error", async () => {
    fetchMock
      .mockResolvedValueOnce(
        Response.json(
          { error: "UNAUTHORIZED", message: "Invalid token" },
          { status: 401 }
        )
      )
      .mockResolvedValueOnce(
        Response.json({ entries: [{ ...entry, path: null }] })
      )
    const denied = await listAuditLogs({}, null, "invalid")
    expect(denied.data).toBeNull()
    expect(denied.error?.status).toBe(401)
    const malformed = await listAuditLogs({}, null, "local-test-token")
    expect(malformed.data).toBeNull()
    expect(malformed.error?.code).toBe("INVALID_AUDIT_RESPONSE")
  })

  it("fetches range stats and omits sort from the stats query", async () => {
    const sampleStats = {
      total_requests: 120,
      decide_requests: 100,
      avg_latency_ms: 44,
      p95_latency_ms: 190,
      max_latency_ms: 820,
      first_request_at: "2026-12-10T16:00:00.000Z",
      last_request_at: "2026-12-12T16:00:00.000Z",
      status_counts: [
        { status_code: 200, count: 110 },
        { status_code: 409, count: 8 },
        { status_code: 422, count: 2 },
      ],
      route_counts: [
        { path: "/decide", count: 100 },
        { path: "/health", count: 20 },
      ],
      decide_outcomes: [
        { outcome: "ACK", count: 60 },
        { outcome: "APPROVE", count: 25 },
        { outcome: "HOLD", count: 7 },
        { outcome: "STALE_SEQ", count: 8 },
      ],
    }
    fetchMock.mockResolvedValueOnce(Response.json(sampleStats))
    const { data, error } = await getAuditStats(
      {
        type: "decide",
        from: "2026-12-10T16:00:00.000Z",
        to: "2026-12-12T16:00:00.000Z",
        sort: "slowest",
      },
      "local-test-token"
    )
    expect(error).toBeNull()
    expect(data).toEqual(sampleStats)

    const [url, options] = fetchMock.mock.calls[0]
    const parsed = new URL(String(url))
    expect(parsed.pathname).toBe("/api/v1/audit-logs/stats")
    expect(Object.fromEntries(parsed.searchParams)).toEqual({
      type: "decide",
      from: "2026-12-10T16:00:00.000Z",
      to: "2026-12-12T16:00:00.000Z",
    })
    expect(new Headers(options?.headers).get("Authorization")).toBe(
      "Bearer local-test-token"
    )
    expect(options?.cache).toBe("no-store")
  })

  it("renders range totals, percentages, status bars, and decide outcomes", () => {
    expect(formatShare(0, 0)).toBe("0.0%")
    expect(formatShare(1, 5000)).toBe("<0.1%")
    expect(formatShare(4999, 5000)).toBe("99.9%")
    expect(formatShare(100, 120)).toBe("83.3%")

    const html = renderToStaticMarkup(
      createElement(AuditLogStatsOverview, {
        loading: false,
        hasDateRange: true,
        onSelectStatus: () => {},
        onSelectPath: () => {},
        stats: {
          total_requests: 120,
          decide_requests: 100,
          avg_latency_ms: 44,
          p95_latency_ms: 190,
          max_latency_ms: 820,
          first_request_at: "2026-12-10T16:00:00.000Z",
          last_request_at: "2026-12-12T16:00:00.000Z",
          status_counts: [
            { status_code: 200, count: 110 },
            { status_code: 409, count: 10 },
          ],
          route_counts: [
            { path: "/decide", count: 100 },
            { path: "/health", count: 20 },
          ],
          decide_outcomes: [
            { outcome: "HOLD", count: 60 },
            { outcome: "STALE_SEQ", count: 10 },
          ],
        },
      })
    )
    expect(html).toContain("Total requests in range")
    expect(html).toContain("120")
    expect(html).toContain("83.3% of range requests")
    expect(html).toContain("91.7%")
    expect(html).toContain("200 OK")
    expect(html).toContain("409 Conflict")
    expect(html).toContain("HOLD")
    expect(html).toContain("STALE_SEQ")
    expect(html).toContain("/decide")
  })
})
