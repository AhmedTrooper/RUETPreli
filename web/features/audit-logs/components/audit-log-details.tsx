import { useEffect, useState } from "react"
import { Button } from "@/components/ui/button"
import { getAuditLog, type AuditPayload } from "../api"
import type { AuditRequestType } from "../request-types"

type Result = Awaited<ReturnType<typeof getAuditLog>>

export function AuditLogDetails({
  id,
  elementId,
  token,
  requestType,
}: {
  id: string
  elementId: string
  token: string
  requestType?: AuditRequestType
}) {
  const [attempt, setAttempt] = useState(0)
  const [loaded, setLoaded] = useState<{ attempt: number; result: Result }>()
  const result = loaded?.attempt === attempt ? loaded.result : undefined

  useEffect(() => {
    const controller = new AbortController()
    getAuditLog(id, token, controller.signal, requestType).then((result) => {
      if (!controller.signal.aborted) setLoaded({ attempt, result })
    })
    return () => controller.abort()
  }, [attempt, id, requestType, token])

  return (
    <div
      id={elementId}
      aria-busy={!result}
      className="min-w-0 space-y-4 rounded-lg border border-border bg-muted/30 p-3 sm:p-4"
    >
      {!result && (
        <p role="status" className="text-sm text-muted-foreground">
          Loading request details…
        </p>
      )}
      {result?.error && (
        <div className="space-y-2">
          <p role="alert" className="text-sm text-destructive">
            {result.error.message}
          </p>
          <Button
            variant="outline"
            size="sm"
            onClick={() => setAttempt((current) => current + 1)}
          >
            Retry details
          </Button>
        </div>
      )}
      {result?.data && (
        <>
          <dl className="space-y-1 text-sm">
            <div className="flex flex-wrap gap-x-2">
              <dt className="font-medium">Request ID:</dt>
              <dd className="min-w-0 font-mono wrap-anywhere">
                {result.data.request_id ?? "Not recorded"}
              </dd>
            </div>
            {(result.data.query_string !== null ||
              result.data.query_omitted) && (
              <div className="flex flex-wrap gap-x-2">
                <dt className="font-medium">Query string:</dt>
                <dd className="min-w-0 font-mono wrap-anywhere">
                  {result.data.query_string ?? "Omitted"}
                </dd>
              </div>
            )}
          </dl>
          <div className="grid gap-4 lg:grid-cols-2">
            <AuditMessage
              title="Request"
              headers={result.data.request_headers}
              payload={result.data.request_payload}
            />
            <AuditMessage
              title="Response"
              headers={result.data.response_headers}
              payload={result.data.response_payload}
            />
          </div>
        </>
      )}
    </div>
  )
}

function AuditMessage({
  title,
  headers,
  payload,
}: {
  title: string
  headers: Record<string, string[]>
  payload: AuditPayload
}) {
  const headerLines = Object.entries(headers).flatMap(([key, values]) =>
    values.map((value) => `${key}: ${value}`)
  )
  return (
    <section aria-label={title} className="min-w-0 space-y-2">
      <h2 className="text-sm font-semibold">{title}</h2>
      <h3 className="text-xs font-medium text-muted-foreground">Headers</h3>
      {headerLines.length > 0 ? (
        <pre className="rounded-md border border-border bg-background p-2 text-xs wrap-anywhere whitespace-pre-wrap">
          {headerLines.join("\n")}
        </pre>
      ) : (
        <p className="text-xs text-muted-foreground">No headers recorded.</p>
      )}
      <h3 className="text-xs font-medium text-muted-foreground">Payload</h3>
      {payload.omitted ? (
        <p className="text-xs text-muted-foreground">
          Payload omitted for this endpoint.
        </p>
      ) : (
        <>
          {payload.truncated && (
            <p className="text-xs text-muted-foreground">
              Truncated to 64 KiB ({payload.observed_bytes} bytes observed).
            </p>
          )}
          {!payload.complete && (
            <p className="text-xs text-muted-foreground">
              Incomplete: the API did not read or send the whole body.
            </p>
          )}
          {payload.encoding === "base64" && (
            <p className="text-xs text-muted-foreground">
              Binary data shown as Base64.
            </p>
          )}
          {payload.body === null ? (
            <p className="text-xs text-muted-foreground">
              {payload.complete ? "No body." : "No bytes captured."}
            </p>
          ) : (
            <pre
              aria-label={`${title} payload`}
              tabIndex={0}
              className="max-h-72 overflow-auto rounded-md border border-border bg-background p-2 text-xs wrap-anywhere whitespace-pre-wrap focus-visible:outline-2 focus-visible:outline-ring"
            >
              {payload.body}
            </pre>
          )}
        </>
      )}
    </section>
  )
}
