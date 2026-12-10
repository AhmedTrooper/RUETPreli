"use client"

import { useId, useState, type FormEvent } from "react"
import Link from "next/link"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { auditRequestRoute } from "@/features/audit-logs/request-types"
import { checkAiResponse, type AiResponseCheck } from "../api"

export function AiPanel() {
  const tokenId = useId()
  const [token, setToken] = useState("")
  const [checking, setChecking] = useState(false)
  const [reply, setReply] = useState<AiResponseCheck | null>(null)
  const [message, setMessage] = useState("")

  async function check(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!token.trim() || checking) return
    setChecking(true)
    setReply(null)
    setMessage("")
    const { data, error } = await checkAiResponse(token.trim())
    setReply(data)
    setMessage(error?.message ?? "")
    setChecking(false)
  }

  return (
    <Card id="ai-response-check" className="scroll-mt-24">
      <CardHeader>
        <CardTitle>AI response check</CardTitle>
        <CardDescription>Send a short test message using the provider and model configured on the API server.</CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <form method="post" className="space-y-3" onSubmit={check}>
          <label htmlFor={tokenId} className="block text-sm font-medium">Audit access token</label>
          <Input id={tokenId} type="password" autoComplete="off" required className="min-h-11"
            value={token} onChange={(event) => setToken(event.target.value)} />
          <div className="flex flex-wrap items-center gap-3">
            <Button type="submit" className="min-h-11" disabled={checking || !token.trim()}>
              {checking ? "Waiting for the model…" : "Test AI response"}
            </Button>
            <Link href={auditRequestRoute("ai")} className="text-sm text-primary underline underline-offset-4">View AI request logs</Link>
          </div>
        </form>
        <div role="status" aria-live="polite" className="text-sm wrap-anywhere">
          {checking && "Request sent to the configured model…"}
          {message && <p className="text-destructive">Response check failed: {message}</p>}
          {reply && <div className="space-y-2 rounded-lg border p-3">
            <p className="text-xs text-muted-foreground">{reply.provider} / {reply.model}</p>
            <p className="whitespace-pre-wrap">{reply.text}</p>
          </div>}
        </div>
      </CardContent>
    </Card>
  )
}
