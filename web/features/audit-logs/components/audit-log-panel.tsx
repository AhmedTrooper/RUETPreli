"use client"

import { useEffect, useMemo, useState } from "react"
import type { FormEvent } from "react"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import {
  getAuditStats,
  listAuditLogs,
  type AuditFilters,
  type AuditLogPage,
} from "../api"
import {
  QUICK_ROUTES,
  REQUEST_TYPES,
  type AuditRequestType,
  type AuditView,
} from "../request-types"
import { useAuditAccess } from "./audit-access"
import { AuditLogDetails } from "./audit-log-details"
import { AuditLogStatsOverview } from "./audit-log-stats"

type View = {
  filters: AuditFilters
  cursors: (string | null)[]
  refreshId: number
}
type PageResult = Awaited<ReturnType<typeof listAuditLogs>>
type StatsResult = Awaited<ReturnType<typeof getAuditStats>>

type DraftFilters = {
  path: string
  request_id: string
  method: string
  status: string
  from: string
  to: string
  sort: string
}

const emptyDraft: DraftFilters = {
  path: "",
  request_id: "",
  method: "",
  status: "",
  from: "",
  to: "",
  sort: "newest",
}

const methods = [
  "GET",
  "HEAD",
  "POST",
  "PUT",
  "PATCH",
  "DELETE",
  "OPTIONS",
  "CONNECT",
  "TRACE",
]

const knownPaths = Array.from(
  new Set([
    "/decide",
    "/health",
    "/health/live",
    "/health/ready",
    ...REQUEST_TYPES.flatMap((item) => item.paths),
  ])
)

const selectClass =
  "min-h-11 w-full min-w-0 rounded-lg border border-input bg-background px-2.5 text-base focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none lg:text-sm"

export function AuditLogPanel({ view }: { view: AuditView }) {
  const { token, setToken } = useAuditAccess()
  const [draftToken, setDraftToken] = useState("")

  if (token)
    return (
      <AuditLogList
        token={token}
        requestType={view === "all" ? undefined : view}
        onLock={() => setToken("")}
      />
    )

  function unlock(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    setToken(draftToken.trim())
    setDraftToken("")
  }

  return (
    <Card className="max-w-md">
      <CardHeader>
        <CardTitle>Unlock audit logs</CardTitle>
        <CardDescription>
          Enter the audit access token configured on the API server.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <form method="post" onSubmit={unlock} className="space-y-3">
          <label
            htmlFor="audit-access-token"
            className="block text-sm font-medium"
          >
            Audit access token
          </label>
          <Input
            id="audit-access-token"
            type="password"
            autoComplete="off"
            required
            className="min-h-11"
            value={draftToken}
            onChange={(event) => setDraftToken(event.target.value)}
          />
          <Button type="submit" className="min-h-11 rounded-full px-5">
            Unlock
          </Button>
        </form>
      </CardContent>
    </Card>
  )
}

function AuditLogList({
  token,
  requestType,
  onLock,
}: {
  token: string
  requestType?: AuditRequestType
  onLock: () => void
}) {
  const [draft, setDraft] = useState<DraftFilters>(emptyDraft)
  const [view, setView] = useState<View>({
    filters: {},
    cursors: [null],
    refreshId: 0,
  })
  const [loaded, setLoaded] = useState<{ view: View; result: PageResult }>()
  const [loadedStats, setLoadedStats] = useState<{
    query: AuditFilters
    refreshId: number
    result: StatsResult
  }>()

  const result = loaded?.view === view ? loaded.result : undefined
  const nextCursor = result?.data?.next_cursor

  const statsQuery = useMemo<AuditFilters>(
    () => ({
      type: requestType,
      path: view.filters.path,
      request_id: view.filters.request_id,
      method: view.filters.method,
      status: view.filters.status,
      from: view.filters.from,
      to: view.filters.to,
    }),
    [
      requestType,
      view.filters.path,
      view.filters.request_id,
      view.filters.method,
      view.filters.status,
      view.filters.from,
      view.filters.to,
    ]
  )

  const statsMatch =
    loadedStats?.query === statsQuery &&
    loadedStats.refreshId === view.refreshId
  const statsResult = statsMatch ? loadedStats.result : undefined

  useEffect(() => {
    const controller = new AbortController()
    listAuditLogs(
      { ...view.filters, type: requestType },
      view.cursors.at(-1) ?? null,
      token,
      controller.signal
    ).then((res) => {
      if (!controller.signal.aborted) setLoaded({ view, result: res })
    })
    return () => controller.abort()
  }, [requestType, token, view])

  useEffect(() => {
    const controller = new AbortController()
    getAuditStats(statsQuery, token, controller.signal).then((res) => {
      if (!controller.signal.aborted) {
        setLoadedStats({
          query: statsQuery,
          refreshId: view.refreshId,
          result: res,
        })
      }
    })
    return () => controller.abort()
  }, [statsQuery, token, view.refreshId])

  if (result?.error?.status === 401 || result?.error?.status === 403) {
    return (
      <Card className="max-w-md">
        <CardHeader>
          <CardTitle>Audit logs are locked</CardTitle>
          <CardDescription role="alert">{result.error.message}</CardDescription>
        </CardHeader>
        <CardContent>
          <Button type="button" onClick={onLock}>
            Enter access token
          </Button>
        </CardContent>
      </Card>
    )
  }

  const refresh = () =>
    setView((current) => ({
      ...current,
      cursors: [null],
      refreshId: current.refreshId + 1,
    }))

  const updatePath = (path: string) => {
    setDraft((current) => ({ ...current, path }))
    setView((current) => ({
      filters: { ...current.filters, path: path || undefined },
      cursors: [null],
      refreshId: current.refreshId,
    }))
  }

  const updateStatus = (status: string) => {
    setDraft((current) => ({ ...current, status }))
    setView((current) => ({
      filters: { ...current.filters, status: status || undefined },
      cursors: [null],
      refreshId: current.refreshId,
    }))
  }

  const totalMatching = statsResult?.data?.total_requests

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center gap-2">
        <Button type="button" variant="outline" size="sm" onClick={refresh}>
          Refresh logs
        </Button>
        <Button type="button" variant="ghost" size="sm" onClick={onLock}>
          Lock audit logs
        </Button>
      </div>
      <AuditFiltersForm
        draft={draft}
        activePath={view.filters.path ?? ""}
        showRouteShortcuts={requestType === undefined}
        onDraftChange={setDraft}
        onSelectQuickRoute={updatePath}
        onApply={(filters) =>
          setView((current) => ({
            filters,
            cursors: [null],
            refreshId: current.refreshId,
          }))
        }
        onClear={() => {
          setDraft(emptyDraft)
          setView((current) => ({
            filters: {},
            cursors: [null],
            refreshId: current.refreshId,
          }))
        }}
      />
      <AuditLogStatsOverview
        stats={statsResult?.data ?? loadedStats?.result.data ?? undefined}
        error={statsResult?.error?.message}
        loading={!statsResult}
        activeStatus={view.filters.status}
        activePath={view.filters.path}
        hasDateRange={Boolean(view.filters.from || view.filters.to)}
        requestType={requestType}
        onSelectStatus={updateStatus}
        onSelectPath={updatePath}
      />
      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-baseline justify-between gap-2">
            <CardTitle>Recorded requests</CardTitle>
            {totalMatching !== undefined && (
              <span className="font-mono text-xs text-muted-foreground tabular-nums">
                {totalMatching.toLocaleString()} total in range
              </span>
            )}
          </div>
          <CardDescription>Timestamps are shown in UTC.</CardDescription>
        </CardHeader>
        <CardContent aria-busy={!result} className="space-y-3">
          {!result && (
            <p role="status" className="text-sm text-muted-foreground">
              Loading audit logs…
            </p>
          )}
          {result?.error && (
            <p role="alert" className="text-sm text-destructive">
              {result.error.message}
            </p>
          )}
          {result?.data && (
            <>
              <AuditRows
                entries={result.data.entries}
                token={token}
                requestType={requestType}
              />
              {(nextCursor || view.cursors.length > 1) && (
                <nav
                  aria-label="Audit log pages"
                  className="flex flex-wrap items-center gap-2 border-t border-border pt-3"
                >
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={view.cursors.length === 1}
                    onClick={() =>
                      setView((current) => ({
                        ...current,
                        cursors: current.cursors.slice(0, -1),
                      }))
                    }
                  >
                    Previous
                  </Button>
                  <span className="px-1 text-xs text-muted-foreground">
                    Page {view.cursors.length}
                  </span>
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={!nextCursor}
                    onClick={() => {
                      if (nextCursor)
                        setView((current) => ({
                          ...current,
                          cursors: [...current.cursors, nextCursor],
                        }))
                    }}
                  >
                    Next
                  </Button>
                </nav>
              )}
            </>
          )}
        </CardContent>
      </Card>
    </div>
  )
}

function AuditFiltersForm({
  draft,
  activePath,
  showRouteShortcuts,
  onDraftChange,
  onSelectQuickRoute,
  onApply,
  onClear,
}: {
  draft: DraftFilters
  activePath: string
  showRouteShortcuts: boolean
  onDraftChange: (next: DraftFilters) => void
  onSelectQuickRoute: (path: string) => void
  onApply: (filters: AuditFilters) => void
  onClear: () => void
}) {
  const [error, setError] = useState("")

  function apply(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const from = draft.from.trim() ? new Date(draft.from.trim()) : null
    const to = draft.to.trim() ? new Date(draft.to.trim()) : null

    if (
      (from && Number.isNaN(from.getTime())) ||
      (to && Number.isNaN(to.getTime()))
    ) {
      setError("Enter valid dates.")
      return
    }
    if (from && to && from > to) {
      setError("Start time must be before or equal to end time.")
      return
    }
    setError("")
    onApply({
      path: draft.path.trim() || undefined,
      request_id: draft.request_id.trim() || undefined,
      method: draft.method.trim() || undefined,
      status: draft.status.trim() || undefined,
      sort: draft.sort.trim() || undefined,
      from: from?.toISOString(),
      to: to?.toISOString(),
    })
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Filter and sort</CardTitle>
      </CardHeader>
      <CardContent className="space-y-4">
        {showRouteShortcuts && (
          <div
            role="group"
            aria-label="Quick route selector"
            className="flex flex-wrap items-center gap-2"
          >
            <span className="text-xs font-medium text-muted-foreground">
              Quick route:
            </span>
            {QUICK_ROUTES.map((route) => {
              const selected = activePath === route.path
              return (
                <Button
                  key={route.label}
                  type="button"
                  size="xs"
                  variant={selected ? "default" : "outline"}
                  aria-pressed={selected}
                  className="rounded-full font-mono"
                  onClick={() => onSelectQuickRoute(route.path)}
                >
                  {route.label}
                </Button>
              )
            })}
          </div>
        )}
        <form
          method="post"
          onSubmit={apply}
          onReset={(event) => {
            event.preventDefault()
            setError("")
            onClear()
          }}
          className="space-y-3"
        >
          <div className="grid gap-3 @min-[30rem]/dashboard:grid-cols-2 @min-[58rem]/dashboard:grid-cols-4 @min-[93rem]/dashboard:grid-cols-7 [&_input]:min-h-11">
            <label className="min-w-0 space-y-1 font-medium">
              <span>Route / path</span>
              <Input
                name="path"
                list="audit-route-paths"
                placeholder="/decide"
                maxLength={4096}
                value={draft.path}
                onChange={(event) =>
                  onDraftChange({ ...draft, path: event.target.value })
                }
              />
              <datalist id="audit-route-paths">
                {knownPaths.map((path) => (
                  <option key={path} value={path} />
                ))}
              </datalist>
            </label>
            <label className="min-w-0 space-y-1 font-medium">
              <span>Request ID</span>
              <Input
                name="request_id"
                placeholder="x-request-id"
                maxLength={256}
                value={draft.request_id}
                onChange={(event) =>
                  onDraftChange({ ...draft, request_id: event.target.value })
                }
              />
            </label>
            <label className="min-w-0 space-y-1 font-medium">
              <span>Method</span>
              <Input
                name="method"
                list="audit-http-methods"
                placeholder="Any method"
                value={draft.method}
                onChange={(event) =>
                  onDraftChange({ ...draft, method: event.target.value })
                }
              />
              <datalist id="audit-http-methods">
                {methods.map((method) => (
                  <option key={method} value={method} />
                ))}
              </datalist>
            </label>
            <label className="min-w-0 space-y-1 font-medium">
              <span>HTTP status</span>
              <Input
                name="status"
                type="number"
                placeholder="Any status"
                min={100}
                max={999}
                value={draft.status}
                onChange={(event) =>
                  onDraftChange({ ...draft, status: event.target.value })
                }
              />
            </label>
            <label className="min-w-0 space-y-1 font-medium">
              <span>From (local time)</span>
              <Input
                name="from"
                type="datetime-local"
                step={1}
                value={draft.from}
                onChange={(event) =>
                  onDraftChange({ ...draft, from: event.target.value })
                }
              />
            </label>
            <label className="min-w-0 space-y-1 font-medium">
              <span>To (local time)</span>
              <Input
                name="to"
                type="datetime-local"
                step={1}
                value={draft.to}
                onChange={(event) =>
                  onDraftChange({ ...draft, to: event.target.value })
                }
              />
            </label>
            <label className="min-w-0 space-y-1 font-medium">
              <span>Sort by</span>
              <select
                name="sort"
                value={draft.sort}
                onChange={(event) =>
                  onDraftChange({ ...draft, sort: event.target.value })
                }
                className={selectClass}
              >
                <option value="newest">Newest first</option>
                <option value="oldest">Oldest first</option>
                <option value="slowest">Slowest first</option>
                <option value="fastest">Fastest first</option>
              </select>
            </label>
          </div>
          {error && (
            <p role="alert" className="text-sm text-destructive">
              {error}
            </p>
          )}
          <div className="flex flex-wrap gap-2">
            <Button type="submit" size="sm">
              Apply filters
            </Button>
            <Button type="reset" variant="outline" size="sm">
              Clear filters
            </Button>
          </div>
        </form>
      </CardContent>
    </Card>
  )
}

function AuditRows({
  entries,
  token,
  requestType,
}: {
  entries: AuditLogPage["entries"]
  token: string
  requestType?: AuditRequestType
}) {
  const [selected, setSelected] = useState<string | null>(null)
  if (!entries.length)
    return (
      <p role="status" className="text-sm text-muted-foreground">
        No requests match these filters.
      </p>
    )

  return (
    <ul className="divide-y divide-border">
      {entries.map((entry) => {
        const open = selected === entry.id
        const detailId = `audit-detail-${entry.id}`
        return (
          <li key={entry.id} className="space-y-3 py-3 first:pt-0 last:pb-0">
            <div className="grid min-w-0 gap-2 lg:grid-cols-[minmax(0,1fr)_auto_auto] lg:items-center lg:gap-4">
              <div className="flex min-w-0 items-start gap-2">
                <Badge
                  variant="secondary"
                  className="max-w-24 truncate font-mono"
                  title={entry.method}
                >
                  {entry.method}
                </Badge>
                <code className="min-w-0 text-sm wrap-anywhere">
                  {entry.path}
                </code>
              </div>
              <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
                <Badge
                  variant={
                    entry.status_code && entry.status_code >= 400
                      ? "destructive"
                      : "outline"
                  }
                >
                  {entry.status_code ?? "No response"}
                </Badge>
                <span>{entry.latency_ms} ms</span>
                <time dateTime={entry.created_at} className="font-mono">
                  {entry.created_at}
                </time>
              </div>
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="min-h-10 justify-self-start rounded-full"
                aria-expanded={open}
                aria-controls={open ? detailId : undefined}
                onClick={() => setSelected(open ? null : entry.id)}
              >
                {open ? "Hide details" : "View details"}
              </Button>
            </div>
            {open && (
              <AuditLogDetails
                id={entry.id}
                elementId={detailId}
                token={token}
                requestType={requestType}
              />
            )}
          </li>
        )
      })}
    </ul>
  )
}
