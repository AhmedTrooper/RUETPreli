"use client"

import { useEffect, useState } from "react"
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
import { listAuditLogs, type AuditFilters, type AuditLogPage } from "../api"
import type { AuditRequestType, AuditView } from "../request-types"
import { useAuditAccess } from "./audit-access"
import { AuditLogDetails } from "./audit-log-details"

type View = { filters: AuditFilters; cursors: (string | null)[] }
type Result = Awaited<ReturnType<typeof listAuditLogs>>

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
  const [view, setView] = useState<View>({ filters: {}, cursors: [null] })
  const [loaded, setLoaded] = useState<{ view: View; result: Result }>()
  const result = loaded?.view === view ? loaded.result : undefined
  const nextCursor = result?.data?.next_cursor

  useEffect(() => {
    const controller = new AbortController()
    listAuditLogs(
      { ...view.filters, type: requestType },
      view.cursors.at(-1) ?? null,
      token,
      controller.signal
    ).then((result) => {
      if (!controller.signal.aborted) setLoaded({ view, result })
    })
    return () => controller.abort()
  }, [requestType, token, view])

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

  const refresh = () => setView((current) => ({ ...current, cursors: [null] }))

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
        onApply={(filters) => setView({ filters, cursors: [null] })}
      />
      <Card>
        <CardHeader>
          <CardTitle>Recorded requests</CardTitle>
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
  onApply,
}: {
  onApply: (filters: AuditFilters) => void
}) {
  const [error, setError] = useState("")

  function apply(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const fields = new FormData(event.currentTarget)
    const field = (name: string) => String(fields.get(name) ?? "").trim()
    const from = field("from") ? new Date(field("from")) : null
    const to = field("to") ? new Date(field("to")) : null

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
      path: field("path"),
      request_id: field("request_id"),
      method: field("method"),
      status: field("status"),
      sort: field("sort"),
      from: from?.toISOString(),
      to: to?.toISOString(),
    })
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Filter and sort</CardTitle>
      </CardHeader>
      <CardContent>
        <form
          method="post"
          onSubmit={apply}
          onReset={() => {
            setError("")
            onApply({})
          }}
          className="space-y-3"
        >
          <div className="grid gap-3 @min-[30rem]/dashboard:grid-cols-2 @min-[58rem]/dashboard:grid-cols-4 @min-[93rem]/dashboard:grid-cols-7 [&_input]:min-h-11">
            <label className="min-w-0 space-y-1 font-medium">
              <span>Path contains</span>
              <Input name="path" placeholder="/api/evaluate" maxLength={4096} />
            </label>
            <label className="min-w-0 space-y-1 font-medium">
              <span>Request ID</span>
              <Input
                name="request_id"
                placeholder="x-request-id"
                maxLength={256}
              />
            </label>
            <label className="min-w-0 space-y-1 font-medium">
              <span>Method</span>
              <Input
                name="method"
                list="audit-http-methods"
                placeholder="Any method"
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
              />
            </label>
            <label className="min-w-0 space-y-1 font-medium">
              <span>From (local time)</span>
              <Input name="from" type="datetime-local" step={1} />
            </label>
            <label className="min-w-0 space-y-1 font-medium">
              <span>To (local time)</span>
              <Input name="to" type="datetime-local" step={1} />
            </label>
            <label className="min-w-0 space-y-1 font-medium">
              <span>Sort by</span>
              <select name="sort" defaultValue="newest" className={selectClass}>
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
