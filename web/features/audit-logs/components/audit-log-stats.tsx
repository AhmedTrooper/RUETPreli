"use client"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { cn } from "@/lib/utils"
import type { AuditLogStats } from "../api"
import type { AuditRequestType } from "../request-types"

export function formatShare(part: number, whole: number) {
  if (whole <= 0 || part <= 0) return "0.0%"
  const pct = (part / whole) * 100
  if (pct > 0 && pct < 0.1) return "<0.1%"
  if (pct < 100 && pct > 99.9) return "99.9%"
  return `${pct.toFixed(1)}%`
}

function barWidth(part: number, whole: number) {
  if (whole <= 0 || part <= 0) return "0%"
  return `${Math.min(100, Math.max(1.5, (part / whole) * 100))}%`
}

function statusMeta(code: number | null) {
  if (code === null)
    return {
      label: "No response",
      note: "Connection dropped",
      bar: "bg-slate-500",
    }
  if (code === 200)
    return {
      label: "200 OK",
      note: "Processed successfully",
      bar: "bg-emerald-500",
    }
  if (code >= 200 && code < 300)
    return { label: `${code} Success`, note: "2xx response", bar: "bg-emerald-500" }
  if (code >= 300 && code < 400)
    return { label: `${code} Redirect`, note: "3xx response", bar: "bg-sky-500" }
  if (code === 400)
    return {
      label: "400 Bad Request",
      note: "Validation rejected",
      bar: "bg-amber-500",
    }
  if (code === 401 || code === 403)
    return {
      label: `${code} Auth Denied`,
      note: "Token rejected",
      bar: "bg-yellow-500",
    }
  if (code === 404)
    return {
      label: "404 Not Found",
      note: "Unmatched route",
      bar: "bg-slate-400",
    }
  if (code === 408)
    return {
      label: "408 Timeout",
      note: "Request timed out",
      bar: "bg-rose-500",
    }
  if (code === 409)
    return {
      label: "409 Conflict",
      note: "Stale seq or payload mismatch",
      bar: "bg-violet-500",
    }
  if (code === 422)
    return {
      label: "422 Unprocessable",
      note: "Rule compilation failed",
      bar: "bg-orange-500",
    }
  if (code === 429)
    return {
      label: "429 Rate Limited",
      note: "Cooldown active",
      bar: "bg-amber-500",
    }
  if (code >= 400 && code < 500)
    return {
      label: `${code} Client Error`,
      note: "4xx response",
      bar: "bg-amber-500",
    }
  return {
    label: `${code} Server Error`,
    note: "5xx failure",
    bar: "bg-rose-500",
  }
}

function outcomeBar(outcome: string) {
  switch (outcome) {
    case "APPROVE":
      return "bg-emerald-500"
    case "ACK":
      return "bg-sky-500"
    case "HOLD":
      return "bg-amber-500"
    case "DECLINE":
      return "bg-rose-500"
    case "STALE_SEQ":
    case "PAYLOAD_MISMATCH":
      return "bg-violet-500"
    case "COMPILATION_FAILED":
      return "bg-orange-500"
    default:
      return "bg-amber-500"
  }
}

type Props = {
  stats?: AuditLogStats
  error?: string
  loading: boolean
  activeStatus?: string
  activePath?: string
  hasDateRange: boolean
  requestType?: AuditRequestType
  onSelectStatus: (status: string) => void
  onSelectPath: (path: string) => void
}

export function AuditLogStatsOverview({
  stats,
  error,
  loading,
  activeStatus,
  activePath,
  hasDateRange,
  requestType,
  onSelectStatus,
  onSelectPath,
}: Props) {
  if (error && !stats) {
    return (
      <Card>
        <CardHeader>
          <CardTitle>Range statistics</CardTitle>
          <CardDescription role="alert" className="text-destructive">
            {error}
          </CardDescription>
        </CardHeader>
      </Card>
    )
  }

  const total = stats?.total_requests ?? 0
  const decideTotal = stats?.decide_requests ?? 0
  const okCount =
    stats?.status_counts
      .filter((s) => s.status_code !== null && s.status_code >= 200 && s.status_code < 300)
      .reduce((sum, s) => sum + s.count, 0) ?? 0
  const clientErrCount =
    stats?.status_counts
      .filter((s) => s.status_code !== null && s.status_code >= 400 && s.status_code < 500)
      .reduce((sum, s) => sum + s.count, 0) ?? 0
  const serverErrCount =
    stats?.status_counts
      .filter((s) => s.status_code === null || s.status_code >= 500)
      .reduce((sum, s) => sum + s.count, 0) ?? 0
  const isDecideScoped = requestType === "decide" || activePath === "/decide"

  return (
    <section aria-label="Range traffic and status statistics" className="space-y-4">
      <div className="grid gap-3 @min-[30rem]/dashboard:grid-cols-2 @min-[62rem]/dashboard:grid-cols-4">
        <Card size="sm">
          <CardHeader>
            <CardDescription>
              {hasDateRange ? "Total requests in range" : "Total matching requests"}
            </CardDescription>
            <CardTitle className="text-2xl font-bold tabular-nums">
              {loading && !stats ? "…" : total.toLocaleString()}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            {stats?.first_request_at && stats.last_request_at ? (
              <span className="block truncate font-mono" title={`${stats.first_request_at} → ${stats.last_request_at}`}>
                {stats.first_request_at.slice(0, 19)}Z → {stats.last_request_at.slice(11, 19)}Z
              </span>
            ) : (
              <span>No recorded requests in window</span>
            )}
          </CardContent>
        </Card>

        <Card size="sm">
          <CardHeader>
            <div className="flex items-center justify-between gap-2">
              <CardDescription>/decide volume</CardDescription>
              {!isDecideScoped && requestType === undefined && (
                <Button
                  type="button"
                  variant="outline"
                  size="xs"
                  className="rounded-full"
                  onClick={() => onSelectPath("/decide")}
                >
                  Focus /decide
                </Button>
              )}
            </div>
            <CardTitle className="text-2xl font-bold tabular-nums">
              {loading && !stats ? "…" : decideTotal.toLocaleString()}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground tabular-nums">
            {formatShare(decideTotal, total)} of range requests
          </CardContent>
        </Card>

        <Card size="sm">
          <CardHeader>
            <CardDescription>2xx success rate</CardDescription>
            <CardTitle className="text-2xl font-bold tabular-nums">
              {loading && !stats ? "…" : formatShare(okCount, total)}
            </CardTitle>
          </CardHeader>
          <CardContent className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground tabular-nums">
            <span>2xx: {okCount.toLocaleString()}</span>
            <span>4xx: {clientErrCount.toLocaleString()} ({formatShare(clientErrCount, total)})</span>
            <span>5xx: {serverErrCount.toLocaleString()} ({formatShare(serverErrCount, total)})</span>
          </CardContent>
        </Card>

        <Card size="sm">
          <CardHeader>
            <CardDescription>Response latency</CardDescription>
            <CardTitle className="text-2xl font-bold tabular-nums">
              {loading && !stats
                ? "…"
                : stats?.avg_latency_ms !== null && stats?.avg_latency_ms !== undefined
                  ? `${stats.avg_latency_ms.toLocaleString()} ms`
                  : "—"}
            </CardTitle>
          </CardHeader>
          <CardContent className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground tabular-nums">
            <span>Avg</span>
            <span>
              P95:{" "}
              {stats?.p95_latency_ms !== null && stats?.p95_latency_ms !== undefined
                ? `${stats.p95_latency_ms.toLocaleString()} ms`
                : "—"}
            </span>
            <span>
              Max:{" "}
              {stats?.max_latency_ms !== null && stats?.max_latency_ms !== undefined
                ? `${stats.max_latency_ms.toLocaleString()} ms`
                : "—"}
            </span>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="space-y-1">
              <CardTitle>HTTP status distribution</CardTitle>
              <CardDescription>
                Status breakdown and share across {total.toLocaleString()} matching requests. Select a status bar to filter rows.
              </CardDescription>
            </div>
            {activeStatus && (
              <Button
                type="button"
                variant="outline"
                size="xs"
                className="rounded-full"
                onClick={() => onSelectStatus("")}
              >
                Clear status {activeStatus}
              </Button>
            )}
          </div>
        </CardHeader>
        <CardContent className="space-y-4">
          {loading && !stats ? (
            <p role="status" className="text-sm text-muted-foreground">
              Calculating status distribution…
            </p>
          ) : !stats || stats.status_counts.length === 0 ? (
            <p role="status" className="text-sm text-muted-foreground">
              No status data for the selected range.
            </p>
          ) : (
            <>
              <div
                role="img"
                aria-label={`Stacked HTTP status bar across ${total.toLocaleString()} requests`}
                className="flex h-3.5 w-full overflow-hidden rounded-full bg-muted"
              >
                {stats.status_counts.map(({ status_code, count }) => {
                  const meta = statusMeta(status_code)
                  const share = formatShare(count, total)
                  return (
                    <div
                      key={String(status_code)}
                      title={`${meta.label}: ${count.toLocaleString()} (${share})`}
                      style={{ width: `${(count / total) * 100}%` }}
                      className={cn("h-full transition-[width] duration-300", meta.bar)}
                    />
                  )
                })}
              </div>

              <ul aria-label="Status code breakdown" className="grid gap-2.5">
                {stats.status_counts.map(({ status_code, count }) => {
                  const meta = statusMeta(status_code)
                  const share = formatShare(count, total)
                  const codeText = status_code !== null ? String(status_code) : ""
                  const selected = codeText !== "" && activeStatus === codeText
                  return (
                    <li key={String(status_code)}>
                      <button
                        type="button"
                        disabled={status_code === null}
                        aria-pressed={selected}
                        onClick={() =>
                          codeText && onSelectStatus(selected ? "" : codeText)
                        }
                        className={cn(
                          "w-full rounded-xl border border-border/70 bg-muted/25 p-3 text-left transition-colors hover:bg-accent/50 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none disabled:cursor-default",
                          selected && "border-primary bg-primary/10"
                        )}
                      >
                        <div className="mb-1.5 flex flex-wrap items-center justify-between gap-2 text-sm">
                          <span className="flex min-w-0 items-center gap-2 font-medium">
                            <span
                              aria-hidden="true"
                              className={cn("size-2.5 shrink-0 rounded-full", meta.bar)}
                            />
                            <span>{meta.label}</span>
                            <span className="text-xs font-normal text-muted-foreground">
                              {meta.note}
                            </span>
                          </span>
                          <span className="flex items-center gap-2 font-mono text-xs tabular-nums">
                            <span className="font-semibold text-foreground">
                              {count.toLocaleString()}
                            </span>
                            <Badge variant="secondary" className="font-mono tabular-nums">
                              {share}
                            </Badge>
                          </span>
                        </div>
                        <div className="h-2 w-full overflow-hidden rounded-full bg-muted">
                          <div
                            style={{ width: barWidth(count, total) }}
                            className={cn("h-full rounded-full", meta.bar)}
                          />
                        </div>
                      </button>
                    </li>
                  )
                })}
              </ul>
            </>
          )}
        </CardContent>
      </Card>

      {stats && (stats.decide_outcomes.length > 0 || stats.route_counts.length > 1) && (
        <div className="grid gap-4 @min-[54rem]/dashboard:grid-cols-2">
          {stats.decide_outcomes.length > 0 && (
            <Card>
              <CardHeader>
                <CardTitle>/decide outcomes</CardTitle>
                <CardDescription>
                  Engine decisions and validation codes across {decideTotal.toLocaleString()} /decide calls.
                </CardDescription>
              </CardHeader>
              <CardContent>
                <ul aria-label="Decide outcome breakdown" className="grid gap-2.5">
                  {stats.decide_outcomes.map(({ outcome, count }) => {
                    const share = formatShare(count, decideTotal)
                    const tone = outcomeBar(outcome)
                    return (
                      <li key={outcome} className="space-y-1.5">
                        <div className="flex items-center justify-between gap-2 text-xs">
                          <span className="flex items-center gap-2 font-mono font-medium">
                            <span
                              aria-hidden="true"
                              className={cn("size-2 shrink-0 rounded-full", tone)}
                            />
                            {outcome}
                          </span>
                          <span className="font-mono text-muted-foreground tabular-nums">
                            <strong className="text-foreground">
                              {count.toLocaleString()}
                            </strong>{" "}
                            ({share})
                          </span>
                        </div>
                        <div className="h-2 w-full overflow-hidden rounded-full bg-muted">
                          <div
                            style={{ width: barWidth(count, decideTotal) }}
                            className={cn("h-full rounded-full", tone)}
                          />
                        </div>
                      </li>
                    )
                  })}
                </ul>
              </CardContent>
            </Card>
          )}

          {stats.route_counts.length > 0 && (
            <Card>
              <CardHeader>
                <CardTitle>Top routes in range</CardTitle>
                <CardDescription>
                  Request volume by endpoint path. Select a route to filter.
                </CardDescription>
              </CardHeader>
              <CardContent>
                <ul aria-label="Route volume breakdown" className="grid gap-2">
                  {stats.route_counts.map(({ path, count }) => {
                    const share = formatShare(count, total)
                    const selected = activePath === path
                    return (
                      <li key={path}>
                        <button
                          type="button"
                          aria-pressed={selected}
                          onClick={() => onSelectPath(selected ? "" : path)}
                          className={cn(
                            "w-full space-y-1.5 rounded-xl border border-border/60 bg-muted/20 px-3 py-2 text-left transition-colors hover:bg-accent/50 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                            selected && "border-primary bg-primary/10"
                          )}
                        >
                          <div className="flex items-center justify-between gap-2 text-xs">
                            <code className="min-w-0 truncate font-mono font-medium">
                              {path}
                            </code>
                            <span className="shrink-0 font-mono text-muted-foreground tabular-nums">
                              <strong className="text-foreground">
                                {count.toLocaleString()}
                              </strong>{" "}
                              ({share})
                            </span>
                          </div>
                          <div className="h-1.5 w-full overflow-hidden rounded-full bg-muted">
                            <div
                              style={{ width: barWidth(count, total) }}
                              className="h-full rounded-full bg-primary"
                            />
                          </div>
                        </button>
                      </li>
                    )
                  })}
                </ul>
              </CardContent>
            </Card>
          )}
        </div>
      )}
    </section>
  )
}
