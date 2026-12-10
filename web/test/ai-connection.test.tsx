import { afterEach, beforeEach, describe, expect, it, spyOn, type Mock } from "bun:test"
import { renderToStaticMarkup } from "react-dom/server"
import { checkAiConnection } from "../features/ai-agent/api"
import { AiPanel } from "../features/ai-agent/components/ai-panel"

describe("AI provider connection test", () => {
  let fetchMock: Mock<typeof fetch>
  beforeEach(() => { fetchMock = spyOn(globalThis, "fetch") })
  afterEach(() => { fetchMock.mockRestore() })

  it("shows a manual test without contacting the provider on render", () => {
    expect(renderToStaticMarkup(<AiPanel />)).toContain("Test AI connection")
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it("reads the configured provider and model through the audited API", async () => {
    const connection = { status: "connected", provider: "deepseek", model: "deepseek-flash" } as const
    fetchMock.mockResolvedValue(Response.json(connection))
    expect(await checkAiConnection()).toEqual({ data: connection, error: null })
    const [url, options] = fetchMock.mock.calls[0]
    expect(new URL(String(url)).pathname).toBe("/api/v1/ai/connection")
    expect(options?.cache).toBe("no-store")
    expect(new Headers(options?.headers).has("authorization")).toBe(false)
    expect(options?.body).toBeUndefined()
  })

  it("shows configuration and network failures and rejects unrelated success bodies", async () => {
    fetchMock.mockResolvedValueOnce(Response.json({ error: "AI_UNAVAILABLE", message: "Set AI_API_KEY" }, { status: 503 }))
    fetchMock.mockResolvedValueOnce(Response.json({ status: "ok" }))
    fetchMock.mockRejectedValueOnce(new Error("Network offline"))
    expect((await checkAiConnection()).error?.message).toBe("Set AI_API_KEY")
    expect((await checkAiConnection()).error?.code).toBe("INVALID_RESPONSE")
    expect((await checkAiConnection()).error?.message).toBe("Network offline")
  })
})
