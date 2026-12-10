import { afterEach, beforeEach, describe, expect, it, spyOn, type Mock } from "bun:test"
import { renderToStaticMarkup } from "react-dom/server"
import { checkAiResponse } from "../features/ai-agent/api"
import { AiPanel } from "../features/ai-agent/components/ai-panel"

describe("AI provider response check", () => {
  let fetchMock: Mock<typeof fetch>
  beforeEach(() => { fetchMock = spyOn(globalThis, "fetch") })
  afterEach(() => { fetchMock.mockRestore() })

  it("shows a manual test without contacting the provider on render", () => {
    const html = renderToStaticMarkup(<AiPanel />)
    expect(html).toContain("Test AI response")
    expect(html).toContain('id="ai-response-check"')
    expect(html).not.toContain('role="combobox"')
    expect(html).toContain('type="password"')
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it("reads the configured provider and model through the audited API", async () => {
    const connection = { provider: "deepseek", model: "deepseek-flash", text: "Reply from the model." } as const
    fetchMock.mockResolvedValue(Response.json(connection))
    expect(await checkAiResponse("local-operator-token")).toEqual({ data: connection, error: null })
    const [url, options] = fetchMock.mock.calls[0]
    expect(new URL(String(url)).pathname).toBe("/api/v1/ai/response-check")
    expect(options?.method).toBe("POST")
    expect(options?.cache).toBe("no-store")
    expect(new Headers(options?.headers).get("authorization")).toBe("Bearer local-operator-token")
    expect(options?.body).toBeUndefined()
  })

  it("shows configuration and network failures and rejects unrelated success bodies", async () => {
    fetchMock.mockResolvedValueOnce(Response.json({ error: "AI_UNAVAILABLE", message: "Set AI_API_KEY" }, { status: 503 }))
    fetchMock.mockResolvedValueOnce(Response.json({ status: "ok" }))
    fetchMock.mockRejectedValueOnce(new Error("Network offline"))
    expect((await checkAiResponse("local-operator-token")).error?.message).toBe("Set AI_API_KEY")
    expect((await checkAiResponse("local-operator-token")).error?.code).toBe("INVALID_RESPONSE")
    expect((await checkAiResponse("local-operator-token")).error?.message).toBe("Network offline")
  })
})
